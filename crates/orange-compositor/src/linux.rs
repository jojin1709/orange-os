//! Linux Wayland / DRM-KMS session runner with libseat/seatd and automatic software fallback.

use std::path::Path;
use std::process::Command;

use crate::state::{CompositorBackend, CompositorState};

fn has_dri_device() -> bool {
    Path::new("/dev/dri/card0").exists() || Path::new("/dev/dri/renderD128").exists()
}

fn has_display_server() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_some()
}

fn configure_gpu_fallback_env() -> bool {
    if std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_some() {
        return true;
    }
    if !has_dri_device() {
        unsafe {
            std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1");
            if has_display_server() {
                std::env::set_var("SLINT_BACKEND", "winit-software");
            } else {
                std::env::set_var("SLINT_BACKEND", "linuxkms-software");
            }
        }
        return true;
    }
    false
}

fn launch_shell_and_wait() -> Result<(), String> {
    let shell_bin = if Path::new("/usr/local/bin/orange-shell").exists() {
        "/usr/local/bin/orange-shell"
    } else {
        "orange-shell"
    };

    let mut cmd = Command::new(shell_bin);
    cmd.env("ORANGEOS_FULLSCREEN", "1");
    if !has_display_server() && std::env::var_os("SLINT_BACKEND").is_none() {
        cmd.env("SLINT_BACKEND", "linuxkms");
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to spawn {shell_bin}: {e}"))?;
    let status = child
        .wait()
        .map_err(|e| format!("failed waiting on {shell_bin}: {e}"))?;

    if !status.success() && !has_display_server() {
        eprintln!("[orange-compositor] {shell_bin} exited with {status}; retrying with linuxkms-software...");
        let mut sw_cmd = Command::new(shell_bin);
        sw_cmd
            .env("ORANGEOS_FULLSCREEN", "1")
            .env("LIBGL_ALWAYS_SOFTWARE", "1")
            .env("SLINT_BACKEND", "linuxkms-software");
        let mut sw_child = sw_cmd
            .spawn()
            .map_err(|e| format!("failed to spawn software fallback {shell_bin}: {e}"))?;
        let sw_status = sw_child
            .wait()
            .map_err(|e| format!("failed waiting on software fallback {shell_bin}: {e}"))?;
        if !sw_status.success() {
            eprintln!("[orange-compositor] linuxkms-software exited with {sw_status}; retrying with linuxkms-noseat-software...");
            let mut noseat_cmd = Command::new(shell_bin);
            noseat_cmd
                .env("ORANGEOS_FULLSCREEN", "1")
                .env("LIBGL_ALWAYS_SOFTWARE", "1")
                .env("SLINT_BACKEND", "linuxkms-noseat-software");
            let mut noseat_child = noseat_cmd
                .spawn()
                .map_err(|e| format!("failed to spawn noseat fallback {shell_bin}: {e}"))?;
            let noseat_status = noseat_child
                .wait()
                .map_err(|e| format!("failed waiting on noseat fallback {shell_bin}: {e}"))?;
            println!("[orange-compositor] noseat software fallback exited with {noseat_status}");
        }
    } else {
        println!("[orange-compositor] orange-shell exited with {status}");
    }
    Ok(())
}

pub fn run_linux_compositor(backend: CompositorBackend) -> Result<(), String> {
    if std::env::var_os("XDG_RUNTIME_DIR").is_none() {
        let runtime_dir = "/run/user/0";
        let _ = std::fs::create_dir_all(runtime_dir);
        unsafe {
            std::env::set_var("XDG_RUNTIME_DIR", runtime_dir);
        }
    }

    let sw_fallback = configure_gpu_fallback_env();
    let mut state = CompositorState::new();
    let _shell_id = state.register_surface("org.orangeos.shell", "OrangeOS Shell", 1280, 800);

    match backend {
        CompositorBackend::DrmKms => {
            println!(
                "[orange-compositor] Starting DRM/KMS + libseat/libinput session (software_fallback={sw_fallback})"
            );
            launch_shell_and_wait()?;
        }
        CompositorBackend::Nested => {
            println!(
                "[orange-compositor] Starting Nested Wayland/WSLg session (software_fallback={sw_fallback})"
            );
            launch_shell_and_wait()?;
        }
    }

    Ok(())
}
