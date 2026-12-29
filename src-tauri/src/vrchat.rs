use std::collections::HashSet;

use base64::Engine;
use reqwest::{
    header::HeaderMap,
    header::{AUTHORIZATION, CONTENT_TYPE, COOKIE, SET_COOKIE, USER_AGENT},
    multipart::{Form, Part},
    Client,
};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::time::{sleep, Duration};

use crate::models::{AvatarSummary, LoginResult};

const API_BASE: &str = "https://api.vrchat.cloud/api/1";
const APP_USER_AGENT: &str = "AvatarChanger/0.1.0 (Windows)";
const AVATAR_PAGE_REQUEST_DELAY_MS: u64 = 1250;

pub fn app_user_agent() -> &'static str {
    APP_USER_AGENT
}

pub struct VrchatClient {
    client: Client,
}

#[derive(Debug, Deserialize)]
struct ConfigResponse {
    #[serde(rename = "clientApiKey")]
    client_api_key: String,
}

#[derive(Debug, Deserialize)]
pub struct CurrentUserResponse {
    pub username: Option<String>,
    #[serde(rename = "requiresTwoFactorAuth")]
    pub requires_two_factor_auth: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct VerifyTwoFactorResponse {
    verified: bool,
}

#[derive(Debug, Deserialize)]
struct ApiAvatar {
    #[serde(rename = "authorId")]
    author_id: Option<String>,
    tags: Option<Vec<String>>,
    id: String,
    name: String,
    description: Option<String>,
    #[serde(rename = "thumbnailImageUrl")]
    thumbnail_image_url: Option<String>,
    #[serde(rename = "updated_at")]
    updated_at: Option<String>,
}

impl ApiAvatar {
    fn checked(self, id: &str, owner: Option<&str>) -> Result<AvatarSummary, String> {
        if self.id != id || (owner.is_some() && self.author_id.as_deref() != owner) {
            return Err("Avatar identity mismatch".into());
        }
        Ok(self.into())
    }
}

#[test]
fn checks_inbox_avatar_and_owner_from_api() {
    let avatar = || serde_json::from_str::<ApiAvatar>(r#"{"id":"a","name":"test","authorId":"me"}"#).unwrap();
    assert!(avatar().checked("a", Some("me")).is_ok());
    assert!(avatar().checked("b", Some("me")).is_err());
    assert!(avatar().checked("a", Some("other")).is_err());
    let mut missing = avatar();
    missing.author_id = None;
    assert!(missing.checked("a", Some("me")).is_err());
}

impl From<ApiAvatar> for AvatarSummary {
    fn from(avatar: ApiAvatar) -> Self {
        let vrchat_tags = avatar.tags.map(|tags| {
            let mut seen = HashSet::new();
            tags.iter()
                .filter_map(|tag| tag.strip_prefix("author_tag_"))
                .map(str::trim)
                .filter(|tag| !tag.is_empty() && seen.insert(tag.to_lowercase()))
                .map(str::to_owned)
                .collect()
        });
        Self {
            id: avatar.id,
            name: avatar.name,
            description: avatar.description.unwrap_or_default(),
            thumbnail_url: avatar.thumbnail_image_url,
            thumbnail_path: None,
            thumbnail_version: None,
            tags: Vec::new(),
            vrchat_tags,
            updated_at: avatar.updated_at,
        }
    }
}

#[derive(Debug, Deserialize)]
struct ApiErrorEnvelope {
    error: ApiErrorBody,
}

#[derive(Debug, Deserialize)]
struct ApiErrorBody {
    message: String,
}

struct AvatarPage {
    avatars: Vec<AvatarSummary>,
    total: Option<usize>,
}

const PAGE_SIZE: usize = 100;
const MAX_AVATARS: usize = 2000;

#[derive(Default)]
struct AvatarScan {
    avatars: Vec<AvatarSummary>,
    ids: HashSet<String>,
    total: Option<usize>,
}

impl AvatarScan {
    fn into_updated_order(mut self) -> Vec<AvatarSummary> {
        self.avatars.sort_by_cached_key(|avatar| {
            std::cmp::Reverse(avatar.updated_at.as_deref()
                .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok()))
        });
        self.avatars
    }

    // A short page only completes a scan if all received IDs and totals agree.
    fn append(&mut self, page: AvatarPage, sort: &str, log: &mut impl FnMut(&str)) -> Result<bool, &'static str> {
        let offset = self.avatars.len();
        let count = page.avatars.len();
        let previous = self.ids.len();
        for avatar in &page.avatars {
            if avatar.id.trim().is_empty() {
                return Err("empty avatar ID");
            }
            self.ids.insert(avatar.id.clone());
        }
        let duplicates = count - (self.ids.len() - previous);
        log(&format!(
            "Fetch all: sort={sort} offset={offset} received={count} duplicates={duplicates} total={:?}",
            page.total
        ));
        if duplicates != 0 {
            return Err("duplicate avatar IDs");
        }
        if let Some(total) = page.total {
            if self.total.is_some_and(|old| old != total) {
                return Err("total changed during fetch");
            }
            self.total = Some(total);
        }
        if count > PAGE_SIZE || offset + count > MAX_AVATARS {
            return Err("avatar limit exceeded");
        }
        self.avatars.extend(page.avatars);
        let received = self.avatars.len();
        if let Some(total) = self.total {
            if received > total || (count < PAGE_SIZE && received != total) {
                return Err("avatar count mismatch");
            }
            if received == total {
                return Ok(true);
            }
        }
        Ok(count < PAGE_SIZE)
    }
}

