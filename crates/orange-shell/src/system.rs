use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct FileEntryInfo {
    pub name: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub size_label: String,
    pub full_path: String,
}

#[derive(Debug, Clone)]
pub struct FolderBookmark {
    pub label: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteRecord {
    pub category: String,
    pub pinned: bool,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShellSettings {
    pub user_name: String,
    pub wallpaper_id: i32,
    pub accent_id: i32,
    pub slate_theme: bool,
    pub text_scale: f32,
    pub reduced_motion: bool,
    pub wifi_enabled: bool,
    pub bluetooth_enabled: bool,
    pub brightness: f32,
    pub volume: f32,
    pub timezone: String,
}

impl Default for ShellSettings {
    fn default() -> Self {
        Self {
            user_name: "Jojin".to_string(),
            wallpaper_id: 0,
            accent_id: 0,
            slate_theme: false,
            text_scale: 1.0,
            reduced_motion: false,
            wifi_enabled: true,
            bluetooth_enabled: true,
            brightness: 1.0,
            volume: 0.75,
            timezone: detect_current_timezone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    pub os_name: String,
    pub arch: String,
    pub hostname: String,
    pub cpu_cores: usize,
    pub memory_summary: String,
    pub storage_summary: String,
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

pub fn known_folders() -> Vec<FolderBookmark> {
    let home = user_home_dir();
    let mut folders = vec![FolderBookmark {
        label: "Home".to_string(),
        path: home.to_string_lossy().to_string(),
    }];
    for sub in ["Desktop", "Documents", "Downloads", "Pictures"] {
        let p = home.join(sub);
        if p.is_dir() {
            folders.push(FolderBookmark {
                label: sub.to_string(),
                path: p.to_string_lossy().to_string(),
            });
        }
    }
    folders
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

pub fn format_platform_name(os: &str, family: &str) -> String {
    let cap = match os {
        "windows" => "Windows".to_string(),
        "linux" => "Linux".to_string(),
        "macos" => "macOS".to_string(),
        other => other.to_string(),
    };
    if os.eq_ignore_ascii_case(family) || family.is_empty() {
        cap
    } else {
        format!("{cap} ({family})")
    }
}

pub fn read_local_clock_and_date() -> (String, String) {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct SystemTime {
            w_year: u16,
            w_month: u16,
            w_day_of_week: u16,
            w_day: u16,
            w_hour: u16,
            w_minute: u16,
            w_second: u16,
            w_milliseconds: u16,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(lp_system_time: *mut SystemTime);
            fn GetTimeFormatEx(
                lp_locale_name: *const u16,
                dw_flags: u32,
                lp_time: *const SystemTime,
                lp_format: *const u16,
                lp_time_str: *mut u16,
                cch_time: i32,
            ) -> i32;
            fn GetDateFormatEx(
                lp_locale_name: *const u16,
                dw_flags: u32,
                lp_date: *const SystemTime,
                lp_format: *const u16,
                lp_date_str: *mut u16,
                cch_date: i32,
                lp_calendar: *const u16,
            ) -> i32;
        }
        const TIME_NOSECONDS: u32 = 0x0000_0002;
        let mut st = SystemTime {
            w_year: 0,
            w_month: 0,
            w_day_of_week: 0,
            w_day: 0,
            w_hour: 0,
            w_minute: 0,
            w_second: 0,
            w_milliseconds: 0,
        };
        unsafe { GetLocalTime(&mut st) };

        let mut time_buf = [0u16; 64];
        let t_len = unsafe {
            GetTimeFormatEx(
                std::ptr::null(),
                TIME_NOSECONDS,
                &st,
                std::ptr::null(),
                time_buf.as_mut_ptr(),
                time_buf.len() as i32,
            )
        };
        let time_str = if t_len > 1 {
            String::from_utf16_lossy(&time_buf[..(t_len as usize - 1)])
        } else {
            format!("{:02}:{:02}", st.w_hour, st.w_minute)
        };

        let date_fmt: Vec<u16> = "ddd, MMM d\0".encode_utf16().collect();
        let mut date_buf = [0u16; 64];
        let d_len = unsafe {
            GetDateFormatEx(
                std::ptr::null(),
                0,
                &st,
                date_fmt.as_ptr(),
                date_buf.as_mut_ptr(),
                date_buf.len() as i32,
                std::ptr::null(),
            )
        };
        let date_str = if d_len > 1 {
            String::from_utf16_lossy(&date_buf[..(d_len as usize - 1)])
        } else {
            format!("{:04}-{:02}-{:02}", st.w_year, st.w_month, st.w_day)
        };
        return (time_str, date_str);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let t = Command::new("date")
            .arg("+%H:%M")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "00:00".to_string());
        let d = Command::new("date")
            .arg("+%a, %b %-d")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Today".to_string());
        (t, d)
    }
}

pub fn read_system_snapshot() -> SystemSnapshot {
    let os_name = format_platform_name(std::env::consts::OS, std::env::consts::FAMILY);
    let arch = std::env::consts::ARCH.to_string();
    let hostname = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .or_else(|_| fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()))
        .unwrap_or_else(|_| "orangeos-node".to_string());
    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let memory_summary = read_memory_summary();
    let storage_summary = read_storage_summary();
    let backend_label = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        "Wayland (WSLg)".to_string()
    } else if let Ok(b) = std::env::var("SLINT_BACKEND") {
        b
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
        storage_summary,
        backend_label,
    }
}

fn read_memory_summary() -> String {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct MemoryStatusEx {
            dw_length: u32,
            dw_memory_load: u32,
            ull_total_phys: u64,
            ull_avail_phys: u64,
            ull_total_page_file: u64,
            ull_avail_page_file: u64,
            ull_total_virtual: u64,
            ull_avail_virtual: u64,
            ull_avail_ext_virtual: u64,
        }
        extern "system" {
            fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
        }
        let mut mem = MemoryStatusEx {
            dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
            dw_memory_load: 0,
            ull_total_phys: 0,
            ull_avail_phys: 0,
            ull_total_page_file: 0,
            ull_avail_page_file: 0,
            ull_total_virtual: 0,
            ull_avail_virtual: 0,
            ull_avail_ext_virtual: 0,
        };
        let ok = unsafe { GlobalMemoryStatusEx(&mut mem) };
        if ok != 0 && mem.ull_total_phys > 0 {
            let used = mem.ull_total_phys.saturating_sub(mem.ull_avail_phys);
            return format!(
                "{} / {} ({}%)",
                format_size(used),
                format_size(mem.ull_total_phys),
                mem.dw_memory_load
            );
        }
    }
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
                let pct = ((total_kb.saturating_sub(avail_kb)) * 100) / total_kb;
                return format!("{used_mb} MB / {total_mb} MB ({pct}%)");
            }
        }
    }
    "Unavailable".to_string()
}

