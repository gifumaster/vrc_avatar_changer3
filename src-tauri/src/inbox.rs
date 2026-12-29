use crate::{
    auth::CredentialStore, cache::AvatarCache, models::AvatarCachePayload, vrchat::VrchatClient,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Notice {
    version: u32,
    event: String,
    avatar_id: String,
    author_id: String,
    created_at_utc: String,
}

fn valid_id(id: &str, prefix: &str) -> bool {
    let Some(uuid) = id.strip_prefix(prefix) else {
        return false;
    };
    uuid.len() == 36
        && uuid.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

fn safe_metadata(path: &Path) -> Option<fs::Metadata> {
    let meta = fs::symlink_metadata(path).ok()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return None;
        }
    }
    (!meta.is_symlink()).then_some(meta)
}

fn inbox_dir() -> Option<PathBuf> {
    let mut path = dirs::data_local_dir()?;
    for part in ["AvatarThumbnailStudio", "AvatarChanger", "Inbox"] {
        path.push(part);
        if !safe_metadata(&path)?.is_dir() {
            return None;
        }
    }
    Some(path)
}

struct FileNotice {
    path: PathBuf,
    bytes: Vec<u8>,
    modified: SystemTime,
}

fn read_notice(path: PathBuf) -> Option<(Notice, FileNotice)> {
    read_notice_at(path, Utc::now())
}

fn read_notice_at(path: PathBuf, now: DateTime<Utc>) -> Option<(Notice, FileNotice)> {
    let stem = path.file_name()?.to_str()?.strip_suffix(".json")?;
    if stem.len() != 32 || !stem.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let meta = safe_metadata(&path)?;
    if !meta.is_file() || meta.len() > 4096 {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(&path)
        .ok()?
        .take(4097)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 4096 {
        return None;
    }
    let n: Notice = serde_json::from_slice(&bytes).ok()?;
    let created = DateTime::parse_from_rfc3339(&n.created_at_utc).ok()?;
    if n.version != 1
        || n.event != "avatar_updated"
        || !valid_id(&n.avatar_id, "avtr_")
        || !valid_id(&n.author_id, "usr_")
        || created.offset().local_minus_utc() != 0
        || created > now + chrono::Duration::minutes(5)
    {
        return None;
    }
    Some((
        n,
        FileNotice {
            path,
            bytes,
            modified: meta.modified().ok()?,
        },
    ))
}

fn pending(dir: &Path) -> BTreeMap<(String, String), Vec<FileNotice>> {
    let mut groups = BTreeMap::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for (n, file) in entries.flatten().filter_map(|e| read_notice(e.path())) {
            groups
                .entry((n.author_id, n.avatar_id))
                .or_insert_with(Vec::new)
                .push(file);
        }
    }
    groups.retain(|_, files| {
        files
            .iter()
            .all(|file| file.modified.elapsed().unwrap_or_default() >= Duration::from_secs(6))
    });
    groups
}

fn consume(files: Vec<FileNotice>) {
    for file in files {
        if let Some((_, current)) = read_notice(file.path.clone()) {
            if current.bytes == file.bytes && current.modified == file.modified {
                let _ = fs::remove_file(file.path);
            }
        }
    }
}

#[derive(Default)]
struct Queue {
    username: String,
    identity: Option<(String, Instant)>,
    retries: HashMap<String, (Instant, u64)>,
    next: Option<Instant>,
}

impl Queue {
    fn ready(&self, owner: &str, author: &str, id: &str) -> bool {
        owner == author
            && !self
                .retries
                .get(id)
                .is_some_and(|(until, _)| *until > Instant::now())
    }

    fn defer(&mut self, id: String) {
        let delay = self.retries.get(&id).map_or(20, |(_, s)| (s * 2).min(600));
        self.retries
            .insert(id, (Instant::now() + Duration::from_secs(delay), delay));
    }
}

async fn refresh(
    client: &VrchatClient,
    token: &str,
    username: &str,
    owner: &str,
    id: &str,
) -> Result<AvatarCachePayload, String> {
    let mut avatar = client.get_checked_avatar(token, id, Some(owner)).await?;
    let url = avatar.thumbnail_url.as_deref().ok_or("Thumbnail pending")?;
    let parsed = reqwest::Url::parse(url).map_err(|_| "Invalid thumbnail URL")?;
    if parsed.scheme() != "https"
        || !matches!(
            parsed.host_str(),
            Some("api.vrchat.cloud" | "api.vrchat.com")
        )
    {
        return Err("Unexpected thumbnail host".into());
    }
    let cache = AvatarCache::new()?;
    let (path, version) = cache
        .download_thumbnail(client.http_client(), token, id, url)
        .await?;
    avatar.thumbnail_path = Some(path);
    avatar.thumbnail_version = Some(version);
    let session = CredentialStore::new()?
        .load_session()?
        .ok_or("Signed out")?;
    if session.auth_token != token || session.username != username {
        return Err("Session changed".into());
    }
    cache.upsert_for_owner(avatar, Some(username))
}

