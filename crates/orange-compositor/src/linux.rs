//! Linux Wayland / DRM-KMS session runner with libseat/seatd and automatic software fallback.

use std::path::Path;
use std::process::Command;

use crate::state::{CompositorBackend, CompositorState};

fn has_dri_device() -> bool {
    Path::new("/dev/dri/card0").exists() || Path::new("/dev/dri/renderD128").exists()
}

fn has_render_node() -> bool {
    Path::new("/dev/dri/renderD128").exists()
}

fn has_display_server() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_some()
}

pub fn is_safe_mode_cmdline(cmdline: &str) -> bool {
    cmdline.split_whitespace().any(|tok| {
        matches!(
            tok,
            "orangeos.safemode=1"
                | "safemode"
                | "SLINT_BACKEND=linuxkms-software"
                | "LIBGL_ALWAYS_SOFTWARE=1"
        )
    })
}

fn read_safe_mode_from_proc() -> bool {
    if std::env::var_os("ORANGEOS_SAFE_MODE").is_some() {
        return true;
    }
    std::fs::read_to_string("/proc/cmdline")
        .map(|s| is_safe_mode_cmdline(&s))
        .unwrap_or(false)
}

pub fn is_vm_from_strings(
    sys_vendor: &str,
    product_name: &str,
    cpuinfo: &str,
    has_hypervisor_type: bool,
) -> bool {
    if has_hypervisor_type {
        return true;
    }
    let combined = format!("{sys_vendor} {product_name}").to_ascii_lowercase();
    for needle in [
        "qemu",
        "bochs",
        "vmware",
        "virtualbox",
        "innotek",
        "xen",
        "kvm",
        "virtual machine",
        "bhyve",
    ] {
        if combined.contains(needle) {
            return true;
        }
    }
    cpuinfo.lines().any(|line| {
        let lower = line.to_ascii_lowercase();
        lower.starts_with("flags") && lower.split_whitespace().any(|f| f == "hypervisor")
    })
}

fn is_virtual_machine() -> bool {
    let has_hv = std::fs::read_to_string("/sys/hypervisor/type")
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let vendor = std::fs::read_to_string("/sys/class/dmi/id/sys_vendor").unwrap_or_default();
    let product = std::fs::read_to_string("/sys/class/dmi/id/product_name").unwrap_or_default();
    let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    is_vm_from_strings(&vendor, &product, &cpuinfo, has_hv)
}

fn read_primary_drm_driver() -> Option<String> {
    let target = std::fs::read_link("/sys/class/drm/card0/device/driver").ok()?;
    target
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string())
}

pub fn should_use_software_renderer(
    has_dri: bool,
    has_render: bool,
    is_vm: bool,
    drm_driver: Option<&str>,
    safe_mode: bool,
) -> bool {
    if safe_mode || !has_dri || !has_render {
        return true;
    }
    if let Some(drv) = drm_driver {
        let lower = drv.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "bochs-drm" | "simpledrm" | "cirrus" | "ast" | "mgag200" | "hyperv_drm"
        ) {
            return true;
        }
        if is_vm && lower != "virtio-pci" && lower != "virtio_gpu" && lower != "vmwgfx" {
            return true;
        }
    }
    false
}

fn configure_gpu_fallback_env() -> (bool, bool) {
    let safe_mode = read_safe_mode_from_proc();
    if safe_mode {
        unsafe {
            std::env::set_var("ORANGEOS_SAFE_MODE", "1");
            std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1");
            if has_display_server() {
                std::env::set_var("SLINT_BACKEND", "winit-software");
            } else {
                std::env::set_var("SLINT_BACKEND", "linuxkms-software");
            }
        }
        return (true, true);
    }

    if std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_some() {
        return (true, false);
    }

    let drm_driver = read_primary_drm_driver();
    let sw = should_use_software_renderer(
        has_dri_device(),
        has_render_node(),
        is_virtual_machine(),
        drm_driver.as_deref(),
        false,
    );
    if sw {
        unsafe {
            std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1");
            if has_display_server() {
                std::env::set_var("SLINT_BACKEND", "winit-software");
            } else {
                std::env::set_var("SLINT_BACKEND", "linuxkms-software");
            }
        }
        return (true, false);
    }
    (false, false)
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

    let (sw_fallback, safe_mode) = configure_gpu_fallback_env();
    let mut state = CompositorState::new();
    let _shell_id = state.register_surface("org.orangeos.shell", "OrangeOS Shell", 1280, 800);

    match backend {
        CompositorBackend::DrmKms => {
            println!(
                "[orange-compositor] Starting DRM/KMS + libseat/libinput session (software_fallback={sw_fallback}, safe_mode={safe_mode})"
            );
            launch_shell_and_wait()?;
        }
        CompositorBackend::Nested => {
            println!(
                "[orange-compositor] Starting Nested Wayland/WSLg session (software_fallback={sw_fallback}, safe_mode={safe_mode})"
            );
            launch_shell_and_wait()?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_safe_mode_from_proc_cmdline() {
        assert!(is_safe_mode_cmdline(
            "BOOT_IMAGE=/boot/vmlinuz-lts rw orangeos.safemode=1 console=tty0"
        ));
        assert!(is_safe_mode_cmdline(
            "root=UUID=1234 rw LIBGL_ALWAYS_SOFTWARE=1 SLINT_BACKEND=linuxkms-software"
        ));
        assert!(!is_safe_mode_cmdline(
            "BOOT_IMAGE=/boot/vmlinuz-lts rw loglevel=3 console=tty0"
        ));
    }

    #[test]
    fn detects_vm_without_3d_uses_software_but_real_gpu_uses_hardware() {
        assert!(is_vm_from_strings(
            "QEMU",
            "Standard PC (i440FX + PIIX, 1996)",
            "",
            false
        ));
        assert!(is_vm_from_strings("", "", "flags\t: fpu hypervisor", false));
        assert!(!is_vm_from_strings(
            "ASUS",
            "ROG Strix",
            "flags\t: fpu sse",
            false
        ));

        // QEMU -vga std (bochs-drm, no renderD128) -> software
        assert!(should_use_software_renderer(
            true,
            false,
            true,
            Some("bochs-drm"),
            false
        ));
        // Real hardware (i915 + renderD128) -> hardware GPU
        assert!(!should_use_software_renderer(
            true,
            true,
            false,
            Some("i915"),
            false
        ));
        // Safe mode always forces software
        assert!(should_use_software_renderer(
            true,
            true,
            false,
            Some("amdgpu"),
            true
        ));
    }
}
