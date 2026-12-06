//! Каталог модов: JSON-список с версиями поверх HTTP, кэш с офлайн-режимом,
//! скачивание модов в каталог модов. Поля записи повторяют манифест мода
//! (`illusio.json`) плюс `url`/`file`/`kind` для скачивания.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::http;

const CACHE_FILE: &str = "catalog.json";
const FETCH_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CatalogEntry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub engine: String,
    #[serde(default)]
    pub fork: String,
    #[serde(default, rename = "dependencies")]
    pub deps: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Catalog {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub fetched_at: u64,
    #[serde(default, rename = "mods")]
    pub entries: Vec<CatalogEntry>,
}

fn catalog_client() -> Result<reqwest::blocking::Client, String> {
    http::with_route(reqwest::blocking::Client::builder(), http::Route::Launcher)
        .timeout(FETCH_TIMEOUT)
        .user_agent(crate::http::user_agent())
        .build()
        .map_err(|error| error.to_string())
}

fn download_client() -> Result<reqwest::blocking::Client, String> {
    http::with_route(reqwest::blocking::Client::builder(), http::Route::Updates)
        .timeout(DOWNLOAD_TIMEOUT)
        .user_agent(crate::http::user_agent())
        .build()
        .map_err(|error| error.to_string())
}

fn cache_path() -> Option<PathBuf> {
    crate::config::config_dir().map(|dir| dir.join(CACHE_FILE))
}

fn parse_catalog(raw: &str) -> Result<Catalog, String> {
    let trimmed = raw.trim();
    let value: serde_json::Value =
        serde_json::from_str(trimmed).map_err(|error| format!("список не JSON: {error}"))?;
    let entries: Vec<CatalogEntry> = if value["mods"].is_array() {
        serde_json::from_value(value["mods"].clone())
            .map_err(|error| format!("список битый: {error}"))?
    } else if value.is_array() {
        serde_json::from_value(value).map_err(|error| format!("список битый: {error}"))?
    } else {
        return Err("в списке нет массива mods".into());
    };
    Ok(Catalog {
        entries,
        ..Catalog::default()
    })
}

fn load_cache() -> Option<Catalog> {
    let path = cache_path()?;
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn save_cache(catalog: &Catalog) {
    let Some(path) = cache_path() else {
        return;
    };
    if let Ok(raw) = serde_json::to_string(catalog) {
        let _ = fs::write(path, raw);
    }
}

fn now_stamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0)
}

/// Свежий список; при сетевой ошибке — кэш с пометкой устаревания.
pub fn fetch(url: &str) -> Result<(Catalog, bool), String> {
    let url = url.trim();
    if url.is_empty() {
        return Err("URL каталога не задан".into());
    }
    if !http_url(url) {
        return Err("поддерживаются только ссылки http и https".into());
    }
    let client = catalog_client()?;
    let result = client
        .get(url)
        .send()
        .and_then(|response| response.error_for_status())
        .and_then(|response| response.text());
    match result {
        Ok(body) => {
            let mut catalog = parse_catalog(&body)?;
            catalog.url = url.to_string();
            catalog.fetched_at = now_stamp();
            save_cache(&catalog);
            Ok((catalog, false))
        }
        Err(error) => {
            let cache = load_cache().ok_or_else(|| format!("каталог недоступен: {error}"))?;
            Ok((cache, true))
        }
    }
}

/// Имя файла для записи: явное `file` или последний сегмент пути URL без query.
pub fn entry_file(entry: &CatalogEntry) -> String {
    let explicit = entry.file.trim();
    if !explicit.is_empty() {
        return Path::new(explicit)
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| explicit.to_string());
    }
    let cleaned = entry.url.trim().split(['?', '#']).next().unwrap_or("");
    let path = match cleaned.split_once("://") {
        Some((_, rest)) => match rest.split_once('/') {
            Some((_, path)) => path,
            None => return String::new(),
        },
        None => cleaned,
    };
    if path.is_empty() || path.ends_with('/') {
        return String::new();
    }
    path.rsplit('/').next().unwrap_or("").to_string()
}