impl VrchatClient {
    pub fn new() -> Self {
        Self {
            client: Client::builder()
                .build()
                .expect("failed to build reqwest client"),
        }
    }

    pub fn http_client(&self) -> &Client {
        &self.client
    }

    pub async fn login(&self, username: &str, password: &str) -> Result<LoginResult, String> {
        let api_key = self.fetch_api_key().await?;
        let basic_input = format!(
            "{}:{}",
            urlencoding::encode(username),
            urlencoding::encode(password)
        );
        let basic_auth = base64::engine::general_purpose::STANDARD.encode(basic_input);
        let url = format!("{API_BASE}/auth/user?apiKey={api_key}");

        let response = self
            .client
            .get(url)
            .header(USER_AGENT, APP_USER_AGENT)
            .header(AUTHORIZATION, format!("Basic {basic_auth}"))
            .send()
            .await
            .map_err(|error| error.to_string())?;

        if !response.status().is_success() {
            return Err(format!("VRChat login failed with status {}", response.status()));
        }

        let auth_token = extract_auth_token(&response)?;
        let body = response
            .json::<CurrentUserResponse>()
            .await
            .map_err(|error| error.to_string())?;

        let two_factor_mode = pick_two_factor_mode(body.requires_two_factor_auth.as_ref());

        Ok(LoginResult {
            status: if two_factor_mode.is_some() {
                "pending_2fa".to_string()
            } else {
                "authenticated".to_string()
            },
            username: body.username.unwrap_or_else(|| username.to_string()),
            auth_token: Some(auth_token),
            two_factor_mode,
            cache_reset: false,
        })
    }

    pub async fn verify_two_factor(
        &self,
        auth_token: &str,
        code: &str,
        mode: &str,
    ) -> Result<bool, String> {
        let endpoint = match mode {
            "emailotp" => "emailotp",
            _ => "totp",
        };
        let url = format!("{API_BASE}/auth/twofactorauth/{endpoint}/verify");

        let response = self
            .client
            .post(url)
            .header(USER_AGENT, APP_USER_AGENT)
            .header(COOKIE, format!("auth={auth_token}"))
            .header(CONTENT_TYPE, "application/json")
            .json(&json!({ "code": code }))
            .send()
            .await
            .map_err(|error| error.to_string())?;

        if !response.status().is_success() {
            return Err(format!(
                "VRChat two-factor verification failed with status {}",
                response.status()
            ));
        }

        let body = response
            .json::<VerifyTwoFactorResponse>()
            .await
            .map_err(|error| error.to_string())?;

        Ok(body.verified)
    }

