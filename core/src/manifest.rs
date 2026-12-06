//! Манифест мода `illusio.json` — имя, версия, автор, целевой форк/движок, зависимости.
//!
//! Поиск манифеста для DLL (по убыванию приоритета):
//! 1. `<stem>.illusio.json` рядом с DLL;
//! 2. `illusio.json` в папке, где поле `main` называет эту DLL;
//! 3. `illusio.json` в папке, где эта DLL единственная.
//!
//! Для zip-оверлея — `illusio.json` в корне архива.

use serde::Deserialize;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const MANIFEST_SUFFIX: &str = ".illusio.json";
pub const MANIFEST_FILE: &str = "illusio.json";

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ModManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub main: String,
    pub engine: String,
    pub fork: String,
    #[serde(alias = "dependencies")]
    pub deps: Vec<String>,
    pub preload: Option<bool>,
}

impl ModManifest {
    pub fn parse(raw: &str) -> Option<ModManifest> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || !trimmed.starts_with('{') {
            return None;
        }
        serde_json::from_str(trimmed).ok()
    }

    pub fn preload(&self) -> Option<bool> {
        self.preload
    }

    pub fn is_empty(&self) -> bool {
        self.id.trim().is_empty()
            && self.name.trim().is_empty()
            && self.version.trim().is_empty()
            && self.author.trim().is_empty()
            && self.description.trim().is_empty()
            && self.engine.trim().is_empty()
            && self.fork.trim().is_empty()
            && self.deps.iter().all(|dep| dep.trim().is_empty())
            && self.preload.is_none()
    }
}

pub fn manifest_for_dll(dll: &Path) -> Option<(ModManifest, PathBuf)> {
    let dir = dll.parent()?;
    let stem = dll.file_stem()?.to_string_lossy().to_string();

    let by_stem = dir.join(format!("{stem}{MANIFEST_SUFFIX}"));
    if let Some(manifest) = read_manifest(&by_stem) {
        return Some((manifest, by_stem));
    }

    let folder = dir.join(MANIFEST_FILE);
    if let Some(manifest) = read_manifest(&folder) {
        let main = manifest.main.trim().to_string();
        if !main.is_empty() {
            if main.eq_ignore_ascii_case(&dll.file_name()?.to_string_lossy()) {
                return Some((manifest, folder));
            }
            return None;
        }
        let only_dll = dll_files(dir);
        if only_dll.len() == 1 && only_dll[0] == dll {
            return Some((manifest, folder));
        }
    }

    None
}

fn read_manifest(path: &Path) -> Option<ModManifest> {
    let raw = fs::read_to_string(path).ok()?;
    ModManifest::parse(&raw)
}

fn dll_files(dir: &Path) -> Vec<PathBuf> {
    let mut result = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .map(|ext| ext.eq_ignore_ascii_case("dll"))
                    .unwrap_or(false)
            {
                result.push(path);
            }
        }
    }
    result.sort();
    result
}

