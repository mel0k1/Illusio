//! Локальные серверы: запуск `Content.Server` из лаунчера для разработки,
//! как `LocalServerHost` у WizardLauncher. Сборки лежат в `<config>/local-servers/<id>/`:
//! либо плоская папка с `Content.Server(.exe)`, либо минирепозиторий с `bin/Content.Server`.
//! Запущенный процесс — ребёнок лаунчера с журналом `<root>/<id>.server.log`;
//! при выходе лаунчера сервер остаётся работать (осознанный выбор для разработки).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const EXE_CANDIDATES: [&str; 4] = [
    "Content.Server.exe",
    "Content.Server",
    "bin/Content.Server.exe",
    "bin/Content.Server",
];

#[derive(Debug, Clone, Serialize)]
pub struct LocalBuild {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exe: Option<String>,
    pub ready: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct StartSpec {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub root: String,
    #[serde(default)]
    pub args: Vec<String>,
}

pub fn servers_root(explicit: &str) -> PathBuf {
    let trimmed = explicit.trim();
    if !trimmed.is_empty() {
        return PathBuf::from(trimmed);
    }
    crate::config::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("local-servers")
}

fn resolve_exe(dir: &Path) -> Option<PathBuf> {
    for candidate in EXE_CANDIDATES {
        let path = dir.join(candidate);
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

pub fn list_builds(root: &Path) -> Vec<LocalBuild> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };
    let mut builds: Vec<LocalBuild> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_dir())
        .map(|entry| {
            let id = entry.file_name().to_string_lossy().to_string();
            match resolve_exe(&entry.path()) {
                Some(exe) => LocalBuild {
                    id,
                    exe: Some(exe.display().to_string()),
                    ready: true,
                    hint: None,
                },
                None => LocalBuild {
                    id,
                    exe: None,
                    ready: false,
                    hint: Some("внутри нет Content.Server".into()),
                },
            }
        })
        .collect();
    builds.sort_by(|left, right| left.id.cmp(&right.id));
    builds
}

static RUNNING: Mutex<Option<Child>> = Mutex::new(None);
static RUNNING_META: Mutex<Option<(String, u32)>> = Mutex::new(None);

fn open_log(root: &Path, id: &str) -> Option<fs::File> {
    let path = root.join(format!("{id}.server.log"));
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .ok()
}

pub fn start(spec: &StartSpec) -> Result<(u32, String, i64), String> {
    let id = spec.id.trim().to_string();
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err("некорректный идентификатор сборки".into());
    }
    let root = servers_root(&spec.root);
    let dir = root.join(&id);
    let exe =
        resolve_exe(&dir).ok_or_else(|| format!("в {id} нет Content.Server — сборка не готова"))?;

    let mut guard = RUNNING.lock().map_err(|error| error.to_string())?;
    if let Some(child) = guard.as_mut() {
        if child.try_wait().ok().flatten().is_none() {
            return Err("локальный сервер уже запущен — сначала остановите его".into());
        }
    }

    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs() as i64)
        .unwrap_or(0);
    let log = open_log(&root, &id);
    let mut command = Command::new(&exe);
    command
        .current_dir(&dir)
        .args(&spec.args)
        .stdin(Stdio::null());
    match log {
        Some(file) => {
            command.stdout(Stdio::from(file));
            command.stderr(Stdio::null());
        }
        None => {
            command.stdout(Stdio::null());
            command.stderr(Stdio::null());
        }
    }
    let child = command
        .spawn()
        .map_err(|error| format!("не удалось запустить {id}: {error}"))?;
    let pid = child.id();
    let log_path = root.join(format!("{id}.server.log"));
    *guard = Some(child);
    if let Ok(mut meta) = RUNNING_META.lock() {
        *meta = Some((id, pid));
    }
    Ok((pid, log_path.display().to_string(), started))
}

pub fn stop() -> Result<bool, String> {
    let mut guard = RUNNING.lock().map_err(|error| error.to_string())?;
    if let Some(child) = guard.as_mut() {
        if child.try_wait().ok().flatten().is_none() {
            let _ = child.kill();
            let _ = child.wait();
            if let Ok(mut meta) = RUNNING_META.lock() {
                *meta = None;
            }
            return Ok(true);
        }
    }
    if let Ok(mut meta) = RUNNING_META.lock() {
        *meta = None;
    }
    Ok(false)
}

pub fn status() -> (bool, Option<(String, u32)>) {
    let mut guard = match RUNNING.lock() {
        Ok(guard) => guard,
        Err(_) => return (false, None),
    };
    if let Some(child) = guard.as_mut() {
        match child.try_wait() {
            Ok(None) => return (true, RUNNING_META.lock().ok().and_then(|meta| meta.clone())),
            Ok(Some(_)) | Err(_) => {
                *guard = None;
                if let Ok(mut meta) = RUNNING_META.lock() {
                    *meta = None;
                }
            }
        }
    }
    (false, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path, body: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, body).unwrap();
    }

    #[test]
    fn lists_flat_and_bin_layouts() {
        let root = std::env::temp_dir().join(format!(
            "illusio-localsrv-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|value| value.subsec_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&root);
        touch(&root.join("vanilla/Content.Server.exe"), "exe");
        touch(&root.join("repo/bin/Content.Server"), "exe");
        touch(&root.join("empty/readme.txt"), "x");
        fs::write(root.join("notes.txt"), "not a dir").unwrap();

        let builds = list_builds(&root);
        let ids: Vec<&str> = builds.iter().map(|build| build.id.as_str()).collect();
        assert_eq!(ids, ["empty", "repo", "vanilla"]);
        assert!(!builds[0].ready);
        assert_eq!(builds[0].hint.as_deref(), Some("внутри нет Content.Server"));
        assert!(builds[1].ready);
        assert!(builds[1]
            .exe
            .as_deref()
            .unwrap()
            .ends_with("bin/Content.Server"));
        assert!(builds[2].ready);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_bad_ids() {
        let error = start(&StartSpec {
            id: "../escape".into(),
            ..StartSpec::default()
        });
        assert!(error.is_err());
        let error = start(&StartSpec {
            id: "".into(),
            ..StartSpec::default()
        });
        assert!(error.is_err());
        assert!(!status().0);
        assert!(stop().is_ok());
    }

    #[test]
    fn servers_root_prefers_explicit() {
        assert_eq!(servers_root("/tmp/custom"), PathBuf::from("/tmp/custom"));
        assert!(servers_root("").ends_with("local-servers"));
    }
}