    pub async fn get_own_avatars<F>(
        &self,
        auth_token: &str,
        mut log: impl FnMut(&str),
        mut on_progress: F,
    ) -> Result<Vec<AvatarSummary>, String>
    where
        F: FnMut(usize, Option<usize>),
    {
        // Updates can move avatars across page boundaries. Keep both scans
        // in creation order and sort only after a complete, validated scan.
        for attempt in 0..2 {
            if attempt > 0 {
                on_progress(0, None);
                sleep(Duration::from_millis(AVATAR_PAGE_REQUEST_DELAY_MS)).await;
            }
            let sort = "_created_at";
            let mut scan = AvatarScan::default();
            loop {
                let offset = scan.avatars.len();
                let page = self.get_own_avatars_page(auth_token, PAGE_SIZE, offset, sort).await?;
                let complete = match scan.append(page, sort, &mut log) {
                    Ok(done) => done,
                    Err(reason) => {
                        log(&format!("Fetch all aborted: {reason}"));
                        break;
                    }
                };
                on_progress(scan.avatars.len(), scan.total);
                if complete {
                    log(&format!("Fetch all complete: {} unique IDs", scan.avatars.len()));
                    return Ok(scan.into_updated_order());
                }
                sleep(Duration::from_millis(AVATAR_PAGE_REQUEST_DELAY_MS)).await;
            }
        }
        Err("取得結果に重複・件数の不一致、または取得上限の超過がありました。一覧は更新していません。".into())
    }

    pub async fn get_recent_avatars(
        &self,
        auth_token: &str,
        limit: usize,
    ) -> Result<Vec<AvatarSummary>, String> {
        Ok(self.get_own_avatars_page(auth_token, limit, 0, "_updated_at").await?.avatars)
    }

    pub async fn current_author(&self, token: &str) -> Result<String, String> {
        #[derive(Deserialize)]
        struct Identity { id: String }
        let user = self.client.get(format!("{API_BASE}/auth/user"))
            .header(USER_AGENT, APP_USER_AGENT)
            .header(COOKIE, format!("auth={token}"))
            .send().await.and_then(|r| r.error_for_status())
            .map_err(|_| "Could not verify VRChat account")?
            .json::<Identity>().await.map_err(|_| "Missing VRChat account ID")?;
        Ok(user.id)
    }

    pub async fn get_avatar(
        &self, auth_token: &str, avatar_id: &str,
    ) -> Result<AvatarSummary, String> {
        self.get_checked_avatar(auth_token, avatar_id, None).await
    }

    pub async fn get_checked_avatar(
        &self,
        auth_token: &str,
        avatar_id: &str,
        owner: Option<&str>,
    ) -> Result<AvatarSummary, String> {
        let response = self
            .client
            .get(format!("{API_BASE}/avatars/{avatar_id}"))
            .header(USER_AGENT, APP_USER_AGENT)
            .header(COOKIE, format!("auth={auth_token}"))
            .send()
            .await
            .map_err(|error| error.to_string())?;

        if response.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err("unauthorized".to_string());
        }

        if !response.status().is_success() {
            return Err(format!(
                "VRChat avatar fetch failed with status {}",
                response.status()
            ));
        }

        let avatar = response
            .json::<ApiAvatar>()
            .await
            .map_err(|error| error.to_string())?;