pub fn read_memory_ratio() -> f32 {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct MemoryStatusEx {
            dw_length: u32,
            dw_memory_load: u32,
            ull_total_phys: u64,
            ull_avail_phys: u64,
            ull_total_page_file: u64,
            ull_avail_page_file: u64,
            ull_total_virtual: u64,
            ull_avail_virtual: u64,
            ull_avail_ext_virtual: u64,
        }
        extern "system" {
            fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
        }
        let mut mem = MemoryStatusEx {
            dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
            dw_memory_load: 0,
            ull_total_phys: 0,
            ull_avail_phys: 0,
            ull_total_page_file: 0,
            ull_avail_page_file: 0,
            ull_total_virtual: 0,
            ull_avail_virtual: 0,
            ull_avail_ext_virtual: 0,
        };
        if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 && mem.ull_total_phys > 0 {
            return (mem.dw_memory_load as f32 / 100.0).clamp(0.0, 1.0);
        }
    }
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
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                    avail_kb = rest
                        .split_whitespace()
                        .next()
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                }
            }
            if total_kb > 0 {
                return ((total_kb.saturating_sub(avail_kb)) as f32 / total_kb as f32)
                    .clamp(0.0, 1.0);
            }
        }
    }
    0.0
}

const MAX_PREVIEW_BYTES: usize = 4096;

pub fn read_file_preview(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    let sym_meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) => return format!("Cannot inspect {name}: {e}"),
    };
    if sym_meta.file_type().is_symlink() {
        return format!("Symlink: {name}\nPreview skipped for symlink");
    }
    if sym_meta.is_dir() {
        return format!("Folder: {name}");
    }
    let size = format_size(sym_meta.len());
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let is_text = matches!(
        ext.as_str(),
        "txt"
            | "md"
            | "rs"
            | "slint"
            | "toml"
            | "json"
            | "yaml"
            | "yml"
            | "sh"
            | "ps1"
            | "log"
            | "conf"
            | "html"
            | "css"
            | "js"
    );
    if !is_text {
        return format!("File: {name}\nSize: {size}\nBinary / non-text preview");
    }
    let Ok(file) = File::open(path) else {
        return format!("File: {name}\nSize: {size}\nPermission denied or unreadable");
    };
    let mut buf = Vec::with_capacity(MAX_PREVIEW_BYTES + 1);
    if file
        .take((MAX_PREVIEW_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .is_err()
    {
        return format!("File: {name}\nSize: {size}\n(Error reading preview)");
    }
    let truncated = buf.len() > MAX_PREVIEW_BYTES;
    if truncated {
        buf.truncate(MAX_PREVIEW_BYTES);
    }
    if buf.contains(&0) {
        return format!("File: {name}\nSize: {size}\nBinary / non-text preview");
    }
    match String::from_utf8(buf) {
        Ok(content) => {
            let mut snippet: String = content.chars().take(1200).collect();
            if truncated || content.chars().count() > 1200 {
                snippet.push_str("\n...(truncated)");
            }
            format!("File: {name}\nSize: {size}\n---\n{snippet}")
        }
        Err(_) => format!("File: {name}\nSize: {size}\nBinary / non-text preview"),
    }
}

pub fn read_storage_summary() -> String {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetDiskFreeSpaceExW(
                lp_directory_name: *const u16,
                lp_free_bytes_available_to_caller: *mut u64,
                lp_total_number_of_bytes: *mut u64,
                lp_total_number_of_free_bytes: *mut u64,
            ) -> i32;
        }
        let drive: Vec<u16> = "C:\\\0".encode_utf16().collect();
        let mut free_avail = 0u64;
        let mut total_bytes = 0u64;
        let mut total_free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                drive.as_ptr(),
                &mut free_avail,
                &mut total_bytes,
                &mut total_free,
            )
        };
        if ok != 0 && total_bytes > 0 {
            return format!(
                "{} free of {}",
                format_size(free_avail),
                format_size(total_bytes)
            );
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(out) = Command::new("df").args(["-h", "/"]).output() {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(line) = text.lines().nth(1) {
                let cols: Vec<&str> = line.split_whitespace().collect();
                if cols.len() >= 4 {
                    return format!("{} free of {} ({})", cols[3], cols[1], cols[4]);
                }
            }
        }
    }
    "Unavailable".to_string()
}

pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn list_directory_filtered(
    dir: &Path,
    query: &str,
    sort_by_size: bool,
) -> Result<Vec<FileEntryInfo>, String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("Cannot read {}: {e}", dir.display()))?;
    let q = query.trim().to_lowercase();
    let mut dirs = Vec::new();
    let mut files = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if !q.is_empty() && !name.to_lowercase().contains(&q) {
            continue;
        }
        let meta = fs::symlink_metadata(&path);
        let is_symlink = meta
            .as_ref()
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false);
        let is_dir = !is_symlink && meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size_bytes = if is_dir || is_symlink {
            0
        } else {
            meta.as_ref().map(|m| m.len()).unwrap_or(0)
        };
        let size_label = if is_symlink {
            "Symlink".to_string()
        } else if is_dir {
            "Folder".to_string()
        } else if meta.is_err() {
            "Unreadable".to_string()
        } else {
            format_size(size_bytes)
        };
        let info = FileEntryInfo {
            name,
            is_dir,
            size_bytes,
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
    if sort_by_size {
        files.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    } else {
        files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    }
    dirs.extend(files);
    Ok(dirs)
}

pub fn run_terminal_command(cwd: &mut PathBuf, input: &str) -> (String, bool) {
    run_terminal_command_with_timeout(cwd, input, Duration::from_secs(10))
}

pub fn run_terminal_command_with_timeout(
    cwd: &mut PathBuf,
    input: &str,
    timeout: Duration,
) -> (String, bool) {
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
        return (
            format!("cd: directory not found: {}", next.display()),
            false,
        );
    }

    let child_res = {
        #[cfg(windows)]
        {
            Command::new("cmd")
                .args(["/C", trimmed])
                .current_dir(&*cwd)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::process::CommandExt;
            Command::new("sh")
                .args(["-c", trimmed])
                .current_dir(&*cwd)
                .process_group(0)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
        }
    };

    let mut child = match child_res {
        Ok(c) => c,
        Err(e) => return (format!("Failed to execute '{trimmed}': {e}"), false),
    };

    const MAX_TERMINAL_PIPE_BYTES: usize = 1024 * 1024;
    fn drain_pipe_capped(mut pipe: impl Read, limit: usize) -> Vec<u8> {
        let mut out = Vec::new();
        let mut chunk = [0u8; 8192];
        let mut truncated = false;
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if out.len() < limit {
                        let keep = (limit - out.len()).min(n);
                        out.extend_from_slice(&chunk[..keep]);
                        if keep < n {
                            truncated = true;
                        }
                    } else {
                        truncated = true;
                    }
                }
            }
        }
        if truncated {
            out.extend_from_slice(b"\n...[output truncated at 1 MiB]...");
        }
        out
    }

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let out_handle = std::thread::spawn(move || -> Vec<u8> {
        match stdout_pipe {
            Some(s) => drain_pipe_capped(s, MAX_TERMINAL_PIPE_BYTES),
            None => Vec::new(),
        }
    });
    let err_handle = std::thread::spawn(move || -> Vec<u8> {
        match stderr_pipe {
            Some(s) => drain_pipe_capped(s, MAX_TERMINAL_PIPE_BYTES),
            None => Vec::new(),
        }
    });

    let start = Instant::now();
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    timed_out = true;
                    #[cfg(windows)]
                    {
                        let pid_str = child.id().to_string();
                        let _ = Command::new("taskkill")
                            .args(["/PID", &pid_str, "/T", "/F"])
                            .output();
                    }
                    #[cfg(unix)]
                    {
                        let pgid = format!("-{}", child.id());
                        let _ = Command::new("kill").args(["-KILL", &pgid]).output();
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };

    let stdout_bytes = out_handle.join().unwrap_or_default();
    let stderr_bytes = err_handle.join().unwrap_or_default();

    if timed_out {
        return (
            format!(
                "Command timed out after {}ms and process tree was terminated.",
                timeout.as_millis()
            ),
            false,
        );
    }

    let mut text = String::from_utf8_lossy(&stdout_bytes).to_string();
    let err = String::from_utf8_lossy(&stderr_bytes);
    if !err.is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&err);
    }
    if text.trim().is_empty() {
        if let Some(st) = status {
            text = format!("[exited with {st}]");
        }
    }
    (text.trim_end().to_string(), false)
}