#[tauri::command]
pub async fn poll_avatar_inbox(username: String) -> Result<Option<AvatarCachePayload>, String> {
    static QUEUE: std::sync::LazyLock<tokio::sync::Mutex<Queue>> =
        std::sync::LazyLock::new(Default::default);
    let Ok(mut queue) = QUEUE.try_lock() else {
        return Ok(None);
    };
    if queue.username != username {
        *queue = Queue {
            username: username.clone(),
            ..Default::default()
        };
    }
    if queue.next.is_some_and(|t| t > Instant::now()) {
        return Ok(None);
    }
    queue.next = Some(Instant::now() + Duration::from_secs(8));
    let Some(dir) = inbox_dir() else {
        return Ok(None);
    };
    let groups = pending(&dir);
    if groups.is_empty() {
        return Ok(None);
    }
    queue
        .retries
        .retain(|id, (until, _)| *until > Instant::now() || groups.keys().any(|(_, a)| a == id));
    if queue.identity.as_ref().is_some_and(|(owner, t)| {
        t.elapsed() < Duration::from_secs(300)
            && !groups
                .keys()
                .any(|(author, id)| queue.ready(owner, author, id))
    }) {
        return Ok(None);
    }
    let Some(session) = CredentialStore::new()?.load_session()? else {
        return Ok(None);
    };
    if session.username != username {
        return Ok(None);
    }
    let client = VrchatClient::new();
    queue.next = Some(Instant::now() + Duration::from_secs(60));
    let owner = tokio::time::timeout(
        Duration::from_secs(15),
        client.current_author(&session.auth_token),
    )
    .await
    .map_err(|_| "Account check timed out")??;
    queue.identity = Some((owner.clone(), Instant::now()));
    queue.next = Some(Instant::now() + Duration::from_secs(8));
    let Some(((_, id), files)) = groups
        .into_iter()
        .find(|((author, id), _)| queue.ready(&owner, author, id))
    else {
        return Ok(None);
    };
    let payload = tokio::time::timeout(
        Duration::from_secs(45),
        refresh(&client, &session.auth_token, &username, &owner, &id),
    )
    .await
    .unwrap_or_else(|_| Err("Avatar refresh timed out".into()))
    .map_err(|error| {
        queue.defer(id.clone());
        error
    })?;
    if inbox_dir().as_ref() == Some(&dir) {
        consume(files);
    }
    queue
        .retries
        .insert(id, (Instant::now() + Duration::from_secs(25), 10));
    Ok(Some(payload))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_unity_bridge_seven_digit_utc_timestamp() {
        let sample = r#"{"version":1,"event":"avatar_updated","avatarId":"avtr_b6b07d41-8140-4b5a-85d4-20c5af6f0fc3","authorId":"usr_9c7c3823-0724-44f7-a892-2fce18b56286","createdAtUtc":"2026-12-29T01:38:55.7775413Z"}"#;
        let path = std::env::temp_dir().join(format!(
            "{:032x}.json",
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        let mut file = fs::File::create_new(&path).unwrap();
        std::io::Write::write_all(&mut file, sample.as_bytes()).unwrap();
        drop(file);
        let now = "2026-12-29T01:39:00Z".parse::<DateTime<Utc>>().unwrap();
        let result = read_notice_at(path.clone(), now);
        fs::remove_file(path).unwrap();
        let (notice, _) = result.unwrap();
        let created = DateTime::parse_from_rfc3339(&notice.created_at_utc).unwrap();
        assert_eq!(created.timestamp_subsec_nanos(), 777_541_300);
    }

    #[test]
    fn account_filter_and_backoff_are_per_avatar() {
        let mut q = Queue::default();
        assert!(!q.ready("me", "other", "a"));
        assert!(q.ready("me", "me", "a"));
        q.defer("a".into());
        assert!(!q.ready("me", "me", "a"));
        assert!(q.ready("me", "me", "b"));
        assert_eq!(q.retries["a"].1, 20);
        q.defer("a".into());
        assert_eq!(q.retries["a"].1, 40);
    }

    #[test]
    fn batches_only_stable_valid_notices_and_preserves_replacements() {
        let dir = std::env::temp_dir().join(format!(
            "avatar-inbox-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        fs::create_dir(&dir).unwrap();
        let path = |i: u32| dir.join(format!("{i:032x}.json"));
        let mut notice = serde_json::json!({
            "version":1,"event":"avatar_updated","createdAtUtc":"2025-01-01T00:00:00Z",
            "avatarId":"avtr_12345678-1234-1234-1234-123456789abc",
            "authorId":"usr_12345678-1234-1234-1234-123456789abc"
        });
        let stable = |i| {
            fs::File::options()
                .write(true)
                .open(path(i))
                .unwrap()
                .set_modified(SystemTime::now() - Duration::from_secs(12))
                .unwrap()
        };
        fs::write(path(1), notice.to_string()).unwrap();
        stable(1);
        fs::write(path(2), notice.to_string()).unwrap();
        assert!(pending(&dir).is_empty());
        stable(2);
        fs::write(dir.join("invalid.json"), notice.to_string()).unwrap();
        assert!(read_notice(dir.join("invalid.json")).is_none());
        notice["authorId"] = "usr_22345678-1234-1234-1234-123456789abc".into();
        fs::write(path(3), notice.to_string()).unwrap();
        stable(3);
        let mut groups = pending(&dir);
        assert_eq!(groups.len(), 2);
        let (_, files) = groups.pop_first().unwrap();
        assert_eq!(files.len(), 2);
        fs::write(path(2), notice.to_string()).unwrap();
        consume(files);
        assert!(!path(1).exists() && path(2).exists() && path(3).exists());
        notice["avatarId"] = "../escape".into();
        for invalid in [notice.to_string(), "{".to_owned(), "a".repeat(4097)] {
            fs::write(path(4), invalid).unwrap();
            assert!(read_notice(path(4)).is_none());
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