/// Скачивание мода в каталог модов; запись атомарная (tmp → rename).
pub fn download(entry: &CatalogEntry) -> Result<(PathBuf, u64), String> {
    let url = entry.url.trim();
    if url.is_empty() || !http_url(url) {
        return Err("у записи нет корректной ссылки".into());
    }
    let file = entry_file(entry);
    if file.is_empty() || file.contains('/') || file.contains('\\') || file == ".." || file == "." {
        return Err("не удалось определить имя файла мода".into());
    }
    let dir = crate::config::mods_dir().ok_or("каталог конфигурации не найден")?;
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let dest = dir.join(&file);
    // Счётчик в имени: два параллельных скачивания одной записи не пишут в один файл.
    static DOWNLOAD_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = DOWNLOAD_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = dir.join(format!("{file}.part-{}-{seq}", std::process::id()));

    let client = download_client()?;
    let mut response = client
        .get(url)
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(|error| format!("скачивание не удалось: {error}"))?;
    let mut out = fs::File::create(&tmp).map_err(|error| error.to_string())?;
    let size = std::io::copy(&mut response, &mut out)
        .map_err(|error| format!("скачивание оборвалось: {error}"))?;
    out.flush().map_err(|error| error.to_string())?;
    drop(out);
    fs::rename(&tmp, &dest).map_err(|error| error.to_string())?;
    Ok((dest, size))
}

fn http_url(target: &str) -> bool {
    let Some((scheme, rest)) = target.split_once("://") else {
        return false;
    };
    !rest.is_empty()
        && (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mods_array() {
        let catalog =
            parse_catalog(r#"{"mods":[{"id":"a","version":"1.0","url":"https://x/a.dll"}]}"#)
                .unwrap();
        assert_eq!(catalog.entries.len(), 1);
        assert_eq!(catalog.entries[0].id, "a");
        assert_eq!(catalog.entries[0].url, "https://x/a.dll");
    }

    #[test]
    fn parses_bare_array() {
        let catalog = parse_catalog(r#"[{"id":"b","url":"https://x/b.zip"}]"#).unwrap();
        assert_eq!(catalog.entries.len(), 1);
        assert_eq!(catalog.entries[0].kind, "");
    }

    #[test]
    fn rejects_broken_lists() {
        assert!(parse_catalog("nope").is_err());
        assert!(parse_catalog(r#"{"mods":"no"}"#).is_err());
        assert!(parse_catalog(r#"{"other":1}"#).is_err());
    }

    #[test]
    fn rejects_bad_urls() {
        assert!(fetch("").is_err());
        assert!(fetch("ftp://host/list.json").is_err());
    }

    #[test]
    fn download_rejects_bad_entries() {
        assert!(download(&CatalogEntry::default()).is_err());
        assert!(download(&CatalogEntry {
            url: "ftp://x/mod.dll".into(),
            ..Default::default()
        })
        .is_err());
        assert!(download(&CatalogEntry {
            url: "https://x/mod.dll".into(),
            file: "../escape.dll".into(),
            ..Default::default()
        })
        .is_err());
    }

    #[test]
    fn entry_file_resolution() {
        assert_eq!(
            entry_file(&CatalogEntry {
                file: "Mod.dll".into(),
                ..Default::default()
            }),
            "Mod.dll"
        );
        assert_eq!(
            entry_file(&CatalogEntry {
                url: "https://host/path/Pack.zip?token=1".into(),
                ..Default::default()
            }),
            "Pack.zip"
        );
        assert_eq!(
            entry_file(&CatalogEntry {
                url: "https://host/".into(),
                ..Default::default()
            }),
            ""
        );
        assert_eq!(
            entry_file(&CatalogEntry {
                file: "/weird/dir/Name.dll".into(),
                ..Default::default()
            }),
            "Name.dll"
        );
    }
}