pub fn load_notes(data_dir: &Path) -> Vec<NoteRecord> {
    let path = data_dir.join("notes.txt");
    if let Ok(raw) = fs::read_to_string(&path) {
        let loaded: Vec<NoteRecord> = raw
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|line| {
                let parts: Vec<&str> = line.splitn(3, '|').collect();
                if parts.len() == 3 && (parts[1] == "0" || parts[1] == "1") {
                    NoteRecord {
                        category: parts[0].to_string(),
                        pinned: parts[1] == "1",
                        text: parts[2].to_string(),
                    }
                } else {
                    NoteRecord {
                        category: "General".to_string(),
                        pinned: false,
                        text: line.to_string(),
                    }
                }
            })
            .collect();
        if !loaded.is_empty() {
            return loaded;
        }
    }
    vec![
        NoteRecord {
            category: "System".to_string(),
            pinned: true,
            text: "OrangeOS 1.1 adaptive desktop & mobile shell ready".to_string(),
        },
        NoteRecord {
            category: "Work".to_string(),
            pinned: false,
            text: "Install .opa bundles via Orange Store or wso install".to_string(),
        },
        NoteRecord {
            category: "Ideas".to_string(),
            pinned: false,
            text: "Resize the window to switch between Mobile, Tablet, and Desktop modes"
                .to_string(),
        },
    ]
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "missing parent dir".to_string())?;
    fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    let mut f = File::create(&tmp).map_err(|e| format!("create temp {}: {e}", tmp.display()))?;
    if let Err(e) = f.write_all(data).and_then(|_| f.sync_all()) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("write temp {}: {e}", tmp.display()));
    }
    drop(f);
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "rename {} -> {}: {e}",
            tmp.display(),
            path.display()
        ));
    }
    Ok(())
}

fn is_corrupt_settings_text(raw: &str) -> bool {
    for line in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let Some((k, v)) = line.split_once('=') else {
            return true;
        };
        let v = v.trim();
        let valid = match k.trim() {
            "user_name" => !v.is_empty(),
            "wallpaper_id" | "accent_id" => v.parse::<i32>().is_ok(),
            "slate_theme" | "reduced_motion" | "wifi_enabled" | "bluetooth_enabled" => {
                v == "true" || v == "false"
            }
            "text_scale" | "brightness" | "volume" => v.parse::<f32>().is_ok(),
            "timezone" => !v.is_empty(),
            _ => false,
        };
        if !valid {
            return true;
        }
    }
    false
}

fn is_corrupt_notes_text(raw: &str) -> bool {
    for line in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let parts: Vec<&str> = line.splitn(3, '|').collect();
        if parts.len() != 3 || (parts[1] != "0" && parts[1] != "1") {
            return true;
        }
    }
    false
}

fn backup_if_corrupt(path: &Path, check_settings: bool) {
    if let Ok(bytes) = fs::read(path) {
        let corrupt = match std::str::from_utf8(&bytes) {
            Err(_) => true,
            Ok(raw) => {
                bytes.contains(&0)
                    || if check_settings {
                        is_corrupt_settings_text(raw)
                    } else {
                        is_corrupt_notes_text(raw)
                    }
            }
        };
        if corrupt {
            let bak = PathBuf::from(format!("{}.corrupt.bak", path.display()));
            let _ = fs::copy(path, bak);
        }
    }
}

pub fn save_notes(data_dir: &Path, notes: &[NoteRecord]) {
    let path = data_dir.join("notes.txt");
    backup_if_corrupt(&path, false);
    let lines: Vec<String> = notes
        .iter()
        .map(|n| {
            let cat = n.category.replace('|', "/");
            let txt = n.text.replace(['\r', '\n'], " ");
            let pin = if n.pinned { "1" } else { "0" };
            format!("{cat}|{pin}|{txt}")
        })
        .collect();
    let _ = atomic_write(&path, lines.join("\n").as_bytes());
}

