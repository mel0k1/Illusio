use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::manifest;

#[derive(Debug, Clone, Default, Serialize)]
pub struct ModEntry {
    pub file_name: String,
    pub path: String,
    pub size: u64,
    pub kind: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub game: bool,
    pub legacy: bool,
    pub preload: bool,
    pub mod_id: String,
    pub author: String,
    pub engine: String,
    pub fork: String,
    pub deps: Vec<String>,
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct DllMeta {
    #[serde(default, rename = "file")]
    pub file_name: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub game: bool,
    #[serde(default)]
    pub legacy: bool,
    #[serde(default)]
    pub preload: bool,
    #[serde(default, rename = "id")]
    pub mod_id: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub engine: String,
    #[serde(default)]
    pub fork: String,
    #[serde(default, rename = "dependencies")]
    pub deps: Vec<String>,
    #[serde(default)]
    pub manifest: bool,
}

pub fn ensure_dir(path: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(path).map_err(|error| format!("не удалось создать каталог: {error}"))?;
    Ok(path.to_path_buf())
}

fn is_http_url(target: &str) -> bool {
    let trimmed = target.trim();
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return false;
    };
    if rest.is_empty() {
        return false;
    }
    scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
}

pub fn open_with_system(target: &str) -> Result<(), String> {
    if !is_http_url(target) {
        return Err("поддерживаются только ссылки http и https".into());
    }
    open_any(target)
}

pub fn open_path(path: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("путь не указан".into());
    }
    open_any(path)
}

fn open_any(target: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        shell_open(target)
    }
    #[cfg(target_os = "macos")]
    {
        spawn_open("open", target)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        spawn_open("xdg-open", target)
    }
}

#[cfg(not(target_os = "windows"))]
fn spawn_open(program: &str, target: &str) -> Result<(), String> {
    Command::new(program)
        .arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("не удалось открыть: {error}"))
}

#[cfg(target_os = "windows")]
fn shell_open(target: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    const SW_SHOWNORMAL: i32 = 1;
    let operation: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = target.encode_utf16().chain([0]).collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize > 32 {
        Ok(())
    } else {
        Err(format!(
            "не удалось открыть: ShellExecuteW вернул {:?}",
            result
        ))
    }
}

pub fn scan_mods(dir: &Path, metadata: &[DllMeta]) -> Result<Vec<ModEntry>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut mods = Vec::new();
    let entries =
        fs::read_dir(dir).map_err(|error| format!("не удалось прочитать каталог: {error}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();
        let lowered = name.to_ascii_lowercase();
        let kind = if lowered.ends_with(".zip") {
            "zip"
        } else if lowered.ends_with(".dll") {
            "dll"
        } else {
            continue;
        };
        let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
        let meta = metadata
            .iter()
            .find(|meta| meta.file_name.eq_ignore_ascii_case(&name));
        let mut entry = ModEntry {
            file_name: name,
            path: path.display().to_string(),
            size,
            kind: kind.to_string(),
            name: meta
                .map(|meta| meta.name.clone())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_default(),
            description: meta
                .map(|meta| meta.description.clone())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_default(),
            version: meta
                .map(|meta| meta.version.clone())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_default(),
            game: meta.map(|meta| meta.game).unwrap_or(false),
            legacy: meta.map(|meta| meta.legacy).unwrap_or(false),
            preload: meta.map(|meta| meta.preload).unwrap_or(false),
            mod_id: meta
                .map(|meta| meta.mod_id.clone())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_default(),
            author: meta
                .map(|meta| meta.author.clone())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_default(),
            engine: meta
                .map(|meta| meta.engine.clone())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_default(),
            fork: meta
                .map(|meta| meta.fork.clone())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_default(),
            deps: meta
                .map(|meta| meta.deps.clone())
                .unwrap_or_default()
                .into_iter()
                .filter(|value| !value.trim().is_empty())
                .collect(),
            missing: Vec::new(),
        };
        if kind == "zip" {
            if let Some(manifest_meta) = manifest::zip_manifest(&path) {
                apply_manifest(&mut entry, &manifest_meta);
            }
        }
        mods.push(entry);
    }
    mods.sort_by(|left, right| left.file_name.cmp(&right.file_name));
    Ok(mods)
}

pub fn scan_compat(dir: &Path, metadata: &[DllMeta]) -> Result<Vec<ModEntry>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut mods = scan_mods(dir, metadata)?;
    let entries =
        fs::read_dir(dir).map_err(|error| format!("не удалось прочитать каталог: {error}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Ok(sub) = scan_mods(&path, metadata) {
                mods.extend(sub);
            }
        }
    }
    mods.sort_by(|left, right| left.file_name.cmp(&right.file_name));
    Ok(mods)
}

