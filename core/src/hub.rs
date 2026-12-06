use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::panic::AssertUnwindSafe;
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

pub const DEFAULT_HUB_URL: &str = "https://hub.spacestation14.com/";
pub const FALLBACK_HUB_URL: &str = "https://hub.fallback.spacestation14.com/";
pub const MIRROR_HUB_URL: &str = "https://cdn.spacestationmultiverse.com/wizden-hub-mirror/";
pub const DEFAULT_SERVER_PORT: u16 = 1212;

fn normalize_tag(tag: &str) -> String {
    let clean = tag.trim().to_lowercase();
    match clean.as_str() {
        "rp:med" | "rp:mrp" => "rp:medium".to_string(),
        "rp:lrp" => "rp:low".to_string(),
        "rp:hrp" => "rp:high".to_string(),
        _ => clean,
    }
}

fn merge_tags(primary: Vec<String>, extra: Vec<String>) -> Vec<String> {
    let mut merged: Vec<String> = Vec::new();
    for tag in primary.into_iter().chain(extra) {
        let tag = normalize_tag(&tag);
        if !tag.is_empty() && !merged.contains(&tag) {
            merged.push(tag);
        }
    }
    merged
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HubServer {
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub players: i64,
    #[serde(default)]
    pub soft_max_players: i64,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub preset: String,
    #[serde(default)]
    pub map: String,
    #[serde(default)]
    pub run_level: i64,
    #[serde(default)]
    pub round_id: i64,
    #[serde(default)]
    pub status_message: String,
    #[serde(default, rename = "roundStartTime", alias = "round_start_time")]
    pub round_start_time: String,
    #[serde(default)]
    pub panic_bunker: bool,
    #[serde(default)]
    pub baby_jail: bool,
    #[serde(default)]
    pub queue: i64,
    #[serde(default)]
    pub hub: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ServerPing {
    #[serde(rename = "url")]
    pub url: String,
    #[serde(rename = "ms")]
    pub ping_ms: u64,
    #[serde(rename = "online")]
    pub online: bool,
}

fn value_string(value: Option<&serde_json::Value>) -> String {
    match value {
        Some(serde_json::Value::String(text)) => text.clone(),
        Some(serde_json::Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

fn value_int(value: Option<&serde_json::Value>) -> i64 {
    match value {
        Some(serde_json::Value::Number(number)) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|value| value as i64))
            .unwrap_or(0),
        Some(serde_json::Value::String(text)) => text.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

fn value_player_count(value: Option<&serde_json::Value>) -> i64 {
    match value {
        Some(serde_json::Value::Array(items)) => items.len() as i64,
        other => value_int(other),
    }
}

fn value_bool(value: Option<&serde_json::Value>) -> bool {
    matches!(value, Some(serde_json::Value::Bool(true)))
}

fn value_strings(value: Option<&serde_json::Value>) -> Vec<String> {
    match value {
        Some(serde_json::Value::Array(items)) => items
            .iter()
            .filter_map(|item| item.as_str())
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

fn status_object(
    entry: &serde_json::Map<String, serde_json::Value>,
) -> Option<&serde_json::Map<String, serde_json::Value>> {
    entry
        .get("statusData")
        .or_else(|| entry.get("status"))
        .and_then(|value| value.as_object())
}

fn hub_server_from_value(value: &serde_json::Value) -> Option<HubServer> {
    let entry = value.as_object()?;
    let address = value_string(entry.get("address").or_else(|| entry.get("url")))
        .trim()
        .to_string();
    if address.is_empty() {
        return None;
    }
    let status = status_object(entry);
    Some(HubServer {
        address,
        name: value_string(status.and_then(|status| status.get("name"))),
        players: value_player_count(status.and_then(|status| status.get("players"))),
        soft_max_players: value_int(status.and_then(|status| status.get("soft_max_players"))).max(
            value_int(status.and_then(|status| status.get("softMaxPlayers"))),
        ),
        tags: merge_tags(
            value_strings(status.and_then(|status| status.get("tags"))),
            value_strings(entry.get("inferredTags")),
        ),
        preset: value_string(status.and_then(|status| status.get("preset"))),
        map: value_string(status.and_then(|status| status.get("map"))),
        run_level: value_int(status.and_then(|status| status.get("run_level"))),
        round_id: value_int(status.and_then(|status| status.get("round_id"))),
        status_message: value_string(status.and_then(|status| status.get("statusMessage"))),
        round_start_time: value_string(
            status
                .and_then(|status| status.get("round_start_time"))
                .or_else(|| status.and_then(|status| status.get("roundStartTime"))),
        ),
        panic_bunker: value_bool(status.and_then(|status| status.get("panic_bunker"))),
        baby_jail: value_bool(status.and_then(|status| status.get("baby_jail"))),
        queue: value_int(status.and_then(|status| status.get("queue"))),
        hub: String::new(),
    })
}

fn body_snippet(body: &str) -> String {
    let flat: String = body
        .chars()
        .map(|character| {
            if character.is_whitespace() {
                ' '
            } else {
                character
            }
        })
        .collect();
    let trimmed = flat.trim();
    let mut snippet: String = trimmed.chars().take(96).collect();
    if trimmed.chars().count() > 96 {
        snippet.push('…');
    }
    snippet
}

pub fn parse_hub_body(body: &str) -> Result<Vec<HubServer>, String> {
    let trimmed = body.trim();
    let array = if trimmed.starts_with('[') {
        trimmed
    } else {
        let start = trimmed.find('[');
        let end = trimmed.rfind(']');
        match (start, end) {
            (Some(start), Some(end)) if end > start => &trimmed[start..=end],
            _ => {
                return Err(format!(
                    "не удалось разобрать список серверов (ответ: {})",
                    body_snippet(trimmed)
                ))
            }
        }
    };
    let entries: Vec<serde_json::Value> = serde_json::from_str(array).map_err(|_| {
        format!(
            "не удалось разобрать список серверов (ответ: {})",
            body_snippet(trimmed)
        )
    })?;
    Ok(entries.iter().filter_map(hub_server_from_value).collect())
}

pub fn normalize_server_address(server_url: &str) -> String {
    let trimmed = server_url.trim();
    if let Some(rest) = trimmed.strip_prefix("ss14s://") {
        return format!("https://{rest}");
    }
    if let Some(rest) = trimmed.strip_prefix("ss14://") {
        return with_default_port("http", rest);
    }
    if trimmed.contains("://") || trimmed.is_empty() {
        return trimmed.to_string();
    }
    with_default_port("http", trimmed)
}

fn with_default_port(scheme: &str, rest: &str) -> String {
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    if authority.is_empty() || authority_has_explicit_port(authority) {
        return format!("{scheme}://{rest}");
    }
    format!("{scheme}://{authority}:{DEFAULT_SERVER_PORT}{tail}")
}

fn authority_has_explicit_port(authority: &str) -> bool {
    match authority.rfind(':') {
        Some(index) => {
            if authority.starts_with('[') {
                authority[..index].ends_with(']')
            } else {
                let digits = &authority[index + 1..];
                !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
            }
        }
        None => false,
    }
}

pub fn hub_url(value: &str) -> String {
    let trimmed = value.trim();
    let url = if trimmed.is_empty() {
        DEFAULT_HUB_URL.to_string()
    } else {
        trimmed.to_string()
    };
    if url.ends_with('/') {
        url
    } else {
        format!("{url}/")
    }
}

const HUB_ATTEMPT_DELAY: Duration = Duration::from_secs(3);

fn hub_stats() -> &'static Mutex<HashMap<String, u64>> {
    static STATS: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new();
    STATS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn successful_requests(url: &str) -> u64 {
    hub_stats()
        .lock()
        .ok()
        .and_then(|stats| stats.get(url).copied())
        .unwrap_or(0)
}

fn record_hub_success(url: &str) {
    if let Ok(mut stats) = hub_stats().lock() {
        *stats.entry(url.to_string()).or_insert(0) += 1;
    }
}

fn default_hub_candidates() -> Vec<String> {
    vec![
        DEFAULT_HUB_URL.to_string(),
        MIRROR_HUB_URL.to_string(),
        FALLBACK_HUB_URL.to_string(),
    ]
}

fn hub_candidates(hub: &str) -> Vec<String> {
    let url = hub_url(hub);
    let mut candidates: Vec<String> = if url == DEFAULT_HUB_URL {
        default_hub_candidates()
    } else {
        vec![url]
    };
    candidates.sort_by_key(|url| std::cmp::Reverse(successful_requests(url)));
    candidates
}

fn race_candidates<T, F>(
    count: usize,
    delay: Duration,
    attempt: F,
) -> Result<(T, usize), Vec<String>>
where
    T: Send + 'static,
    F: Fn(usize) -> Result<T, String> + Send + Sync + 'static,
{
    if count == 0 {
        return Err(vec!["список URL пуст".to_string()]);
    }
    let attempt = Arc::new(attempt);
    let (sender, receiver) = mpsc::channel::<(usize, Result<T, String>)>();
    let mut original = Some(sender);
    let mut started = 0usize;
    let mut errors: Vec<Option<String>> = vec![None; count];
    loop {
        if started < count {
            let index = started;
            started += 1;
            let attempt = Arc::clone(&attempt);
            let sender = original
                .as_ref()
                .expect("sender alive until all started")
                .clone();
            thread::spawn(move || {
                let result = std::panic::catch_unwind(AssertUnwindSafe(|| attempt(index)))
                    .unwrap_or_else(|_| Err("попытка завершилась аварийно".to_string()));
                let _ = sender.send((index, result));
            });
            if started == count {
                drop(original.take());
            }
        }
        let message = if started < count {
            match receiver.recv_timeout(delay) {
                Ok(message) => message,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match receiver.recv() {
                Ok(message) => message,
                Err(_) => break,
            }
        };
        let (index, result) = message;
        match result {
            Ok(value) => return Ok((value, index)),
            Err(error) => errors[index] = Some(error),
        }
    }
    let failures: Vec<String> = errors.into_iter().flatten().collect();
    Err(if failures.is_empty() {
        vec!["хаб недоступен".to_string()]
    } else {
        failures
    })
}

fn fetch_hub_servers(hub: &str) -> Result<(Vec<HubServer>, Vec<String>), String> {
    let candidates = Arc::new(hub_candidates(hub));
    let attempt_candidates = Arc::clone(&candidates);
    match race_candidates(candidates.len(), HUB_ATTEMPT_DELAY, move |index| {
        fetch_hub_at(&attempt_candidates[index])
    }) {
        Ok(((servers, notes), index)) => {
            record_hub_success(&candidates[index]);
            Ok((servers, notes))
        }
        Err(failures) => Err(failures.join("; ")),
    }
}

fn hub_client() -> Result<reqwest::blocking::Client, String> {
    crate::http::with_route(
        reqwest::blocking::Client::builder(),
        crate::http::Route::Launcher,
    )
    .timeout(Duration::from_secs(20))
    .build()
    .map_err(|error| error.to_string())
}

fn fetch_once(
    client: &reqwest::blocking::Client,
    endpoint: &str,
) -> Result<Vec<HubServer>, String> {
    let response = client
        .get(endpoint)
        .send()
        .map_err(|error| format!("хаб недоступен: {error}"))?;
    let response = response
        .error_for_status()
        .map_err(|error| format!("хаб ответил с ошибкой: {error}"))?;
    let body = response
        .text()
        .map_err(|error| format!("хаб оборвал ответ: {error}"))?;
    parse_hub_body(&body)
}

fn builtin_hub(url: &str) -> bool {
    url == DEFAULT_HUB_URL || url == MIRROR_HUB_URL || url == FALLBACK_HUB_URL
}

const WRAPPER_BODY_LIMIT: usize = 512 * 1024;
const WRAPPER_MAX_BASES: usize = 8;

fn html_body(body: &str) -> bool {
    let trimmed = body.trim_start();
    let lowered = trimmed.to_ascii_lowercase();
    trimmed.starts_with('<') || lowered.contains("<html")
}

fn snap_floor(text: &str, mut index: usize) -> usize {
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn snap_ceil(text: &str, mut index: usize) -> usize {
    while index < text.len() && !text.is_char_boundary(index) {
        index += 1;
    }
    index
}

fn scheme_to_http(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("ss14s://") {
        format!("https://{rest}")
    } else if let Some(rest) = url.strip_prefix("ss14://") {
        format!("http://{rest}")
    } else {
        url.to_string()
    }
}

fn push_base(bases: &mut Vec<String>, value: &str) {
    let url = value.trim().replace("&amp;", "&");
    let url = scheme_to_http(&url);
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return;
    }
    let base = url.trim_end_matches('/');
    let base = base.strip_suffix("/api/servers").unwrap_or(base);
    let base = base.to_string();
    if base.is_empty() || base.len() > 256 {
        return;
    }
    if bases.contains(&base) || bases.len() >= WRAPPER_MAX_BASES {
        return;
    }
    bases.push(base);
}

fn extract_hub_bases(body: &str) -> Vec<String> {
    let mut bases: Vec<String> = Vec::new();
    let limit = snap_floor(body, WRAPPER_BODY_LIMIT);
    let limited = &body[..limit];
    let lower = limited.to_ascii_lowercase();
    let mut scan = 0usize;
    while let Some(offset) = lower[scan..].find("api/servers") {
        let anchor = scan + offset;
        let window_start = snap_floor(limited, anchor.saturating_sub(512));
        let window = &limited[window_start..anchor];
        if let Some(cut) = window.rfind("://") {
            let scheme_start = snap_floor(
                limited,
                window_start
                    + window[..cut]
                        .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '.'))
                        .map(|pos| pos + 1)
                        .unwrap_or(0),
            );
            push_base(&mut bases, &limited[scheme_start..anchor]);
        }
        scan = snap_ceil(limited, anchor + "api/servers".len());
    }
    if let Some(meta) = lower.find("http-equiv=\"refresh\"") {
        let tail_end = snap_ceil(&lower, meta + 400).min(lower.len());
        let tail = &lower[meta..tail_end];
        if let Some(url_at) = tail.find("url=") {
            let rest = limited[meta + url_at + 4..].trim_start();
            let rest = rest
                .strip_prefix('"')
                .or_else(|| rest.strip_prefix('\''))
                .unwrap_or(rest);
            let end = rest.find(['"', '\'', '>']).unwrap_or(rest.len());
            push_base(&mut bases, &rest[..end]);
        }
    }
    let mut scan = 0usize;
    while bases.len() < WRAPPER_MAX_BASES {
        let Some(offset) = lower[scan..].find("://") else {
            break;
        };
        let cut = scan + offset;
        let start = snap_floor(
            limited,
            limited[..cut]
                .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '.'))
                .map(|pos| pos + 1)
                .unwrap_or(0),
        );
        let end = lower[start..]
            .find(['"', '\'', '<', '>', ' ', ')'])
            .map(|pos| start + pos)
            .unwrap_or(limited.len());
        let url = &limited[start..end];
        let host = url
            .split_once("://")
            .map(|(_, rest)| {
                rest.split(['/', ':', '?', '#'])
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase()
            })
            .unwrap_or_default();
        if host.contains("hub") {
            push_base(&mut bases, url);
        }
        if end <= scan {
            break;
        }
        scan = end;
    }
    bases
}

fn resolve_wrapper(
    client: &reqwest::blocking::Client,
    page: &str,
) -> Option<(String, Vec<HubServer>)> {
    let response = client.get(page).send().ok()?;
    let response = response.error_for_status().ok()?;
    let body = response.text().ok()?;
    if !html_body(&body) {
        return None;
    }
    for base in extract_hub_bases(&body) {
        if let Ok(servers) = fetch_once(client, &format!("{base}/api/servers")) {
            return Some((format!("{base}/"), servers));
        }
    }
    None
}

fn fetch_hub_at(hub: &str) -> Result<(Vec<HubServer>, Vec<String>), String> {
    let client = hub_client()?;
    let url = hub_url(hub);
    let endpoint = format!("{url}api/servers");
    match fetch_once(&client, &endpoint) {
        Ok(servers) => Ok((servers, Vec::new())),
        Err(error) => {
            if builtin_hub(&url) {
                return Err(error);
            }
            let Some((base, servers)) = resolve_wrapper(&client, &url) else {
                return Err(error);
            };
            Ok((
                servers,
                vec![format!("«{url}» — страница-обёртка, хаб найден на {base}")],
            ))
        }
    }
}

pub fn fetch_servers(hub: &str) -> Result<Vec<HubServer>, String> {
    fetch_hub_servers(hub).map(|(servers, _)| servers)
}

const SERVER_CACHE_STALE_AFTER_SECS: u64 = 12 * 60 * 60;

fn server_cache_path() -> Option<std::path::PathBuf> {
    crate::config::config_dir().map(|dir| dir.join("server_cache.json"))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0)
}

fn save_server_cache_at(path: &std::path::Path, servers: &[HubServer]) {
    let payload = serde_json::json!({
        "savedAt": unix_now(),
        "servers": servers,
    });
    if std::fs::create_dir_all(path.parent().unwrap_or(path)).is_ok() {
        let _ = std::fs::write(path, payload.to_string());
    }
}

fn load_server_cache_at(path: &std::path::Path) -> Option<(Vec<HubServer>, u64)> {
    let raw = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let saved_at = value
        .get("savedAt")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let servers: Vec<HubServer> =
        serde_json::from_value(value.get("servers").cloned().unwrap_or_default()).ok()?;
    Some((servers, saved_at))
}

fn save_server_cache(servers: &[HubServer]) {
    if let Some(path) = server_cache_path() {
        save_server_cache_at(&path, servers);
    }
}

fn cache_age_minutes(saved_at: u64) -> u64 {
    unix_now().saturating_sub(saved_at) / 60
}

fn offline_notice(saved_at: u64) -> String {
    let age = cache_age_minutes(saved_at);
    let stale = unix_now().saturating_sub(saved_at) > SERVER_CACHE_STALE_AFTER_SECS;
    if stale {
        format!(
            "офлайн-режим: показан кэш списка серверов, возраст {} мин (кэш устарел)",
            age
        )
    } else {
        format!(
            "офлайн-режим: показан кэш списка серверов, возраст {} мин",
            age
        )
    }
}

fn offline_from_cache(warnings: Vec<String>) -> Result<(Vec<HubServer>, Vec<String>), String> {
    let cache = server_cache_path().and_then(|path| load_server_cache_at(&path));
    match cache {
        Some((servers, saved_at)) if !servers.is_empty() => {
            let mut notices = vec![offline_notice(saved_at)];
            notices.extend(warnings);
            Ok((servers, notices))
        }
        _ => Err(warnings.join("; ")),
    }
}

fn hub_jobs(hubs: &[String]) -> Vec<(String, String)> {
    let mut jobs: Vec<(String, String)> = vec![(DEFAULT_HUB_URL.to_string(), String::new())];
    for hub in hubs {
        let url = hub_url(hub);
        if url == DEFAULT_HUB_URL || url == MIRROR_HUB_URL {
            continue;
        }
        if jobs.iter().any(|(existing, _)| *existing == url) {
            continue;
        }
        jobs.push((url.clone(), url));
    }
    jobs
}

type HubFetch = Result<(Vec<HubServer>, Vec<String>), String>;

pub fn fetch_servers_multi(hubs: &[String]) -> Result<(Vec<HubServer>, Vec<String>), String> {
    let jobs = hub_jobs(hubs);
    let results: Vec<HubFetch> = thread::scope(|scope| {
        let handles: Vec<_> = jobs
            .iter()
            .map(|(url, label)| {
                let url = url.clone();
                let label = label.clone();
                scope.spawn(move || {
                    fetch_hub_servers(&url).map(|(mut servers, notes)| {
                        for server in servers.iter_mut() {
                            if !label.is_empty() {
                                server.hub = label.clone();
                            }
                        }
                        (servers, notes)
                    })
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect()
    });
    let mut merged: Vec<HubServer> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut warnings: Vec<String> = Vec::new();
    for result in results {
        match result {
            Ok((servers, notes)) => {
                warnings.extend(notes);
                for server in servers {
                    let key = server.address.trim().to_ascii_lowercase();
                    if key.is_empty() || !seen.insert(key) {
                        continue;
                    }
                    merged.push(server);
                }
            }
            Err(message) => warnings.push(message),
        }
    }
    if merged.is_empty() {
        if warnings.is_empty() {
            return Ok((merged, warnings));
        }
        return offline_from_cache(warnings);
    }
    merged.sort_by(|left, right| {
        right
            .players
            .cmp(&left.players)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    save_server_cache(&merged);
    Ok((merged, warnings))
}

fn ping_client() -> Result<reqwest::blocking::Client, String> {
    crate::http::with_route(
        reqwest::blocking::Client::builder(),
        crate::http::Route::Launcher,
    )
    .timeout(Duration::from_secs(5))
    .connect_timeout(Duration::from_secs(5))
    .build()
    .map_err(|error| error.to_string())
}

pub fn ping_server(url: &str) -> ServerPing {
    let address = normalize_server_address(url);
    let endpoint = format!("{}/status", address.trim_end_matches('/'));
    let client = match ping_client() {
        Ok(client) => client,
        Err(_) => {
            return ServerPing {
                url: url.to_string(),
                ping_ms: 0,
                online: false,
            }
        }
    };
    let started = Instant::now();
    let online = client
        .get(endpoint)
        .send()
        .map(|response| response.status().is_success())
        .unwrap_or(false);
    ServerPing {
        url: url.to_string(),
        ping_ms: started.elapsed().as_millis() as u64,
        online,
    }
}

pub fn ping_servers(urls: &[String]) -> Vec<ServerPing> {
    thread::scope(|scope| {
        let handles: Vec<_> = urls
            .iter()
            .map(|url| {
                let url = url.clone();
                scope.spawn(move || ping_server(&url))
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_schemes() {
        assert_eq!(
            normalize_server_address("ss14s://cinka.ru/meow/3d"),
            "https://cinka.ru/meow/3d"
        );
        assert_eq!(
            normalize_server_address("ss14://wormix14.site"),
            "http://wormix14.site:1212"
        );
        assert_eq!(
            normalize_server_address("ss14://wormix14.site:4002/"),
            "http://wormix14.site:4002/"
        );
        assert_eq!(
            normalize_server_address("wormix14.site"),
            "http://wormix14.site:1212"
        );
        assert_eq!(
            normalize_server_address("wormix14.site/status"),
            "http://wormix14.site:1212/status"
        );
        assert_eq!(
            normalize_server_address("ss14://[2001:db8::1]"),
            "http://[2001:db8::1]:1212"
        );
        assert_eq!(
            normalize_server_address("ss14://[2001:db8::1]:4002"),
            "http://[2001:db8::1]:4002"
        );
        assert_eq!(
            normalize_server_address("https://example.com"),
            "https://example.com"
        );
    }

    #[test]
    fn counts_player_lists() {
        let raw = r#"[
            {"address":"ss14://a.example","statusData":{"name":"A","players":["x","y","z"]}},
            {"address":"ss14://b.example","statusData":{"name":"B","players":7,"softMaxPlayers":64}}
        ]"#;
        let servers = parse_hub_body(raw).unwrap();
        assert_eq!(servers[0].players, 3);
        assert_eq!(servers[1].players, 7);
        assert_eq!(servers[1].soft_max_players, 64);
    }

    #[test]
    fn tolerates_null_fields() {
        let raw = r#"[
            {"address":"ss14://a.example","statusData":{"name":"A","map":null,"preset":null,"tags":null,"round_start_time":null,"queue":null}},
            {"address":"ss14://b.example","statusData":null},
            {"address":"ss14://c.example","statusData":{"name":"C","tags":["rp:med","lang:ru"],"panic_bunker":true,"baby_jail":false},"inferredTags":["rp:med","18+"]}
        ]"#;
        let servers = parse_hub_body(raw).unwrap();
        assert_eq!(servers.len(), 3);
        assert_eq!(servers[0].map, "");
        assert_eq!(servers[0].preset, "");
        assert!(servers[0].tags.is_empty());
        assert_eq!(servers[0].round_start_time, "");
        assert_eq!(servers[0].queue, 0);
        assert_eq!(servers[1].name, "");
        assert!(servers[1].tags.is_empty());
        assert_eq!(servers[2].tags, vec!["rp:medium", "lang:ru", "18+"]);
        assert!(servers[2].panic_bunker);
        assert!(!servers[2].baby_jail);
    }

    #[test]
    fn normalizes_rp_aliases() {
        assert_eq!(normalize_tag("rp:med"), "rp:medium");
        assert_eq!(normalize_tag("rp:mrp"), "rp:medium");
        assert_eq!(normalize_tag("rp:lrp"), "rp:low");
        assert_eq!(normalize_tag("rp:hrp"), "rp:high");
        assert_eq!(normalize_tag("rp:low"), "rp:low");
        assert_eq!(normalize_tag("lang:RU"), "lang:ru");
        assert_eq!(merge_tags(vec!["rp:med".into()], vec![]), vec!["rp:medium"]);
        assert_eq!(
            merge_tags(vec!["lang:ru".into()], vec!["lang:ru".into()]),
            vec!["lang:ru"]
        );
    }

    #[test]
    fn parses_hub_payload() {
        let raw = r#"[
            {"address":"ss14://wormix14.site","statusData":{"name":"Wormix","players":32,"soft_max_players":40,"tags":["lang:ru"],"preset":"Гриншифт","map":"Box","run_level":1,"round_id":1437,"statusMessage":"привет","round_start_time":"2026-01-01T10:00:00Z"}},
            {"address":"ss14s://erida.example.net","statusData":{"name":"Эрида","players":25}}
        ]"#;
        let servers = parse_hub_body(raw).unwrap();
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0].players, 32);
        assert_eq!(servers[0].soft_max_players, 40);
        assert_eq!(servers[0].status_message, "привет");
        assert_eq!(servers[0].round_start_time, "2026-01-01T10:00:00Z");
        assert_eq!(servers[1].soft_max_players, 0);
        assert_eq!(servers[1].round_start_time, "");
        assert!(!servers[0].panic_bunker);
    }

    #[test]
    fn skips_junk_and_coerces_types() {
        let raw = r#"[
            42,
            null,
            "string entry",
            {"statusData":{"name":"no address"}},
            {"address":"ss14://a.example","statusData":"offline","inferredTags":["lang:ru",null,""]},
            {"address":"ss14://b.example","statusData":{"name":"B","players":12.7,"soft_max_players":"40","tags":["rp:lrp",null],"queue":"3","panic_bunker":1}}
        ]"#;
        let servers = parse_hub_body(raw).unwrap();
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0].address, "ss14://a.example");
        assert!(servers[0].name.is_empty());
        assert_eq!(servers[0].tags, vec!["lang:ru"]);
        assert_eq!(servers[0].players, 0);
        assert_eq!(servers[1].name, "B");
        assert_eq!(servers[1].players, 12);
        assert_eq!(servers[1].soft_max_players, 40);
        assert_eq!(servers[1].tags, vec!["rp:low"]);
        assert_eq!(servers[1].queue, 3);
        assert!(!servers[1].panic_bunker);
    }

    #[test]
    fn empty_list_is_valid() {
        assert!(parse_hub_body("[]").unwrap().is_empty());
        assert!(parse_hub_body("  \n[] ").unwrap().is_empty());
    }

    #[test]
    fn extracts_array_from_wrapped_body() {
        let servers = parse_hub_body(
            "сервер вернул {\"ok\":true} [ {\"address\":\"ss14://a.example\",\"statusData\":{\"name\":\"A\"}} ] конец",
        )
        .unwrap();
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "A");
    }

    #[test]
    fn garbage_body_reports_snippet() {
        let error = parse_hub_body("<html>access denied</html>").unwrap_err();
        assert!(error.contains("не удалось разобрать список серверов"));
        assert!(error.contains("access denied"));
    }

    #[test]
    fn accepts_status_alias_and_url_field() {
        let raw = r#"[{"url":"ss14://a.example","status":{"name":"A","players":5}}]"#;
        let servers = parse_hub_body(raw).unwrap();
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].address, "ss14://a.example");
        assert_eq!(servers[0].name, "A");
        assert_eq!(servers[0].players, 5);
    }

    #[test]
    fn hub_url_appends_slash() {
        assert_eq!(hub_url(""), DEFAULT_HUB_URL);
        assert_eq!(
            hub_url("https://hub.example.com"),
            "https://hub.example.com/"
        );
    }

    #[test]
    fn ping_payload_serializes() {
        let ping = ServerPing {
            url: "ss14://wormix14.site".into(),
            ping_ms: 42,
            online: true,
        };
        let raw = serde_json::to_string(&ping).unwrap();
        assert!(raw.contains("\"url\":\"ss14://wormix14.site\""));
        assert!(raw.contains("\"ms\":42"));
        assert!(raw.contains("\"online\":true"));
    }

    #[test]
    fn race_returns_first_success() {
        let (value, index) = race_candidates(3, Duration::from_millis(30), |index| match index {
            0 => Err("первая упала".to_string()),
            1 => {
                thread::sleep(Duration::from_millis(40));
                Ok("вторая".to_string())
            }
            _ => Err("третья упала".to_string()),
        })
        .unwrap();
        assert_eq!(index, 1);
        assert_eq!(value, "вторая");
    }

    #[test]
    fn race_starts_candidates_with_stagger() {
        let stamps = Arc::new(Mutex::new(Vec::<(usize, Instant)>::new()));
        let closure_stamps = Arc::clone(&stamps);
        let (_, index) = race_candidates(2, Duration::from_millis(120), move |index| {
            closure_stamps.lock().unwrap().push((index, Instant::now()));
            if index == 0 {
                thread::sleep(Duration::from_millis(500));
            }
            Ok(format!("кандидат {index}"))
        })
        .unwrap();
        assert_eq!(index, 1);
        let stamps = stamps.lock().unwrap().clone();
        assert_eq!(stamps.len(), 2);
        let started_at = |index: usize| {
            stamps
                .iter()
                .find(|(candidate, _)| *candidate == index)
                .map(|(_, instant)| *instant)
                .expect("candidate stamp")
        };
        let gap = started_at(1).duration_since(started_at(0));
        assert!(gap >= Duration::from_millis(80), "задержка старта: {gap:?}");
    }

    #[test]
    fn race_collects_errors_of_all_candidates() {
        let failures = race_candidates::<String, _>(2, Duration::from_millis(20), |index| {
            Err(format!("отказ {index}"))
        })
        .unwrap_err();
        assert_eq!(failures, vec!["отказ 0".to_string(), "отказ 1".to_string()]);
    }

    #[test]
    fn race_rejects_empty_candidate_list() {
        let error =
            race_candidates(0, Duration::from_millis(10), |_| Ok(String::new())).unwrap_err();
        assert_eq!(error, vec!["список URL пуст".to_string()]);
    }

    #[test]
    fn hub_candidates_use_stats_order() {
        record_hub_success(FALLBACK_HUB_URL);
        let candidates = hub_candidates("");
        assert_eq!(
            candidates,
            vec![
                FALLBACK_HUB_URL.to_string(),
                DEFAULT_HUB_URL.to_string(),
                MIRROR_HUB_URL.to_string()
            ]
        );
        let candidates = hub_candidates("https://hub.example.com");
        assert_eq!(candidates, vec!["https://hub.example.com/".to_string()]);
    }

    #[test]
    fn default_hub_races_mirror_before_fallback() {
        assert_eq!(
            default_hub_candidates(),
            vec![
                DEFAULT_HUB_URL.to_string(),
                MIRROR_HUB_URL.to_string(),
                FALLBACK_HUB_URL.to_string()
            ]
        );
    }

    #[test]
    fn hub_jobs_skip_default_mirror_and_duplicates() {
        let jobs = hub_jobs(&[
            MIRROR_HUB_URL.to_string(),
            "https://hub.example.com/".to_string(),
            "https://hub.example.com".to_string(),
            DEFAULT_HUB_URL.to_string(),
        ]);
        assert_eq!(
            jobs,
            vec![
                (DEFAULT_HUB_URL.to_string(), String::new()),
                (
                    "https://hub.example.com/".to_string(),
                    "https://hub.example.com/".to_string()
                ),
            ]
        );
    }

    #[test]
    fn builtin_hub_urls_recognized() {
        assert!(builtin_hub(DEFAULT_HUB_URL));
        assert!(builtin_hub(MIRROR_HUB_URL));
        assert!(builtin_hub(FALLBACK_HUB_URL));
        assert!(!builtin_hub("https://hub.example.com/"));
    }

    #[test]
    fn html_body_detection() {
        assert!(html_body("<!DOCTYPE html><html>"));
        assert!(html_body("  <HTML><body>"));
        assert!(html_body("<br/>"));
        assert!(!html_body("[]"));
        assert!(!html_body("{\"ok\":true}"));
    }

    #[test]
    fn wrapper_schemes_convert_to_http() {
        assert_eq!(
            scheme_to_http("ss14s://hub.example/"),
            "https://hub.example/"
        );
        assert_eq!(scheme_to_http("ss14://hub.example/"), "http://hub.example/");
        assert_eq!(
            scheme_to_http("https://hub.example/"),
            "https://hub.example/"
        );
    }

    #[test]
    fn extracts_base_from_api_anchor() {
        let page = r#"<html><body><script>fetch("https://hub.example.com/api/servers")</script></body></html>"#;
        assert_eq!(extract_hub_bases(page), vec!["https://hub.example.com"]);
        let page = r#"url: 'https://cdn.example.com/mirror/api/servers?limit=10'"#;
        assert_eq!(
            extract_hub_bases(page),
            vec!["https://cdn.example.com/mirror"]
        );
        let page = "ss14s://hub.example.net/api/servers";
        assert_eq!(extract_hub_bases(page), vec!["https://hub.example.net"]);
    }

    #[test]
    fn extracts_base_from_meta_refresh() {
        let page = r#"<html><head><meta http-equiv="refresh" content="0; url='https://hub.example.com/'"></head></html>"#;
        assert_eq!(extract_hub_bases(page), vec!["https://hub.example.com"]);
        let page = r#"<meta http-equiv="Refresh" content="0; url=https://hub.example.com/hub/">"#;
        assert_eq!(extract_hub_bases(page), vec!["https://hub.example.com/hub"]);
    }

    #[test]
    fn extracts_base_from_hub_host_link() {
        let page = r#"<p>Добавьте хаб <a href="https://hub.example.com/">в лаунчер</a> или <a href="https://example.com/page">сайт</a></p>"#;
        assert_eq!(extract_hub_bases(page), vec!["https://hub.example.com"]);
    }

    #[test]
    fn caps_extracted_bases() {
        let page: String = (0..12)
            .map(|index| format!(r#"<a href="https://hub{index}.example.com/">x</a>"#))
            .collect();
        assert_eq!(extract_hub_bases(&page).len(), WRAPPER_MAX_BASES);
    }

    #[test]
    fn hub_stats_count_successes() {
        record_hub_success("https://stats.example/");
        record_hub_success("https://stats.example/");
        assert_eq!(successful_requests("https://stats.example/"), 2);
        assert_eq!(successful_requests("https://stats.example/2/"), 0);
    }

    #[test]
    fn server_cache_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "illusio-cache-test-{}-{}",
            std::process::id(),
            line!()
        ));
        let path = dir.join("server_cache.json");
        let _ = std::fs::remove_file(&path);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(load_server_cache_at(&path).is_none());

        let servers = vec![HubServer {
            address: "ss14://a.example".into(),
            name: "A".into(),
            players: 3,
            ..Default::default()
        }];
        save_server_cache_at(&path, &servers);
        let (loaded, saved_at) = load_server_cache_at(&path).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "A");
        assert_eq!(loaded[0].players, 3);
        assert!(saved_at <= unix_now());
        assert_eq!(cache_age_minutes(saved_at), 0);

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn server_cache_rejects_corrupt_and_wrong_shape() {
        let dir = std::env::temp_dir().join(format!(
            "illusio-cache-test-{}-{}",
            std::process::id(),
            line!()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("server_cache.json");

        std::fs::write(&path, "{not json").unwrap();
        assert!(load_server_cache_at(&path).is_none());

        std::fs::write(&path, r#"{"savedAt":1,"servers":"мусор"}"#).unwrap();
        assert!(load_server_cache_at(&path).is_none());

        std::fs::write(&path, r#"{"servers":[]}"#).unwrap();
        let (loaded, saved_at) = load_server_cache_at(&path).unwrap();
        assert!(loaded.is_empty());
        assert_eq!(saved_at, 0);

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn offline_notice_reports_age_and_staleness() {
        let now = unix_now();
        let fresh = offline_notice(now);
        assert!(fresh.contains("возраст 0 мин"));
        assert!(!fresh.contains("устарел"));
        let stale = offline_notice(now - (SERVER_CACHE_STALE_AFTER_SECS + 3600));
        assert!(stale.contains("возраст"));
        assert!(stale.contains("устарел"));
    }
}
