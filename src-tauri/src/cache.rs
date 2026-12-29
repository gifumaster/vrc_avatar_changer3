use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    sync::Mutex,
};

use reqwest::{
    header::{CONTENT_TYPE, COOKIE, USER_AGENT},
    Client,
};
use tokio::time::{sleep, Duration};

use crate::{
    models::{AvatarCachePayload, AvatarSummary},
    vrchat::app_user_agent,
};

static CACHE_LOCK: Mutex<()> = Mutex::new(());

const APP_DIR_NAME: &str = "AvatarChanger";
const CACHE_DIR_NAME: &str = "cache";
const THUMBNAIL_DIR_NAME: &str = "thumbnails";
const AVATAR_CACHE_FILE: &str = "avatars.json";
const THUMBNAIL_REQUEST_DELAY_MS: u64 = 250;

pub struct AvatarCache {
    base_dir: PathBuf,
    thumbnail_dir: PathBuf,
    cache_file: PathBuf,
}

impl AvatarCache {
    pub fn new() -> Result<Self, String> {
        let base_dir = dirs::data_local_dir()
            .ok_or_else(|| "Could not resolve LocalAppData directory".to_string())?
            .join(APP_DIR_NAME)
            .join(CACHE_DIR_NAME);
        let thumbnail_dir = base_dir.join(THUMBNAIL_DIR_NAME);
        let cache_file = base_dir.join(AVATAR_CACHE_FILE);

        fs::create_dir_all(&thumbnail_dir).map_err(|error| error.to_string())?;

        Ok(Self {
            base_dir,
            thumbnail_dir,
            cache_file,
        })
    }

    pub fn load(&self) -> Result<AvatarCachePayload, String> {
        let _guard = CACHE_LOCK.lock().map_err(|e| e.to_string())?;
        self.load_locked()
    }

    fn load_locked(&self) -> Result<AvatarCachePayload, String> {
        if !self.cache_file.exists() {
            return Ok(AvatarCachePayload {
                owner_username: None,
                avatars: Vec::new(),
                last_synced_at: None,
            });
        }

        let json = fs::read_to_string(&self.cache_file).map_err(|error| error.to_string())?;
        let mut payload: AvatarCachePayload = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        let before = payload.avatars.len();
        payload.avatars = unique_avatars(payload.avatars);
        if payload.avatars.len() != before {
            self.write_payload(&payload)?;
            eprintln!("Avatar cache repaired: {before} -> {}", payload.avatars.len());
        }
        Ok(payload)
    }

    pub fn start_fetch_log(&self) -> Option<fs::File> {
        fs::File::create(self.base_dir.join("last-fetch.log")).ok()
    }

    pub fn thumbnail_dir_path(&self) -> PathBuf {
        self.thumbnail_dir.clone()
    }

    pub fn store(
        &self,
        owner_username: &str,
        avatars: Vec<AvatarSummary>,
        last_synced_at: String,
    ) -> Result<AvatarCachePayload, String> {
        let _guard = CACHE_LOCK.lock().map_err(|e| e.to_string())?;
        let existing_payload = self.load_locked()?;
        let payload = AvatarCachePayload {
            owner_username: Some(owner_username.to_string()),
            avatars: merge_cached_fields(avatars, Some(&existing_payload.avatars)),
            last_synced_at: Some(last_synced_at),
        };

        self.write_payload(&payload)?;
        Ok(payload)
    }

    pub async fn store_partial(
        &self,
        _client: &Client,
        _auth_token: &str,
        owner_username: &str,
        avatars: Vec<AvatarSummary>,
        last_synced_at: String,
    ) -> Result<AvatarCachePayload, String> {
        let _guard = CACHE_LOCK.lock().map_err(|e| e.to_string())?;
        let existing_payload = self.load_locked()?;
        let refreshed = merge_cached_fields(avatars, Some(&existing_payload.avatars));
        let refreshed_ids: HashSet<String> = refreshed.iter().map(|avatar| avatar.id.clone()).collect();
        let mut merged = refreshed;

        merged.extend(
            existing_payload
                .avatars
                .into_iter()
                .filter(|avatar| !refreshed_ids.contains(&avatar.id)),
        );

        let payload = AvatarCachePayload {
            owner_username: Some(owner_username.to_string()),
            avatars: merged,
            last_synced_at: Some(last_synced_at),
        };

        self.write_payload(&payload)?;
        Ok(payload)
    }