        avatar.checked(avatar_id, owner)
    }

    pub async fn select_avatar(&self, auth_token: &str, avatar_id: &str) -> Result<(), String> {
        let response = self
            .client
            .put(format!("{API_BASE}/avatars/{avatar_id}/select"))
            .header(USER_AGENT, APP_USER_AGENT)
            .header(COOKIE, format!("auth={auth_token}"))
            .send()
            .await
            .map_err(|error| error.to_string())?;

        if response.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err("unauthorized".to_string());
        }

        if !response.status().is_success() {
            return Err(format!(
                "VRChat avatar switch failed with status {}",
                response.status()
            ));
        }

        Ok(())
    }

    pub async fn upload_avatar_image(
        &self,
        auth_token: &str,
        avatar_id: &str,
        image_base64: &str,
    ) -> Result<(), String> {
        let image_bytes = base64::engine::general_purpose::STANDARD
            .decode(image_base64)
            .map_err(|error| error.to_string())?;
        let form = Form::new()
            .text("tag", "avatarimage")
            .part(
                "file",
                Part::bytes(image_bytes)
                    .file_name("blob.png")
                    .mime_str("image/png")
                    .map_err(|error| error.to_string())?,
            );

        let upload_response = self
            .client
            .post(format!("{API_BASE}/file/image"))
            .header(USER_AGENT, APP_USER_AGENT)
            .header(COOKIE, format!("auth={auth_token}"))
            .multipart(form)
            .send()
            .await
            .map_err(|error| error.to_string())?;

        if upload_response.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err("unauthorized".to_string());
        }

        if !upload_response.status().is_success() {
            return Err(read_api_error(
                upload_response,
                "VRChat avatar image upload failed",
            )
            .await);
        }

        let upload_body = read_json_value(upload_response, "VRChat avatar image upload returned an invalid response").await?;
        let image_url = extract_uploaded_image_url(&upload_body)
            .ok_or_else(|| "VRChat avatar image upload did not return a usable file URL".to_string())?;

        let update_response = self
            .client
            .put(format!("{API_BASE}/avatars/{avatar_id}"))
            .header(USER_AGENT, APP_USER_AGENT)
            .header(COOKIE, format!("auth={auth_token}"))
            .header(CONTENT_TYPE, "application/json")
            .json(&json!({ "imageUrl": image_url }))
            .send()
            .await
            .map_err(|error| error.to_string())?;

        if update_response.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err("unauthorized".to_string());
        }

        if !update_response.status().is_success() {
            return Err(read_api_error(
                update_response,
                "VRChat avatar update failed",
            )
            .await);
        }

        let updated_body =
            read_json_value(update_response, "VRChat avatar update returned an invalid response").await?;
        if updated_body
            .get("imageUrl")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .is_none()
        {
            return Err("VRChat avatar update did not return imageUrl".to_string());
        }

        Ok(())
    }

    async fn fetch_api_key(&self) -> Result<String, String> {
        let response = self
            .client
            .get(format!("{API_BASE}/config"))
            .header(USER_AGENT, APP_USER_AGENT)
            .send()
            .await
            .map_err(|error| error.to_string())?;

        if !response.status().is_success() {
            return Err(format!(
                "VRChat config fetch failed with status {}",
                response.status()
            ));
        }

        let config = response
            .json::<ConfigResponse>()
            .await
            .map_err(|error| error.to_string())?;

        Ok(config.client_api_key)
    }

    async fn get_own_avatars_page(
        &self,
        auth_token: &str,
        limit: usize,
        offset: usize,
        sort: &str,
    ) -> Result<AvatarPage, String> {
        let response = self
            .client
            .get(format!(
                "{API_BASE}/avatars?releaseStatus=all&organization=vrchat&sort={sort}&order=descending&user=me&n={limit}&offset={offset}"
            ))
            .header(USER_AGENT, APP_USER_AGENT)
            .header(COOKIE, format!("auth={auth_token}"))
            .send()
            .await
            .map_err(|error| error.to_string())?;

        if response.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err("unauthorized".to_string());
        }

        if !response.status().is_success() {
            return Err(format!(
                "VRChat avatar list fetch failed with status {}",
                response.status()
            ));
        }

        let total = parse_total_count_header(response.headers());

        let chunk = response
            .json::<Vec<ApiAvatar>>()
            .await
            .map_err(|error| error.to_string())?;

        Ok(AvatarPage {
            avatars: chunk.into_iter().map(AvatarSummary::from).collect(),
            total,
        })
    }
}

fn extract_auth_token(response: &reqwest::Response) -> Result<String, String> {
    extract_auth_token_from_headers(response.headers())
}

