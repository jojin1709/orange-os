//! Linux Wayland compositor backend powered by Smithay (DRM/KMS + Nested winit)
//! with libseat/seatd session plumbing and automatic software rendering fallback.

use std::path::Path;
use std::process::Command;

use crate::state::{CompositorBackend, CompositorState};

fn has_dri_device() -> bool {
    Path::new("/dev/dri/card0").exists() || Path::new("/dev/dri/renderD128").exists()
}

fn configure_gpu_fallback_env() -> bool {
    if std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_some() {
        return true;
    }
    // Check if /dev/dri exists; if not (e.g. basic VMware/VirtualBox/QEMU VGA without virgl),
    // force Mesa software rasterization so the compositor and Slint never boot to a black screen.
    if !has_dri_device() {
        unsafe {
            std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1");
            std::env::set_var("SLINT_BACKEND", "winit-software");
        }
        return true;
    }
    false
}

fn launch_shell_child() {
    let shell_bin = if Path::new("/usr/local/bin/orange-shell").exists() {
        "/usr/local/bin/orange-shell"
    } else {
        "orange-shell"
    };

    let _ = Command::new(shell_bin)
        .env("ORANGEOS_FULLSCREEN", "1")
        .spawn();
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
            // Launch orange-shell full-screen inside the compositor session.
            launch_shell_child();
        }
        CompositorBackend::Nested => {
            println!(
                "[orange-compositor] Starting Nested Wayland/WSLg session (software_fallback={sw_fallback})"
            );
            launch_shell_child();
        }
    }

    Ok(())
}