pub fn zip_manifest(zip_path: &Path) -> Option<ModManifest> {
    let file = fs::File::open(zip_path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;
    let mut entry = archive.by_name(MANIFEST_FILE).ok()?;
    let mut raw = String::new();
    entry.read_to_string(&mut raw).ok()?;
    ModManifest::parse(&raw)
}

/// Констрейнт движка вида `">=250.0, <260"` или `"=245.4.2"`. Пустой — любая версия.
/// Неизвестная версия сервера (пустая) не отбраковывает мод.
pub fn engine_ok(constraint: &str, engine_version: &str) -> bool {
    let constraint = constraint.trim();
    if constraint.is_empty() || engine_version.trim().is_empty() {
        return true;
    }
    constraint
        .split([',', ';'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .all(|part| part_ok(part, engine_version))
}

/// Список допустимых форков через запятую/точку с запятой/пробел. Пустой — любой форк.
pub fn fork_ok(constraint: &str, fork_id: &str) -> bool {
    let constraint = constraint.trim();
    let fork_id = fork_id.trim();
    if constraint.is_empty() || fork_id.is_empty() {
        return true;
    }
    constraint
        .split([',', ';', ' '])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .any(|part| part.eq_ignore_ascii_case(fork_id))
}

fn part_ok(part: &str, version: &str) -> bool {
    let (operator, target) = operator_and_version(part);
    let Some(target) = parse_version(target) else {
        return true;
    };
    let Some(actual) = parse_version(version) else {
        return true;
    };
    match operator {
        b'=' => compare(&actual, &target) == std::cmp::Ordering::Equal,
        b'<' => compare(&actual, &target) == std::cmp::Ordering::Less,
        b'>' => compare(&actual, &target) == std::cmp::Ordering::Greater,
        b'l' => compare(&actual, &target) != std::cmp::Ordering::Greater,
        b'g' => compare(&actual, &target) != std::cmp::Ordering::Less,
        _ => true,
    }
}

fn operator_and_version(part: &str) -> (u8, &str) {
    if let Some(rest) = part.strip_prefix("<=") {
        return (b'l', rest);
    }
    if let Some(rest) = part.strip_prefix(">=") {
        return (b'g', rest);
    }
    if let Some(rest) = part.strip_prefix('<') {
        return (b'<', rest);
    }
    if let Some(rest) = part.strip_prefix('>') {
        return (b'>', rest);
    }
    if let Some(rest) = part.strip_prefix('=') {
        return (b'=', rest);
    }
    (b'g', part)
}

fn parse_version(raw: &str) -> Option<Vec<u64>> {
    let mut parts = Vec::new();
    for token in raw.split(['.', '-', '+', ' ', '~']) {
        let digits: String = token.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            continue;
        }
        parts.push(digits.parse::<u64>().ok()?);
    }
    if parts.is_empty() {
        return None;
    }
    Some(parts)
}

fn compare(left: &[u64], right: &[u64]) -> std::cmp::Ordering {
    let width = left.len().max(right.len());
    for index in 0..width {
        let a = left.get(index).copied().unwrap_or(0);
        let b = right.get(index).copied().unwrap_or(0);
        match a.cmp(&b) {
            std::cmp::Ordering::Equal => continue,
            other => return other,
        }
    }
    std::cmp::Ordering::Equal
}

/// Нормализованное имя зависимости: без пути и расширения.
pub fn dep_key(dep: &str) -> String {
    let name = Path::new(dep.trim())
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| dep.trim().to_string());
    let lowered = name.to_ascii_lowercase();
    lowered.strip_suffix(".dll").unwrap_or(&lowered).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, raw: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, raw).unwrap();
        path
    }

    #[test]
    fn manifest_by_stem_wins() {
        let dir = tempfile();
        let dll = write(&dir, "MyMod.dll", "dll");
        write(&dir, "MyMod.illusio.json", r#"{"name":"By Stem"}"#);
        write(
            &dir,
            "illusio.json",
            r#"{"name":"Folder","main":"MyMod.dll"}"#,
        );
        let (manifest, path) = manifest_for_dll(&dll).unwrap();
        assert_eq!(manifest.name, "By Stem");
        assert!(path.ends_with("MyMod.illusio.json"));
    }

    #[test]
    fn manifest_folder_main_matches() {
        let dir = tempfile();
        let dll = write(&dir, "Mod.dll", "dll");
        let dep = write(&dir, "Dep.dll", "dll");
        write(
            &dir,
            "illusio.json",
            r#"{"name":"Folder Mod","main":"Mod.dll","dependencies":["Dep.dll"]}"#,
        );
        let (manifest, _) = manifest_for_dll(&dll).unwrap();
        assert_eq!(manifest.name, "Folder Mod");
        assert_eq!(manifest.deps, vec!["Dep.dll"]);
        assert!(manifest_for_dll(&dep).is_none());
    }

    #[test]
    fn manifest_folder_single_dll() {
        let dir = tempfile();
        let dll = write(&dir, "Solo.dll", "dll");
        write(&dir, "illusio.json", r#"{"author":"nick"}"#);
        let (manifest, _) = manifest_for_dll(&dll).unwrap();
        assert_eq!(manifest.author, "nick");
    }

    #[test]
    fn manifest_folder_ambiguous_dll_ignored() {
        let dir = tempfile();
        let dll = write(&dir, "First.dll", "dll");
        write(&dir, "Second.dll", "dll");
        write(&dir, "illusio.json", r#"{"author":"nick"}"#);
        assert!(manifest_for_dll(&dll).is_none());
    }

    #[test]
    fn manifest_broken_json_is_none() {
        let dir = tempfile();
        let dll = write(&dir, "Bad.dll", "dll");
        write(&dir, "Bad.illusio.json", "not json at all");
        assert!(manifest_for_dll(&dll).is_none());
    }

    #[test]
    fn zip_manifest_read() {
        let dir = tempfile();
        let zip_path = dir.join("overlay.zip");
        let file = fs::File::create(&zip_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        writer
            .start_file(
                MANIFEST_FILE,
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated),
            )
            .unwrap();
        std::io::Write::write_all(
            &mut writer,
            br#"{"name":"Overlay","version":"2.0","author":"me"}"#,
        )
        .unwrap();
        writer.finish().unwrap();
        let manifest = zip_manifest(&zip_path).unwrap();
        assert_eq!(manifest.name, "Overlay");
        assert_eq!(manifest.version, "2.0");
        assert_eq!(manifest.author, "me");
    }

    #[test]
    fn engine_constraints() {
        assert!(engine_ok("", "1.0"));
        assert!(engine_ok(">=250", "250.4.2"));
        assert!(engine_ok(">=250.4, <251", "250.4.2"));
        assert!(!engine_ok(">=251", "250.4.2"));
        assert!(!engine_ok("=245", "250.4.2"));
        assert!(engine_ok("=245.4.2", "245.4.2"));
        assert!(engine_ok(">=250", ""));
        assert!(engine_ok(">=rc", "250"));
        assert!(engine_ok("garbage", "250.4.2"));
    }

    #[test]
    fn fork_constraints() {
        assert!(fork_ok("", "wizards-den"));
        assert!(fork_ok("wizards-den", "Wizards-Den"));
        assert!(fork_ok("wizards-den, furkeep", "furkeep"));
        assert!(fork_ok("wizards-den furkeep", "furkeep"));
        assert!(!fork_ok("wizards-den", "furkeep"));
        assert!(fork_ok("wizards-den", ""));
    }

    #[test]
    fn version_compare_padding() {
        assert_eq!(parse_version("250.4"), Some(vec![250, 4]));
        assert_eq!(parse_version("1.2.3-rc1"), Some(vec![1, 2, 3]));
        assert!(engine_ok(">1.2.3, <1.3", "1.2.9.7"));
        assert!(!engine_ok(">1.2.3", "1.2.3"));
    }

    #[test]
    fn dep_keys_normalized() {
        assert_eq!(dep_key("/mods/Other.dll"), "other");
        assert_eq!(dep_key(" third-mod "), "third-mod");
        assert_eq!(dep_key("Pack.dll"), "pack");
    }

    fn tempfile() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "illusio-manifest-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }
}