fn extract_auth_token_from_headers(headers: &HeaderMap) -> Result<String, String> {
    for value in headers.get_all(SET_COOKIE) {
        let cookie = value.to_str().map_err(|error| error.to_string())?;
        if let Some(token) = cookie
            .split(';')
            .find_map(|part| part.trim().strip_prefix("auth="))
        {
            return Ok(token.to_string());
        }
    }

    Err("VRChat auth cookie was not returned".to_string())
}

fn pick_two_factor_mode(modes: Option<&Vec<String>>) -> Option<String> {
    let modes = modes?;

    if modes.iter().any(|mode| mode.eq_ignore_ascii_case("totp")) {
        Some("totp".to_string())
    } else if modes
        .iter()
        .any(|mode| mode.eq_ignore_ascii_case("emailotp") || mode.eq_ignore_ascii_case("emailOtp"))
    {
        Some("emailotp".to_string())
    } else {
        None
    }
}

fn parse_total_count_header(headers: &HeaderMap) -> Option<usize> {
    ["x-vrc-total-count", "x-total-count", "x-total"]
        .into_iter()
        .find_map(|name| headers.get(name))
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok())
}

async fn read_api_error(response: reqwest::Response, fallback: &str) -> String {
    let status = response.status();
    match response.json::<ApiErrorEnvelope>().await {
        Ok(body) => format!("{fallback} with status {}: {}", status, body.error.message),
        Err(_) => format!("{fallback} with status {}", status),
    }
}

async fn read_json_value(response: reqwest::Response, fallback: &str) -> Result<Value, String> {
    let status = response.status();
    let body = response.text().await.map_err(|error| error.to_string())?;
    serde_json::from_str::<Value>(&body).map_err(|error| {
        let preview: String = body.chars().take(240).collect();
        format!("{fallback} (status {status}): {error}. Body: {preview}")
    })
}