    pub async fn cache_thumbnails(
        &self,
        client: &Client,
        auth_token: &str,
        avatar_ids: &[String],
        mut on_progress: impl FnMut(usize, usize),
    ) -> Result<AvatarCachePayload, String> {
        self.cache_thumbnails_inner(client, auth_token, avatar_ids, false, |fetched, total| {
            on_progress(fetched, total);
        })
        .await
    }

    pub async fn refresh_thumbnails(
        &self,
        client: &Client,
        auth_token: &str,
        avatar_ids: &[String],
        mut on_progress: impl FnMut(usize, usize),
    ) -> Result<AvatarCachePayload, String> {
        self.cache_thumbnails_inner(client, auth_token, avatar_ids, true, |fetched, total| {
            on_progress(fetched, total);
        })
        .await
    }

    async fn cache_thumbnails_inner(
        &self,
        client: &Client,
        auth_token: &str,
        avatar_ids: &[String],
        force: bool,
        mut on_progress: impl FnMut(usize, usize),
    ) -> Result<AvatarCachePayload, String> {
        let payload = self.load()?;
        let mut downloads = HashMap::new();
        let requested_ids: HashSet<&str> = avatar_ids.iter().map(String::as_str).collect();
        let total = payload
            .avatars
            .iter()
            .filter(|avatar| requested_ids.contains(avatar.id.as_str()) && (force || avatar.thumbnail_path.is_none()))
            .count();

        if total == 0 {
            return Ok(payload);
        }

        let mut processed = 0usize;
        on_progress(0, total);

        for avatar in &payload.avatars {
            if !requested_ids.contains(avatar.id.as_str()) || (!force && avatar.thumbnail_path.is_some()) {
                continue;
            }

            if let Some(url) = avatar.thumbnail_url.clone().filter(|url| !url.is_empty()) {
                if let Ok((path, version)) = self
                    .download_thumbnail(client, auth_token, &avatar.id, &url)
                    .await
                {
                    downloads.insert(avatar.id.clone(), (url, path, version));
                }
            }

            processed += 1;
            on_progress(processed, total);
            if processed < total {
                sleep(Duration::from_millis(THUMBNAIL_REQUEST_DELAY_MS)).await;
            }
        }

        // A full fetch or tag edit may have finished while downloads were in flight.
        let _guard = CACHE_LOCK.lock().map_err(|e| e.to_string())?;
        let mut latest = self.load_locked()?;
        if latest.owner_username == payload.owner_username && !downloads.is_empty() {
            for avatar in &mut latest.avatars {
                if let Some((url, path, version)) = downloads.remove(&avatar.id) {
                    if avatar.thumbnail_url.as_ref() == Some(&url) && avatar.thumbnail_version <= Some(version) {
                        avatar.thumbnail_path = Some(path);
                        avatar.thumbnail_version = Some(version);
                    }
                }
            }
            self.write_payload(&latest)?;
        }
        Ok(latest)
    }

    pub fn update_avatar_tags(
        &self,
        avatar_id: &str,
        tags: Vec<String>,
    ) -> Result<AvatarCachePayload, String> {
        let _guard = CACHE_LOCK.lock().map_err(|e| e.to_string())?;
        let mut payload = self.load_locked()?;
        let avatar = payload
            .avatars
            .iter_mut()
            .find(|avatar| avatar.id == avatar_id)
            .ok_or_else(|| "Avatar was not found in cache".to_string())?;

        avatar.tags = tags;

        self.write_payload(&payload)?;
        Ok(payload)
    }

    pub fn remove_avatar(&self, avatar_id: &str) -> Result<AvatarCachePayload, String> {
        let _guard = CACHE_LOCK.lock().map_err(|e| e.to_string())?;
        let mut payload = self.load_locked()?;
        payload.avatars.retain(|avatar| avatar.id != avatar_id);

        self.write_payload(&payload)?;
        Ok(payload)
    }

    pub fn clear_avatar_list(&self) -> Result<AvatarCachePayload, String> {
        let _guard = CACHE_LOCK.lock().map_err(|e| e.to_string())?;
        let payload = AvatarCachePayload {
            owner_username: None,
            avatars: Vec::new(),
            last_synced_at: None,
        };

        self.write_payload(&payload)?;
        Ok(payload)
    }

    pub fn upsert_avatar(&self, avatar: AvatarSummary) -> Result<AvatarCachePayload, String> {
        self.upsert_for_owner(avatar, None)
    }

