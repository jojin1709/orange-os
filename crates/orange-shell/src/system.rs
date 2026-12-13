use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct FileEntryInfo {
    pub name: String,
    pub is_dir: bool,
    pub size_label: String,
    pub full_path: String,
}

#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    pub os_name: String,
    pub arch: String,
    pub hostname: String,
    pub cpu_cores: usize,
    pub memory_summary: String,
    pub backend_label: String,
}

pub fn user_home_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(p) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(p);
        }
    }
    if let Some(p) = std::env::var_os("HOME") {
        return PathBuf::from(p);
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn orangeos_data_dir() -> PathBuf {
    let base = {
        #[cfg(windows)]
        {
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(user_home_dir)
        }
        #[cfg(not(windows))]
        {
            std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| user_home_dir().join(".local").join("share"))
        }
    };
    base.join("orangeos")
}

pub fn read_system_snapshot() -> SystemSnapshot {
    let os_name = format!("{} ({})", std::env::consts::OS, std::env::consts::FAMILY);
    let arch = std::env::consts::ARCH.to_string();
    let hostname = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .or_else(|_| fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()))
        .unwrap_or_else(|_| "orangeos-node".to_string());
    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let memory_summary = read_memory_summary();
    let backend_label = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        "Wayland (WSLg)".to_string()
    } else if std::env::var_os("SLINT_BACKEND").is_some() {
        std::env::var("SLINT_BACKEND").unwrap_or_else(|_| "LinuxKMS".to_string())
    } else {
        #[cfg(windows)]
        {
            "Windows Native (Slint)".to_string()
        }
        #[cfg(not(windows))]
        {
            "Linux DRM/KMS".to_string()
        }
    };

    SystemSnapshot {
        os_name,
        arch,
        hostname,
        cpu_cores,
        memory_summary,
        backend_label,
    }
}

fn read_memory_summary() -> String {
    #[cfg(target_os = "linux")]
    {
        if let Ok(meminfo) = fs::read_to_string("/proc/meminfo") {
            let mut total_kb = 0u64;
            let mut avail_kb = 0u64;
            for line in meminfo.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    total_kb = rest
                        .split_whitespace()
                        .next()
                        .and_then(|v| v.parse::<u64>().ok())
                        .unwrap_or(0);
                } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                    avail_kb = rest
                        .split_whitespace()
                        .next()
                        .and_then(|v| v.parse::<u64>().ok())
                        .unwrap_or(0);
                }
            }
            if total_kb > 0 {
                let used_mb = total_kb.saturating_sub(avail_kb) / 1024;
                let total_mb = total_kb / 1024;
                return format!("{used_mb} MB / {total_mb} MB");
            }
        }
    }
    "Host-managed (see Task Manager)".to_string()
}

pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn list_directory(dir: &Path) -> Result<Vec<FileEntryInfo>, String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("Cannot read {}: {e}", dir.display()))?;
    let mut dirs = Vec::new();
    let mut files = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let meta = entry.metadata();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size_label = if is_dir {
            "Folder".to_string()
        } else {
            meta.as_ref()
                .map(|m| format_size(m.len()))
                .unwrap_or_else(|_| "—".to_string())
        };
        let info = FileEntryInfo {
            name,
            is_dir,
            size_label,
            full_path: path.to_string_lossy().to_string(),
        };
        if is_dir {
            dirs.push(info);
        } else {
            files.push(info);
        }
    }

    dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    dirs.extend(files);
    Ok(dirs)
}

pub fn run_terminal_command(cwd: &mut PathBuf, input: &str) -> (String, bool) {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return (String::new(), false);
    }
    if trimmed == "clear" || trimmed == "cls" {
        return (String::new(), true);
    }
    if let Some(target) = trimmed.strip_prefix("cd ").map(str::trim) {
        let next = if target == "~" {
            user_home_dir()
        } else if Path::new(target).is_absolute() {
            PathBuf::from(target)
        } else {
            cwd.join(target)
        };
        if next.is_dir() {
            if let Ok(canon) = fs::canonicalize(&next) {
                *cwd = canon;
            } else {
                *cwd = next;
            }
            return (format!("cwd -> {}", cwd.display()), false);
        }
        return (format!("cd: directory not found: {}", next.display()), false);
    }

    let output = {
        #[cfg(windows)]
        {
            Command::new("cmd").args(["/C", trimmed]).current_dir(&*cwd).output()
        }
        #[cfg(not(windows))]
        {
            Command::new("sh").args(["-c", trimmed]).current_dir(&*cwd).output()
        }
    };

    match output {
        Ok(out) => {
            let mut text = String::from_utf8_lossy(&out.stdout).to_string();
            let err = String::from_utf8_lossy(&out.stderr);
            if !err.is_empty() {
                if !text.is_empty() && !text.ends_with('\n') {
                    text.push('\n');
                }
                text.push_str(&err);
            }
            if text.trim().is_empty() {
                text = format!("[exited with {}]", out.status);
            }
            (text.trim_end().to_string(), false)
        }
        Err(e) => (format!("Failed to execute '{trimmed}': {e}"), false),
    }
}

pub fn load_notes(data_dir: &Path) -> Vec<String> {
    let path = data_dir.join("notes.txt");
    if let Ok(raw) = fs::read_to_string(&path) {
        let loaded: Vec<String> = raw
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(ToString::to_string)
            .collect();
        if !loaded.is_empty() {
            return loaded;
        }
    }
    vec![
        "OrangeOS 1.0 native Slint workspace initialized".to_string(),
        "Install .opa bundles via Orange Store or wso install".to_string(),
        "Press Esc anytime to return to the Desktop Launcher".to_string(),
    ]
}

pub fn save_notes(data_dir: &Path, notes: &[String]) {
    let _ = fs::create_dir_all(data_dir);
    let path = data_dir.join("notes.txt");
    let _ = fs::write(path, notes.join("\n"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_persist_and_reload() {
        let tmp = std::env::temp_dir().join("orangeos_notes_test");
        let _ = fs::remove_dir_all(&tmp);
        let sample = vec!["First note".to_string(), "Second note".to_string()];
        save_notes(&tmp, &sample);
        let reloaded = load_notes(&tmp);
        assert_eq!(reloaded, sample);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn list_directory_reads_workspace() {
        let entries = list_directory(Path::new(".")).expect("list current dir");
        assert!(!entries.is_empty());
    }
}
