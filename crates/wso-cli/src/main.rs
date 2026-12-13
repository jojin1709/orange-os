use std::path::PathBuf;
use std::process::Command;

use clap::{Parser, Subcommand};
use opa_packager::install_opa;

const DISTRO_NAME: &str = "OrangeOS";

#[derive(Debug, Parser)]
#[command(
    name = "wso",
    version,
    about = "Windows Subsystem for OrangeOS (WSO) controller"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Check or import the OrangeOS WSL2 rootfs
    Setup {
        /// Optional path to an orangeos-rootfs.tar.gz archive to import
        #[arg(long)]
        rootfs: Option<String>,
        /// Target installation directory for WSL2 virtual disk
        #[arg(long, default_value = r"C:\OrangeOS\wsl")]
        install_dir: String,
    },
    /// Launch orange-shell onto the Windows desktop via WSLg (or native fallback)
    Shell,
    /// Launch an installed OrangeOS or Android app as a standalone Windows window
    Run {
        /// Package ID or binary name (e.g. citrus-notes, expo-go-apk, orange-term)
        app: String,
    },
    /// Install a .opa (Orange Package Archive) file into OrangeOS
    Install {
        /// Path to the .opa archive file
        path: PathBuf,
    },
    /// Boot the OrangeOS live ISO in QEMU with virtio-gpu
    Vm {
        /// Optional path to orangeos-x86_64.iso
        #[arg(long)]
        iso: Option<PathBuf>,
        /// RAM in MB for the QEMU virtual machine
        #[arg(long, default_value_t = 2048)]
        ram: u32,
    },
    /// Inspect or bridge the qemu-vphone (vresearch101) source tree
    Vphone {
        /// Path to the qemu-vphone source directory (e.g. ../ios files)
        #[arg(long)]
        source: Option<PathBuf>,
    },
}

fn build_wsl_shell_args() -> Vec<String> {
    vec![
        "-d".to_string(),
        DISTRO_NAME.to_string(),
        "--".to_string(),
        "orange-shell".to_string(),
    ]
}

fn build_wsl_run_args(app: &str) -> Vec<String> {
    vec![
        "-d".to_string(),
        DISTRO_NAME.to_string(),
        "--".to_string(),
        "orange-compositor".to_string(),
        "--nested".to_string(),
        "--app".to_string(),
        app.to_string(),
    ]
}

fn is_orangeos_distro_installed() -> bool {
    let Ok(out) = Command::new("wsl.exe").args(["-l", "-q"]).output() else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let stdout = String::from_utf8_lossy(&out.stdout).replace('\0', "");
    stdout.lines().any(|line| line.trim() == DISTRO_NAME)
}

fn is_wsl_available() -> bool {
    Command::new("wsl.exe")
        .arg("--status")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn find_default_rootfs_tarball() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("dist").join("orangeos-wsl.tar.gz"),
        PathBuf::from("orangeos-wsl.tar.gz"),
    ];
    for p in candidates {
        if p.exists() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("orangeos-wsl.tar.gz");
            if sibling.exists() {
                return Some(sibling);
            }
        }
    }
    None
}

fn cmd_setup(rootfs: Option<&str>, install_dir: &str) -> i32 {
    println!("[wso] Checking Windows Subsystem for Linux (WSL2)...");
    if !is_wsl_available() {
        eprintln!("[wso] WSL2 is not installed or enabled on this Windows machine.");
        eprintln!(
            "      Run `wsl --install` in an elevated PowerShell, reboot, and re-run `wso setup`."
        );
        return 1;
    }

    if is_orangeos_distro_installed() {
        println!("[wso] Distro '{DISTRO_NAME}' is already registered in WSL2.");
        return 0;
    }

    let resolved_tar = rootfs
        .map(PathBuf::from)
        .or_else(find_default_rootfs_tarball);

    if let Some(tar_path) = resolved_tar {
        if !tar_path.exists() {
            eprintln!("[wso] Rootfs archive not found: {}", tar_path.display());
            return 1;
        }
        let _ = std::fs::create_dir_all(install_dir);
        println!(
            "[wso] Importing '{DISTRO_NAME}' from {} -> {install_dir}...",
            tar_path.display()
        );
        let tar_str = tar_path.to_string_lossy().to_string();
        let status = Command::new("wsl.exe")
            .args([
                "--import",
                DISTRO_NAME,
                install_dir,
                &tar_str,
                "--version",
                "2",
            ])
            .status();
        match status {
            Ok(s) if s.success() => {
                println!("[wso] Successfully imported '{DISTRO_NAME}'. Run `wso shell` to start.");
                return 0;
            }
            Ok(s) => {
                eprintln!("[wso] wsl --import exited with status {s}");
                return 1;
            }
            Err(err) => {
                eprintln!("[wso] Failed to invoke wsl.exe: {err}");
                return 1;
            }
        }
    }

    println!("[wso] '{DISTRO_NAME}' WSL2 distro is not installed yet.");
    println!("      1. Build the Alpine rootfs: `bash build/build-alpine-image.sh` (produces dist/orangeos-wsl.tar.gz)");
    println!("      2. Run `wso setup` (auto-detects dist/orangeos-wsl.tar.gz) or `wso setup --rootfs <path>`");
    0
}