    pub fn upsert_for_owner(&self, avatar: AvatarSummary, owner: Option<&str>) -> Result<AvatarCachePayload, String> {
        let _guard = CACHE_LOCK.lock().map_err(|e| e.to_string())?;
        let mut payload = self.load_locked()?;
        if let Some(username) = owner {
            if payload.owner_username.as_deref().is_some_and(|name| name != username) {
                return Err("Cache owner changed".into());
            }
            payload.owner_username = Some(username.to_owned());
        }
        let next_avatar = merge_cached_avatar(avatar, Some(&payload.avatars));

        if let Some(existing_avatar) = payload
            .avatars
            .iter_mut()
            .find(|existing_avatar| existing_avatar.id == next_avatar.id)
        {
            *existing_avatar = next_avatar;
        } else {
            payload.avatars.insert(0, next_avatar);
        }

        self.write_payload(&payload)?;
        Ok(payload)
    }

    fn write_payload(&self, payload: &AvatarCachePayload) -> Result<(), String> {
        fs::create_dir_all(&self.base_dir).map_err(|error| error.to_string())?;
        let json = serde_json::to_string_pretty(payload).map_err(|error| error.to_string())?;
        let temporary = self.cache_file.with_extension("json.tmp");
        fs::write(&temporary, json).map_err(|error| error.to_string())?;
        fs::rename(temporary, &self.cache_file).map_err(|error| error.to_string())
    }

    pub(crate) async fn download_thumbnail(
        &self,
        client: &Client,
        auth_token: &str,
        avatar_id: &str,
        url: &str,
    ) -> Result<(String, i64), String> {
        let response = client
            .get(url)
            .header(USER_AGENT, app_user_agent())
            .header(COOKIE, format!("auth={auth_token}"))
            .send()
            .await
            .map_err(|error| error.to_string())?;

        if !response.status().is_success() {
            return Err(format!("Thumbnail download failed with status {}", response.status()));
        }

        let extension = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(content_type_to_extension)
            .unwrap_or("jpg");
        let bytes = response.bytes().await.map_err(|error| error.to_string())?;
        if bytes.is_empty() {
            return Err("Empty thumbnail".into());
        }
        let path = self.thumbnail_dir.join(format!("{avatar_id}.{extension}"));

        fs::write(&path, bytes).map_err(|error| error.to_string())?;
        let version = chrono::Utc::now().timestamp_millis();

        Ok((path.to_string_lossy().to_string(), version))
    }
}

// Keep the first entry (the one edited by update_avatar_tags), including
// intentionally cleared tags. Recover a missing thumbnail from the same URL.
fn unique_avatars(avatars: Vec<AvatarSummary>) -> Vec<AvatarSummary> {
    let mut positions = HashMap::<String, usize>::new();
    let mut unique = Vec::<AvatarSummary>::with_capacity(avatars.len());
    for avatar in avatars {
        if let Some(&index) = positions.get(&avatar.id) {
            let first = &mut unique[index];
            if first.thumbnail_path.is_none() && first.thumbnail_url == avatar.thumbnail_url {
                first.thumbnail_path = avatar.thumbnail_path;
                first.thumbnail_version = avatar.thumbnail_version;
            }
        } else {
            positions.insert(avatar.id.clone(), unique.len());
            unique.push(avatar);
        }
    }
    unique
}

fn merge_cached_fields(
    avatars: Vec<AvatarSummary>,
    existing: Option<&[AvatarSummary]>,
) -> Vec<AvatarSummary> {
    unique_avatars(avatars)
        .into_iter()
        .map(|avatar| merge_cached_avatar(avatar, existing))
        .collect()
}

fn merge_cached_avatar(
    avatar: AvatarSummary,
    existing: Option<&[AvatarSummary]>,
) -> AvatarSummary {
    let existing_avatar = existing.and_then(|items| items.iter().find(|item| item.id == avatar.id));
    let tags = if avatar.tags.is_empty() {
        existing_avatar
            .map(|item| item.tags.clone())
            .unwrap_or_default()
    } else {
        avatar.tags.clone()
    };

    AvatarSummary {
        thumbnail_path: avatar
            .thumbnail_path
            .or_else(|| existing_avatar.and_then(|item| item.thumbnail_path.clone())),
        thumbnail_version: avatar
            .thumbnail_version
            .or_else(|| existing_avatar.and_then(|item| item.thumbnail_version)),
        tags,
        // Missing field means unknown, while an explicit empty list clears synced tags.
        vrchat_tags: avatar.vrchat_tags.or_else(|| existing_avatar.and_then(|item| item.vrchat_tags.clone())),
        ..avatar
    }
}