fn extract_uploaded_image_url(value: &Value) -> Option<String> {
    value
        .pointer("/versions")
        .and_then(Value::as_array)
        .and_then(|versions| versions.last())
        .and_then(|version| version.pointer("/file/url"))
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .or_else(|| {
            value.pointer("/files/image")
                .and_then(Value::as_str)
                .map(ToString::to_string)
        })
        .or_else(|| {
            value.pointer("/metadata/imageUrl")
                .and_then(Value::as_str)
                .map(ToString::to_string)
        })
        .or_else(|| value.get("imageUrl").and_then(Value::as_str).map(ToString::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::{HeaderValue, SET_COOKIE};
    use serde_json::json;

    #[test]
    fn reads_only_author_tags_and_never_writes_local_tags() {
        let raw: ApiAvatar = serde_json::from_value(json!({
            "id": "a", "name": "test", "description": "Tags: ignored",
            "tags": ["author_tag_street", "author_tag_ロングヘア", "author_tag_black_jacket",
                     "author_tag_winter", "author_tag_Street", "author_tag_", "system_test", "content_horror"]
        })).unwrap();
        let avatar = AvatarSummary::from(raw);
        assert_eq!(avatar.vrchat_tags.unwrap(), ["street", "ロングヘア", "black_jacket", "winter"]);
        assert!(avatar.tags.is_empty());
    }

    fn page(range: std::ops::Range<usize>, total: Option<usize>) -> AvatarPage {
        let avatars = range.map(|id| AvatarSummary {
            id: id.to_string(),
            name: "same name".into(),
            description: String::new(),
            tags: vec![],
            vrchat_tags: None,
            updated_at: None,
            thumbnail_url: None,
            thumbnail_path: None,
            thumbnail_version: None,
        }).collect();
        AvatarPage { avatars, total }
    }

    #[test]
    fn sorts_across_pages_by_update_time_with_missing_dates_last() {
        let mut first = page(0..100, None);
        first.avatars[0].updated_at = Some("2026-01-02T01:00:00+09:00".into());
        let mut last = page(100..101, None);
        last.avatars[0].updated_at = Some("2026-01-01T23:00:00Z".into());
        let mut scan = AvatarScan::default();
        assert_eq!(scan.append(first, "_created_at", &mut |_| {}), Ok(false));
        assert_eq!(scan.append(last, "_created_at", &mut |_| {}), Ok(true));
        let sorted = scan.into_updated_order();
        assert_eq!(sorted[0].id, "100");
        assert_eq!(sorted[1].id, "0");
        assert_eq!(sorted[2].id, "1");
    }

    #[test]
    fn rejects_overlap_and_restarts_without_old_ids() {
        let mut scan = AvatarScan::default();
        assert_eq!(scan.append(page(0..100, None), "updated", &mut |_| {}), Ok(false));
        assert!(scan.append(page(99..120, None), "updated", &mut |_| {}).is_err());
        let mut retry = AvatarScan::default();
        assert_eq!(retry.append(page(0..100, None), "created", &mut |_| {}), Ok(false));
        assert_eq!(retry.append(page(100..120, None), "created", &mut |_| {}), Ok(true));
        assert_eq!(retry.avatars.len(), 120);
    }

    #[test]
    fn rejects_duplicate_in_one_page_and_inconsistent_totals() {
        let mut duplicate = page(0..3, None);
        duplicate.avatars[2].id = "0".into();
        assert!(AvatarScan::default().append(duplicate, "test", &mut |_| {}).is_err());
        assert!(AvatarScan::default().append(page(0..12, Some(13)), "test", &mut |_| {}).is_err());
        let mut scan = AvatarScan::default();
        assert_eq!(scan.append(page(0..100, Some(101)), "test", &mut |_| {}), Ok(false));
        assert!(scan.append(page(100..102, Some(102)), "test", &mut |_| {}).is_err());
    }

    #[test]
    fn checks_end_of_full_pages_and_cap() {
        assert_eq!(AvatarScan::default().append(page(0..100, Some(100)), "test", &mut |_| {}), Ok(true));
        let mut scan = AvatarScan::default();
        for start in (0..MAX_AVATARS).step_by(PAGE_SIZE) {
            assert_eq!(scan.append(page(start..start+PAGE_SIZE, None), "test", &mut |_| {}), Ok(false));
        }
        assert_eq!(scan.append(page(0..0, None), "test", &mut |_| {}), Ok(true));
        assert!(scan.append(page(MAX_AVATARS..MAX_AVATARS+1, None), "test", &mut |_| {}).is_err());
    }

    #[test]
    fn extract_auth_token_from_headers_returns_auth_cookie() {
        let mut headers = HeaderMap::new();
        headers.append(SET_COOKIE, HeaderValue::from_static("foo=bar; Path=/"));
        headers.append(
            SET_COOKIE,
            HeaderValue::from_static("auth=test-token; Path=/; HttpOnly"),
        );

        assert_eq!(
            extract_auth_token_from_headers(&headers).expect("auth token should exist"),
            "test-token"
        );
    }

    #[test]
    fn pick_two_factor_mode_prefers_totp() {
        let modes = vec!["emailOtp".to_string(), "totp".to_string()];

        assert_eq!(pick_two_factor_mode(Some(&modes)), Some("totp".to_string()));
    }

    #[test]
    fn parse_total_count_header_checks_supported_names() {
        let mut headers = HeaderMap::new();
        headers.insert("x-total-count", HeaderValue::from_static("42"));

        assert_eq!(parse_total_count_header(&headers), Some(42));
    }

    #[test]
    fn extract_uploaded_image_url_supports_versions_shape() {
        let value = json!({
            "versions": [
                { "file": { "url": "https://example.com/old.png" } },
                { "file": { "url": "https://example.com/latest.png" } }
            ]
        });

        assert_eq!(
            extract_uploaded_image_url(&value),
            Some("https://example.com/latest.png".to_string())
        );
    }

    #[test]
    fn extract_uploaded_image_url_supports_files_shape() {
        let value = json!({
            "files": {
                "image": "https://example.com/files-image.png"
            }
        });

        assert_eq!(
            extract_uploaded_image_url(&value),
            Some("https://example.com/files-image.png".to_string())
        );
    }
}