pub fn load_settings(data_dir: &Path) -> ShellSettings {
    let mut s = ShellSettings::default();
    let path = data_dir.join("settings.conf");
    if let Ok(raw) = fs::read_to_string(path) {
        for line in raw.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "user_name" if !v.trim().is_empty() => s.user_name = v.trim().to_string(),
                    "wallpaper_id" => s.wallpaper_id = v.trim().parse().unwrap_or(0),
                    "accent_id" => s.accent_id = v.trim().parse().unwrap_or(0),
                    "slate_theme" => s.slate_theme = v.trim() == "true",
                    "text_scale" => s.text_scale = v.trim().parse().unwrap_or(1.0),
                    "reduced_motion" => s.reduced_motion = v.trim() == "true",
                    "wifi_enabled" => s.wifi_enabled = v.trim() != "false",
                    "bluetooth_enabled" => s.bluetooth_enabled = v.trim() != "false",
                    "brightness" => s.brightness = v.trim().parse().unwrap_or(1.0),
                    "volume" => s.volume = v.trim().parse().unwrap_or(0.75),
                    "timezone" if !v.trim().is_empty() => s.timezone = v.trim().to_string(),
                    _ => {}
                }
            }
        }
    }
    s
}

pub fn save_settings(data_dir: &Path, s: &ShellSettings) {
    let path = data_dir.join("settings.conf");
    backup_if_corrupt(&path, true);
    let content = format!(
        "user_name={}\nwallpaper_id={}\naccent_id={}\nslate_theme={}\ntext_scale={:.2}\nreduced_motion={}\nwifi_enabled={}\nbluetooth_enabled={}\nbrightness={:.2}\nvolume={:.2}\ntimezone={}\n",
        s.user_name.replace(['\r', '\n'], ""),
        s.wallpaper_id,
        s.accent_id,
        s.slate_theme,
        s.text_scale,
        s.reduced_motion,
        s.wifi_enabled,
        s.bluetooth_enabled,
        s.brightness,
        s.volume,
        s.timezone.replace(['\r', '\n'], "")
    );
    let _ = atomic_write(&path, content.as_bytes());
}

pub fn is_preview_acknowledged(data_dir: &Path) -> bool {
    data_dir.join("preview_acknowledged.flag").exists()
}