fn cmd_shell() -> i32 {
    if is_orangeos_distro_installed() {
        println!("[wso] Launching orange-shell via WSLg ({DISTRO_NAME})...");
        let args = build_wsl_shell_args();
        match Command::new("wsl.exe").args(&args).spawn() {
            Ok(_) => return 0,
            Err(err) => eprintln!("[wso] WSLg launch failed: {err}"),
        }
    }

    // Native Windows fallback: launch sibling orange-shell.exe if present
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("orange-shell.exe")));
    if let Some(exe) = sibling.filter(|p| p.exists()) {
        println!(
            "[wso] WSL2 distro not found; launching native GPU preview: {}",
            exe.display()
        );
        match Command::new(exe).spawn() {
            Ok(_) => return 0,
            Err(err) => {
                eprintln!("[wso] Failed to launch orange-shell.exe: {err}");
                return 1;
            }
        }
    }

    eprintln!("[wso] Neither WSL2 distro '{DISTRO_NAME}' nor orange-shell.exe was found. Run `wso setup` first.");
    1
}

fn check_app_runtime_supported(app: &str, registry_root: &std::path::Path) -> Result<(), String> {
    let installed = opa_packager::list_installed_apps_in(registry_root);
    if let Some(m) = installed
        .into_iter()
        .find(|m| m.package_id == app || m.name.eq_ignore_ascii_case(app))
    {
        if m.runtime != opa_packager::OpaRuntime::Native {
            return Err(format!(
                "'{}' uses {} runtime (coming soon — launch blocked)",
                m.name,
                m.runtime.label()
            ));
        }
    }
    Ok(())
}

fn cmd_run(app: &str) -> i32 {
    let reg = opa_packager::app_registry_dir();
    if let Err(msg) = check_app_runtime_supported(app, &reg) {
        eprintln!("[wso] {msg}");
        return 1;
    }
    if !is_orangeos_distro_installed() {
        eprintln!("[wso] '{DISTRO_NAME}' WSL2 distro is not installed. Run `wso setup` first.");
        return 1;
    }
    println!("[wso] Launching '{app}' via WSLg...");
    let args = build_wsl_run_args(app);
    match Command::new("wsl.exe").args(&args).spawn() {
        Ok(_) => 0,
        Err(err) => {
            eprintln!("[wso] Failed to launch '{app}': {err}");
            1
        }
    }
}

fn cmd_install(path: &PathBuf) -> i32 {
    match install_opa(path) {
        Ok((manifest, install_dir)) => {
            println!(
                "[wso] Installed {} ({}) v{} [{}] -> {}",
                manifest.name,
                manifest.package_id,
                manifest.version,
                manifest.runtime.label(),
                install_dir.display()
            );
            0
        }
        Err(err) => {
            eprintln!("[wso] Failed to install {}: {err}", path.display());
            1
        }
    }
}

fn find_qemu_binary() -> Option<(PathBuf, Option<PathBuf>)> {
    let mut candidates = vec![
        PathBuf::from(r"C:\Users\jojin\qemu\qemu-system-x86_64.exe"),
        PathBuf::from(r"C:\Program Files\qemu\qemu-system-x86_64.exe"),
    ];
    if let Ok(profile) = std::env::var("USERPROFILE") {
        candidates.insert(
            0,
            PathBuf::from(profile)
                .join("qemu")
                .join("qemu-system-x86_64.exe"),
        );
    }
    for exe in candidates {
        if exe.exists() {
            let share = exe.parent().map(|p| p.join("share")).filter(|s| s.is_dir());
            return Some((exe, share));
        }
    }
    if Command::new("qemu-system-x86_64")
        .arg("--version")
        .output()
        .is_ok()
    {
        return Some((PathBuf::from("qemu-system-x86_64"), None));
    }
    None
}

fn cmd_vm(iso: Option<&PathBuf>, ram: u32) -> i32 {
    let iso_path = iso.cloned().or_else(|| {
        let p = PathBuf::from("dist").join("orangeos-x86_64.iso");
        p.exists().then_some(p)
    });

    let Some(iso_path) = iso_path.filter(|p| p.exists()) else {
        eprintln!("[wso] Could not find dist/orangeos-x86_64.iso. Pass `--iso <path>` or download from GitHub Releases.");
        return 1;
    };

    let Some((qemu_exe, share_dir)) = find_qemu_binary() else {
        eprintln!("[wso] QEMU (qemu-system-x86_64) not found. Install QEMU or extract it to %USERPROFILE%\\qemu.");
        return 1;
    };

    println!(
        "[wso] Booting {} in QEMU ({ram} MB RAM, virtio-gpu)...",
        iso_path.display()
    );
    let mut cmd = Command::new(&qemu_exe);
    if let Some(share) = share_dir {
        cmd.arg("-L").arg(share);
    }
    cmd.args([
        "-accel",
        "whpx,kernel-irqchip=off",
        "-accel",
        "tcg",
        "-m",
        &ram.to_string(),
        "-smp",
        "2",
        "-cdrom",
        &iso_path.to_string_lossy(),
        "-vga",
        "virtio",
        "-display",
        "sdl",
        "-usb",
        "-device",
        "usb-tablet",
    ]);

    match cmd.spawn() {
        Ok(_) => 0,
        Err(err) => {
            eprintln!("[wso] Failed to launch QEMU: {err}");
            1
        }
    }
}