fn apply_manifest(entry: &mut ModEntry, value: &manifest::ModManifest) {
    let override_field = |field: &mut String, value: &str| {
        if !value.trim().is_empty() {
            *field = value.trim().to_string();
        }
    };
    override_field(&mut entry.name, &value.name);
    override_field(&mut entry.description, &value.description);
    override_field(&mut entry.version, &value.version);
    override_field(&mut entry.author, &value.author);
    override_field(&mut entry.mod_id, &value.id);
    override_field(&mut entry.engine, &value.engine);
    override_field(&mut entry.fork, &value.fork);
    if entry.deps.is_empty() && !value.deps.is_empty() {
        entry.deps = value
            .deps
            .iter()
            .filter(|dep| !dep.trim().is_empty())
            .map(|dep| dep.trim().to_string())
            .collect();
    }
    if let Some(preload) = value.preload() {
        entry.preload = preload;
    }
}

/// Заполняет `missing`: зависимости, которых нет среди других DLL-модов
/// и в самих каталогах (mods + compat, до двух уровней вложенности).
pub fn resolve_missing(mods: &mut [ModEntry], dirs: &[PathBuf]) {
    let known: Vec<String> = mods
        .iter()
        .filter(|entry| entry.kind == "dll")
        .flat_map(|entry| {
            let mut keys = vec![manifest::dep_key(&entry.file_name)];
            keys.push(entry.mod_id.trim().to_ascii_lowercase());
            keys
        })
        .filter(|key| !key.is_empty())
        .collect();
    for entry in mods.iter_mut() {
        if entry.kind != "dll" || entry.deps.is_empty() {
            continue;
        }
        let self_key = manifest::dep_key(&entry.file_name);
        entry.missing = entry
            .deps
            .iter()
            .filter(|dep| {
                let key = manifest::dep_key(dep);
                if key.is_empty() || key == self_key {
                    return false;
                }
                let among_mods = known.contains(&key);
                let on_disk = dirs.iter().any(|dir| dir_has_file(dir, &key, 2));
                !(among_mods || on_disk)
            })
            .cloned()
            .collect();
    }
}

fn dir_has_file(dir: &Path, key: &str, depth: u8) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            let name = path
                .file_name()
                .map(|value| value.to_string_lossy().to_string())
                .unwrap_or_default();
            if manifest::dep_key(&name) == key {
                return true;
            }
        } else if depth > 0 && path.is_dir() && dir_has_file(&path, key, depth - 1) {
            return true;
        }
    }
    false
}

pub fn read_dll_metadata(loader: &Path, dir: &Path) -> Vec<DllMeta> {
    if !loader.exists() {
        return Vec::new();
    }
    let output = match Command::new(loader).arg("scan-mods").arg(dir).output() {
        Ok(value) if value.status.success() => value,
        _ => return Vec::new(),
    };
    let raw = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str::<Vec<DllMeta>>(raw.trim()).unwrap_or_default()
}