pub fn mark_preview_acknowledged(data_dir: &Path) {
    let path = data_dir.join("preview_acknowledged.flag");
    let _ = atomic_write(&path, b"acknowledged\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_persist_and_reload() {
        let tmp = std::env::temp_dir().join("orangeos_notes_test_11");
        let _ = fs::remove_dir_all(&tmp);
        let sample = vec![
            NoteRecord {
                category: "Work".to_string(),
                pinned: true,
                text: "First note".to_string(),
            },
            NoteRecord {
                category: "General".to_string(),
                pinned: false,
                text: "Second note".to_string(),
            },
        ];
        save_notes(&tmp, &sample);
        let reloaded = load_notes(&tmp);
        assert_eq!(reloaded, sample);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn settings_persist_and_reload() {
        let tmp = std::env::temp_dir().join("orangeos_settings_test_11");
        let _ = fs::remove_dir_all(&tmp);
        let s = ShellSettings {
            user_name: "Alex".to_string(),
            wallpaper_id: 2,
            accent_id: 1,
            slate_theme: true,
            text_scale: 1.15,
            reduced_motion: true,
            wifi_enabled: false,
            bluetooth_enabled: true,
            brightness: 0.85,
            volume: 0.5,
            timezone: "UTC".to_string(),
        };
        save_settings(&tmp, &s);
        let reloaded = load_settings(&tmp);
        assert_eq!(reloaded.user_name, "Alex");
        assert_eq!(reloaded.wallpaper_id, 2);
        assert!(reloaded.reduced_motion);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn list_directory_reads_workspace() {
        let entries = list_directory_filtered(Path::new("."), "", false).expect("list current dir");
        assert!(!entries.is_empty());
    }

    #[test]
    fn platform_name_deduplicates_windows() {
        assert_eq!(format_platform_name("windows", "windows"), "Windows");
        assert_eq!(format_platform_name("linux", "unix"), "Linux (unix)");
    }

    #[test]
    fn storage_summary_reports_real_capacity() {
        let s = read_storage_summary();
        assert_ne!(s, "Unavailable");
        assert!(s.contains("free of"));
    }

    #[test]
    fn local_clock_and_date_non_empty() {
        let (time, date) = read_local_clock_and_date();
        assert!(!time.is_empty());
        assert!(!date.is_empty());
    }

    #[test]
    fn file_preview_shows_basename_only() {
        let p = read_file_preview(Path::new("Cargo.toml"));
        assert!(p.starts_with("File: Cargo.toml\n"));
    }

    #[test]
    fn terminal_timeout_kills_runaway_child_process() {
        let mut cwd = std::env::temp_dir();
        #[cfg(windows)]
        let cmd = "ping -n 10 127.0.0.1 >nul";
        #[cfg(not(windows))]
        let cmd = "sleep 10";
        let start = std::time::Instant::now();
        let (out, cleared) =
            run_terminal_command_with_timeout(&mut cwd, cmd, std::time::Duration::from_millis(250));
        assert!(!cleared);
        assert!(out.contains("timed out") || out.contains("terminated"));
        assert!(start.elapsed() < std::time::Duration::from_secs(3));
    }

    #[test]
    fn file_preview_caps_large_files_and_detects_binary_nul() {
        let tmp = std::env::temp_dir().join(format!("orangeos_preview_sec_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let large_log = tmp.join("huge.log");
        fs::write(&large_log, "A".repeat(32_768)).unwrap();
        let preview = read_file_preview(&large_log);
        assert!(preview.len() < 4096);
        assert!(preview.contains("truncated"));

        let bin_txt = tmp.join("fake.txt");
        fs::write(&bin_txt, b"hello\x00world\x00binary").unwrap();
        let bin_preview = read_file_preview(&bin_txt);
        assert!(bin_preview.contains("Binary"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn corrupt_settings_and_notes_are_backed_up_not_wiped() {
        let tmp = std::env::temp_dir().join(format!("orangeos_corrupt_sec_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        fs::write(
            tmp.join("settings.conf"),
            b"\xFF\xFE\x00corrupt_binary_settings",
        )
        .unwrap();
        let _s = load_settings(&tmp);
        save_settings(&tmp, &ShellSettings::default());
        assert!(tmp.join("settings.conf.corrupt.bak").exists());

        fs::write(tmp.join("notes.txt"), b"\xFF\xFE\x00corrupt_binary_notes").unwrap();
        let _n = load_notes(&tmp);
        save_notes(
            &tmp,
            &[NoteRecord {
                category: "General".into(),
                pinned: false,
                text: "New".into(),
            }],
        );
        assert!(tmp.join("notes.txt.corrupt.bak").exists());

        // Failed atomic_write to an invalid target must not destroy existing valid file
        let valid_file = tmp.join("valid.txt");
        fs::write(&valid_file, b"keep-me").unwrap();
        let bad_target = tmp.join("nonexistent_dir").join("file.txt");
        // Make nonexistent_dir a regular file so create_dir_all fails
        fs::write(tmp.join("nonexistent_dir"), b"blocker").unwrap();
        assert!(atomic_write(&bad_target, b"overwrite").is_err());
        assert_eq!(fs::read(&valid_file).unwrap(), b"keep-me");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn terminal_handles_over_1mb_output_without_deadlock() {
        let tmp = std::env::temp_dir().join(format!("orangeos_1mb_term_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let big_file = tmp.join("big.txt");
        fs::write(&big_file, "A".repeat(1_200_000)).unwrap();

        let mut cwd = tmp.clone();
        #[cfg(windows)]
        let cmd = "type big.txt";
        #[cfg(not(windows))]
        let cmd = "cat big.txt";
        let (out, cleared) =
            run_terminal_command_with_timeout(&mut cwd, cmd, Duration::from_secs(8));
        assert!(!cleared);
        assert!(
            out.len() > 1_000_000,
            "expected > 1MB output, got {} bytes",
            out.len()
        );
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn truncated_utf8_notes_and_settings_are_backed_up() {
        let tmp = std::env::temp_dir().join(format!("orangeos_trunc_utf8_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let trunc_settings = "user_name=Alice\nwallpaper_id=not_an_int\ntruncated_line";
        fs::write(tmp.join("settings.conf"), trunc_settings).unwrap();
        let _s = load_settings(&tmp);
        save_settings(&tmp, &ShellSettings::default());
        assert!(tmp.join("settings.conf.corrupt.bak").exists());
        assert_eq!(
            fs::read_to_string(tmp.join("settings.conf.corrupt.bak")).unwrap(),
            trunc_settings
        );

        let trunc_notes = "Work|1";
        fs::write(tmp.join("notes.txt"), trunc_notes).unwrap();
        let _n = load_notes(&tmp);
        save_notes(
            &tmp,
            &[NoteRecord {
                category: "General".into(),
                pinned: false,
                text: "New".into(),
            }],
        );
        assert!(tmp.join("notes.txt.corrupt.bak").exists());
        assert_eq!(
            fs::read_to_string(tmp.join("notes.txt.corrupt.bak")).unwrap(),
            trunc_notes
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn timezone_validation_and_persistence_work() {
        let tmp = std::env::temp_dir().join(format!("orangeos_tz_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let mut s = ShellSettings::default();
        s.timezone = "Asia/Kolkata".to_string();
        save_settings(&tmp, &s);
        let loaded = load_settings(&tmp);
        assert_eq!(loaded.timezone, "Asia/Kolkata");
        assert!(validate_timezone_name("../etc/passwd").is_err());
        assert!(validate_timezone_name("Asia/Kolkata").is_ok());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn log_sanitization_redacts_secrets_and_reads_crash_reports() {
        let raw =
            "Boot OK\npassword=supersecret123\nnotes_content=my private diary\nNormal log line";
        let clean = sanitize_log_text(raw);
        assert!(clean.contains("Boot OK"));
        assert!(clean.contains("Normal log line"));
        assert!(!clean.contains("supersecret123"));
        assert!(!clean.contains("my private diary"));

        let tmp = std::env::temp_dir().join(format!("orangeos_crash_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        write_crash_report(
            &tmp,
            "main",
            "crates/orange-shell/src/main.rs:42",
            "test panic",
        );
        let crashes = read_system_logs(&tmp, "crashes");
        assert!(crashes.contains("test panic"));
        assert!(crashes.contains("crates/orange-shell/src/main.rs:42"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn terminal_timeout_kills_compound_command_tree_fast() {
        let mut cwd = std::env::temp_dir();
        let cmd = if cfg!(windows) {
            "ping -n 9 127.0.0.1 >nul & echo x"
        } else {
            "sleep 8; echo x"
        };
        let t0 = Instant::now();
        let (out, _) = run_terminal_command_with_timeout(&mut cwd, cmd, Duration::from_millis(250));
        let elapsed = t0.elapsed();
        assert!(
            elapsed < Duration::from_secs(3),
            "compound timeout took {elapsed:?}: {out}"
        );
        assert!(out.contains("timed out"), "unexpected output: {out}");
    }

    #[test]
    fn sanitize_log_text_truncates_non_ascii_on_char_boundary() {
        let unit = "🔥日本語テスト — log entry\n";
        let big = unit.repeat(1600);
        assert!(big.len() > 32 * 1024);
        let out = sanitize_log_text(&big);
        assert!(out.starts_with("...[truncated]...\n"));
        assert!(out.len() <= 32 * 1024 + 32);
    }

    #[test]
    fn preview_acknowledgement_persists_in_temp_dir() {
        let tmp = std::env::temp_dir().join(format!("orangeos_preview_ack_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        assert!(!is_preview_acknowledged(&tmp));
        mark_preview_acknowledged(&tmp);
        assert!(is_preview_acknowledged(&tmp));
        let _ = fs::remove_dir_all(&tmp);
    }
}

pub fn detect_current_timezone() -> String {
    #[cfg(target_os = "linux")]
    {
        if let Ok(tz) = fs::read_to_string("/etc/TZ") {
            let trimmed = tz.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        if let Ok(tz) = std::env::var("TZ") {
            let trimmed = tz.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        "UTC".to_string()
    }
    #[cfg(not(target_os = "linux"))]
    {
        "Local (Windows Host)".to_string()
    }
}

pub fn list_timezones() -> Vec<String> {
    let base = vec![
        "UTC",
        "Asia/Kolkata",
        "America/New_York",
        "America/Chicago",
        "America/Los_Angeles",
        "Europe/London",
        "Europe/Berlin",
        "Europe/Paris",
        "Asia/Tokyo",
        "Asia/Singapore",
        "Australia/Sydney",
    ];
    #[cfg(target_os = "linux")]
    {
        let mut out: Vec<String> = base
            .into_iter()
            .filter(|tz| *tz == "UTC" || Path::new("/usr/share/zoneinfo").join(tz).exists())
            .map(str::to_string)
            .collect();
        if out.is_empty() {
            out.push("UTC".to_string());
        }
        out
    }
    #[cfg(not(target_os = "linux"))]
    {
        base.into_iter().map(str::to_string).collect()
    }
}

pub fn validate_timezone_name(tz: &str) -> Result<String, String> {
    let trimmed = tz.trim();
    if trimmed.is_empty()
        || trimmed.contains("..")
        || trimmed.starts_with('/')
        || trimmed.contains('\\')
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '+'))
    {
        return Err("Invalid timezone identifier.".to_string());
    }
    Ok(trimmed.to_string())
}

pub fn apply_timezone(tz: &str) -> Result<String, String> {
    let clean = validate_timezone_name(tz)?;
    #[cfg(not(target_os = "linux"))]
    {
        Ok(format!(
            "Timezone preference saved ({clean}); Windows host controls system clock."
        ))
    }
    #[cfg(target_os = "linux")]
    {
        let zone_file = Path::new("/usr/share/zoneinfo").join(&clean);
        if !zone_file.exists() {
            return Err(format!("Timezone data not found for {clean}"));
        }
        let _ = fs::remove_file("/etc/localtime");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&zone_file, "/etc/localtime")
            .map_err(|e| format!("Failed to link /etc/localtime: {e}"))?;
        let _ = atomic_write(Path::new("/etc/TZ"), format!("{clean}\n").as_bytes());
        std::env::set_var("TZ", &clean);
        Ok(format!("Timezone updated to {clean}"))
    }
}

pub fn trigger_power_action(action: &str) -> Result<String, String> {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = action;
        Err(
            "Shutdown and reboot are only active when running OrangeOS on Linux / QEMU."
                .to_string(),
        )
    }
    #[cfg(target_os = "linux")]
    {
        let bin = match action {
            "shutdown" => "/sbin/poweroff",
            "reboot" => "/sbin/reboot",
            _ => return Err("Unsupported power action.".to_string()),
        };
        Command::new(bin)
            .spawn()
            .map_err(|e| format!("Failed to invoke {bin}: {e}"))?;
        Ok(format!("Initiating {action}..."))
    }
}

pub fn sanitize_log_text(raw: &str) -> String {
    let mut lines = Vec::new();
    for line in raw.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("password=")
            || lower.contains("secret=")
            || lower.contains("token=")
            || lower.contains("notes_content=")
            || lower.contains("notes.txt")
        {
            lines.push("[REDACTED SENSITIVE ENTRY]".to_string());
        } else {
            lines.push(line.to_string());
        }
    }
    let joined = lines.join("\n");
    if joined.len() > 32 * 1024 {
        let mut start = joined.len() - 32 * 1024;
        while start < joined.len() && !joined.is_char_boundary(start) {
            start += 1;
        }
        format!("...[truncated]...\n{}", &joined[start..])
    } else {
        joined
    }
}

pub fn write_crash_report(data_dir: &Path, thread: &str, location: &str, message: &str) {
    let crashes_dir = data_dir.join("crashes");
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = crashes_dir.join(format!("crash-{ts}.log"));
    let clean_msg = sanitize_log_text(message);
    let report = format!(
        "OrangeOS Crash Report\nTimestamp: {ts}\nVersion: {}\nPlatform: {}\nThread: {thread}\nLocation: {location}\nMessage: {clean_msg}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    );
    let _ = atomic_write(&path, report.as_bytes());
}

pub fn install_crash_hook(data_dir: PathBuf) {
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current()
            .name()
            .unwrap_or("unnamed")
            .to_string();
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "panic payload".to_string()
        };
        write_crash_report(&data_dir, &thread, &location, &msg);
        eprintln!("[orange-shell panic] {location}: {msg}");
    }));
}

pub fn read_system_logs(data_dir: &Path, kind: &str) -> String {
    match kind {
        "shell" => {
            #[cfg(target_os = "linux")]
            {
                for p in ["/var/log/orangeos.log", "/tmp/orangeos.log"] {
                    if let Ok(raw) = fs::read_to_string(p) {
                        if !raw.trim().is_empty() {
                            return sanitize_log_text(&raw);
                        }
                    }
                }
                "No OrangeOS compositor/shell log entries found yet.".to_string()
            }
            #[cfg(not(target_os = "linux"))]
            {
                format!(
                    "OrangeOS Shell {} running on {} ({}).\nData directory: {}\nNote contents and passwords are never written to logs.",
                    env!("CARGO_PKG_VERSION"),
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                    data_dir.display()
                )
            }
        }
        "crashes" => {
            let crashes_dir = data_dir.join("crashes");
            let Ok(entries) = fs::read_dir(&crashes_dir) else {
                return "No crash reports recorded.".to_string();
            };
            let mut files: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("log"))
                .collect();
            files.sort();
            files.reverse();
            if files.is_empty() {
                return "No crash reports recorded.".to_string();
            }
            let mut out = String::new();
            for p in files.into_iter().take(5) {
                if let Ok(raw) = fs::read_to_string(&p) {
                    out.push_str(&format!(
                        "=== {} ===\n{}\n\n",
                        p.file_name().unwrap_or_default().to_string_lossy(),
                        sanitize_log_text(&raw)
                    ));
                }
            }
            out.trim().to_string()
        }
        _ => {
            #[cfg(target_os = "linux")]
            {
                if let Ok(raw) = fs::read_to_string("/var/log/messages") {
                    if !raw.trim().is_empty() {
                        return sanitize_log_text(&raw);
                    }
                }
                if let Ok(out) = Command::new("dmesg").output() {
                    if out.status.success() {
                        let txt = String::from_utf8_lossy(&out.stdout);
                        let tail: Vec<&str> = txt.lines().rev().take(80).collect();
                        let ordered: Vec<&str> = tail.into_iter().rev().collect();
                        return sanitize_log_text(&ordered.join("\n"));
                    }
                }
                "No kernel or system log entries available.".to_string()
            }
            #[cfg(not(target_os = "linux"))]
            {
                "System kernel logs (dmesg / /var/log/messages) are available when booted on Linux / QEMU.".to_string()
            }
        }
    }
}