fn content_type_to_extension(content_type: &str) -> &'static str {
    if content_type.contains("png") {
        "png"
    } else if content_type.contains("webp") {
        "webp"
    } else {
        "jpg"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn avatar(id: &str) -> AvatarSummary {
        AvatarSummary {
            id: id.into(),
            name: "test".into(),
            description: String::new(),
            tags: vec![],
            vrchat_tags: None,
            updated_at: None,
            thumbnail_url: Some("test".into()),
            thumbnail_path: None,
            thumbnail_version: None,
        }
    }

    #[test]
    fn preserves_first_edits_and_recovers_missing_thumbnail() {
        let mut stale = avatar("a");
        stale.tags.push("removed".into());
        stale.thumbnail_path = Some("cached.jpg".into());
        stale.thumbnail_version = Some(10);
        let items = unique_avatars(vec![avatar("a"), avatar("b"), stale]);
        assert_eq!(items.len(), 2);
        assert_eq!(items[1].id, "b");
        assert!(items[0].tags.is_empty());
        assert_eq!(items[0].thumbnail_version, Some(10));
        assert_eq!(items[0].thumbnail_path.as_deref(), Some("cached.jpg"));
    }

    fn test_cache() -> AvatarCache {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let base_dir = loop {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("avatar-test-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("Failed to create test cache at {path:?}: {e}"),
            }
        };
        AvatarCache {
            cache_file: base_dir.join(AVATAR_CACHE_FILE),
            thumbnail_dir: base_dir.join(THUMBNAIL_DIR_NAME),
            base_dir,
        }
    }

    #[test]
    fn concurrent_test_caches_have_distinct_directories() {
        let workers: Vec<_> = (0..8).map(|_| std::thread::spawn(test_cache)).collect();
        let dirs: HashSet<_> = workers.into_iter()
            .map(|worker| worker.join().unwrap().base_dir)
            .collect();
        assert_eq!(dirs.len(), 8);
        for dir in dirs {
            fs::remove_dir(dir).unwrap();
        }
    }

    #[test]
    fn refresh_replaces_only_remote_tags_and_reads_legacy_cache() {
        let mut json = serde_json::to_value(avatar("a")).unwrap();
        json.as_object_mut().unwrap().remove("vrchatTags");
        let mut old: AvatarSummary = serde_json::from_value(json).unwrap();
        assert!(old.vrchat_tags.is_none());
        old.tags.push("Local".into());
        let mut fetched = avatar("a");
        fetched.vrchat_tags = Some(vec!["winter".into()]);
        let synced = merge_cached_avatar(fetched, Some(&[old]));
        assert_eq!(synced.tags, ["Local"]);
        let retained = merge_cached_avatar(avatar("a"), Some(&[synced]));
        assert_eq!(retained.vrchat_tags.as_ref().unwrap()[0], "winter");
        let mut cleared = avatar("a");
        cleared.vrchat_tags = Some(vec![]);
        let result = merge_cached_avatar(cleared, Some(&[retained]));
        assert_eq!(result.tags, ["Local"]);
        assert_eq!(result.vrchat_tags, Some(vec![]));
    }

    #[test]
    fn repairs_old_file_and_keeps_tags_on_refresh() {
        let cache = test_cache();
        let mut first = avatar("a");
        first.tags.push("Winter".into());
        let payload = AvatarCachePayload {
            owner_username: Some("owner".into()),
            avatars: vec![first, avatar("b"), avatar("a")],
            last_synced_at: None,
        };
        cache.write_payload(&payload).unwrap();
        assert_eq!(cache.load().unwrap().avatars.len(), 2);
        let stored: AvatarCachePayload = serde_json::from_str(&fs::read_to_string(&cache.cache_file).unwrap()).unwrap();
        assert_eq!(stored.avatars.len(), 2);
        let refreshed = cache.store("owner", vec![avatar("a"), avatar("a")], "now".into()).unwrap();
        assert_eq!(refreshed.avatars.len(), 1);
        assert_eq!(refreshed.avatars[0].tags, ["Winter"]);
        fs::remove_file(cache.cache_file).unwrap();
        fs::remove_dir(cache.base_dir).unwrap();
    }
}