pub fn clear_cache() -> Result<(), String> {
    let root = dirs::cache_dir()
        .map(|dir| dir.join("illusio"))
        .ok_or_else(|| "не удалось определить каталог кэша".to_string())?;
    if !root.exists() {
        return Ok(());
    }
    fs::remove_dir_all(&root).map_err(|error| format!("не удалось очистить кэш: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_zip_and_dll_files() {
        let dir = std::env::temp_dir().join(format!("illusio-mods-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::File::create(dir.join("pack_a.zip")).unwrap();
        fs::File::create(dir.join("notes.txt")).unwrap();
        fs::File::create(dir.join("PACK_B.ZIP")).unwrap();
        fs::File::create(dir.join("half.dll")).unwrap();
        let metadata = vec![DllMeta {
            file_name: "half.dll".into(),
            name: "Half Life".into(),
            description: "раз".into(),
            version: "1.0".into(),
            ..DllMeta::default()
        }];
        let mods = scan_mods(&dir, &metadata).unwrap();
        assert_eq!(mods.len(), 3);
        assert_eq!(mods[0].file_name, "PACK_B.ZIP");
        assert_eq!(mods[0].kind, "zip");
        let dll = mods
            .iter()
            .find(|mod_entry| mod_entry.kind == "dll")
            .unwrap();
        assert_eq!(dll.name, "Half Life");
        assert_eq!(dll.version, "1.0");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn missing_dir_is_empty() {
        let dir = std::env::temp_dir().join("illusio-no-such-mods-dir");
        assert!(scan_mods(&dir, &[]).unwrap().is_empty());
    }

    #[test]
    fn legacy_flag_passes_through_metadata() {
        let dir = std::env::temp_dir().join(format!("illusio-mods-legacy-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::File::create(dir.join("old.dll")).unwrap();
        let metadata = vec![DllMeta {
            file_name: "old.dll".into(),
            legacy: true,
            ..DllMeta::default()
        }];
        let mods = scan_mods(&dir, &metadata).unwrap();
        assert!(mods[0].legacy);
        assert!(!mods[0].game);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn compat_scan_includes_subdirectories() {
        let dir = std::env::temp_dir().join(format!("illusio-compat-scan-{}", std::process::id()));
        let sub = dir.join("marsey-pack");
        fs::create_dir_all(&sub).unwrap();
        fs::File::create(dir.join("root.dll")).unwrap();
        fs::File::create(sub.join("nested.dll")).unwrap();
        fs::File::create(sub.join("notes.txt")).unwrap();
        let mods = scan_compat(&dir, &[]).unwrap();
        assert_eq!(mods.len(), 2);
        assert_eq!(mods[0].file_name, "nested.dll");
        assert_eq!(mods[1].file_name, "root.dll");
        assert!(mods[0].path.contains("marsey-pack"));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn compat_scan_missing_dir_is_empty() {
        let dir = std::env::temp_dir().join("illusio-no-such-compat-dir");
        assert!(scan_compat(&dir, &[]).unwrap().is_empty());
    }

    #[test]
    fn validates_http_urls() {
        assert!(super::is_http_url("https://example.com"));
        assert!(super::is_http_url("HTTP://EXAMPLE.COM/path"));
        assert!(super::is_http_url("  https://example.com  "));
        assert!(!super::is_http_url("ftp://example.com"));
        assert!(!super::is_http_url("file:///etc/passwd"));
        assert!(!super::is_http_url("javascript:alert(1)"));
        assert!(!super::is_http_url("example.com"));
        assert!(!super::is_http_url("https://"));
        assert!(!super::is_http_url(""));
    }

    #[test]
    fn open_rejects_non_http_targets() {
        assert!(open_with_system("file:///etc/passwd").is_err());
        assert!(open_with_system("C:\\Windows\\System32").is_err());
        assert!(open_with_system("calc.exe").is_err());
        assert!(open_path("").is_err());
    }

    #[test]
    fn metadata_survives_bad_output() {
        let dir = std::env::temp_dir().join("illusio-no-loader-here");
        assert!(read_dll_metadata(&PathBuf::from("/nonexistent/loader"), &dir).is_empty());
    }

    #[test]
    fn manifest_fields_pass_through_metadata() {
        let dir =
            std::env::temp_dir().join(format!("illusio-mods-manifest-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::File::create(dir.join("full.dll")).unwrap();
        let metadata = vec![DllMeta {
            file_name: "full.dll".into(),
            name: "Full".into(),
            mod_id: "full-mod".into(),
            author: "nick".into(),
            engine: ">=250".into(),
            fork: "wizards-den".into(),
            deps: vec!["Dep.dll".into()],
            manifest: true,
            ..DllMeta::default()
        }];
        let mods = scan_mods(&dir, &metadata).unwrap();
        assert_eq!(mods[0].mod_id, "full-mod");
        assert_eq!(mods[0].author, "nick");
        assert_eq!(mods[0].engine, ">=250");
        assert_eq!(mods[0].fork, "wizards-den");
        assert_eq!(mods[0].deps, vec!["Dep.dll"]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn zip_manifest_fills_metadata() {
        let dir = std::env::temp_dir().join(format!("illusio-zip-manifest-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("styled.zip");
        let file = fs::File::create(&zip_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        writer
            .start_file(
                "illusio.json",
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated),
            )
            .unwrap();
        std::io::Write::write_all(
            &mut writer,
            br#"{"name":"Styled","version":"3.1","author":"me","dependencies":[]}"#,
        )
        .unwrap();
        writer.finish().unwrap();
        let mods = scan_mods(&dir, &[]).unwrap();
        assert_eq!(mods[0].name, "Styled");
        assert_eq!(mods[0].version, "3.1");
        assert_eq!(mods[0].author, "me");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn resolve_missing_reports_absent_deps() {
        let dir = std::env::temp_dir().join(format!("illusio-deps-miss-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::File::create(dir.join("present.dll")).unwrap();
        let mut mods = vec![
            ModEntry {
                kind: "dll".into(),
                file_name: "alpha.dll".into(),
                deps: vec!["present.dll".into(), "Ghost.dll".into()],
                ..ModEntry::default()
            },
            ModEntry {
                kind: "dll".into(),
                file_name: "present.dll".into(),
                ..ModEntry::default()
            },
        ];
        resolve_missing(&mut mods, std::slice::from_ref(&dir));
        assert!(mods[0].missing.iter().any(|dep| dep.contains("Ghost")));
        assert!(!mods[0].missing.iter().any(|dep| dep.contains("present")));
        assert!(mods[1].missing.is_empty());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn resolve_missing_accepts_dep_file_on_disk() {
        let dir = std::env::temp_dir().join(format!("illusio-deps-disk-{}", std::process::id()));
        let sub = dir.join("pack");
        fs::create_dir_all(&sub).unwrap();
        fs::File::create(sub.join("lib.dll")).unwrap();
        let mut mods = vec![ModEntry {
            kind: "dll".into(),
            file_name: "user.dll".into(),
            deps: vec!["lib".into()],
            ..ModEntry::default()
        }];
        resolve_missing(&mut mods, std::slice::from_ref(&dir));
        assert!(mods[0].missing.is_empty());
        fs::remove_dir_all(dir).ok();
    }
}