fn cmd_vphone(source: Option<&PathBuf>) -> i32 {
    let src_dir = source.cloned().unwrap_or_else(|| {
        let p1 = PathBuf::from("..").join("ios files");
        if p1.is_dir() {
            p1
        } else {
            PathBuf::from("ios files")
        }
    });

    if !src_dir.is_dir() {
        eprintln!(
            "[wso] qemu-vphone source directory not found at {}",
            src_dir.display()
        );
        return 1;
    }

    let version =
        std::fs::read_to_string(src_dir.join("VERSION")).unwrap_or_else(|_| "unknown".to_string());
    println!(
        "[wso] Found qemu-vphone source: {} (VERSION: {})",
        src_dir.display(),
        version.trim()
    );
    println!("[wso] Target machine: -M vresearch101 (Apple GXF + apple-gfx-mmio / reims-vgpu)");
    println!("[wso] Note: qemu-vphone requires building with Meson/Ninja on a Linux x86_64 host");
    println!(
        "      and a user-supplied iOS firmware (.ipsw). Use `wso vm` to boot OrangeOS directly."
    );
    0
}

fn main() {
    let cli = Cli::parse();
    let code = match cli.command {
        Commands::Setup {
            rootfs,
            install_dir,
        } => cmd_setup(rootfs.as_deref(), &install_dir),
        Commands::Shell => cmd_shell(),
        Commands::Run { app } => cmd_run(&app),
        Commands::Install { path } => cmd_install(&path),
        Commands::Vm { iso, ram } => cmd_vm(iso.as_ref(), ram),
        Commands::Vphone { source } => cmd_vphone(source.as_ref()),
    };
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_setup_shell_and_run_subcommands() {
        let c1 = Cli::try_parse_from(["wso", "setup"]).unwrap();
        assert!(matches!(c1.command, Commands::Setup { .. }));

        let c2 = Cli::try_parse_from(["wso", "shell"]).unwrap();
        assert!(matches!(c2.command, Commands::Shell));

        let c3 = Cli::try_parse_from(["wso", "run", "citrus-notes"]).unwrap();
        match c3.command {
            Commands::Run { app } => assert_eq!(app, "citrus-notes"),
            _ => panic!("expected Run"),
        }

        let c4 = Cli::try_parse_from(["wso", "install", "demo.opa"]).unwrap();
        match c4.command {
            Commands::Install { path } => assert_eq!(path, PathBuf::from("demo.opa")),
            _ => panic!("expected Install"),
        }

        let c5 = Cli::try_parse_from(["wso", "vm", "--ram", "4096"]).unwrap();
        match c5.command {
            Commands::Vm { ram, .. } => assert_eq!(ram, 4096),
            _ => panic!("expected Vm"),
        }

        let c6 = Cli::try_parse_from(["wso", "vphone"]).unwrap();
        assert!(matches!(c6.command, Commands::Vphone { .. }));
    }

    #[test]
    fn wsl_command_builders_target_orangeos_distro() {
        assert_eq!(
            build_wsl_shell_args(),
            vec!["-d", "OrangeOS", "--", "orange-shell"]
        );
        assert_eq!(
            build_wsl_run_args("expo-go-apk"),
            vec![
                "-d",
                "OrangeOS",
                "--",
                "orange-compositor",
                "--nested",
                "--app",
                "expo-go-apk"
            ]
        );
    }

    #[test]
    fn cli_blocks_non_native_runtime_launch() {
        let reg = std::env::temp_dir().join(format!("wso_cli_rt_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&reg);
        let apk = opa_packager::OpaManifest {
            name: "Expo Dev Client".to_string(),
            package_id: "dev.expo.client".to_string(),
            version: "52.0.4".to_string(),
            runtime: opa_packager::OpaRuntime::AndroidApk,
            entrypoint: "bin/expo.apk".to_string(),
            permissions: vec![],
        };
        opa_packager::install_manifest_to(&apk, &reg).unwrap();
        let err = check_app_runtime_supported("dev.expo.client", &reg).unwrap_err();
        assert!(err.contains("coming soon"));
        let _ = std::fs::remove_dir_all(&reg);
    }
}
