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
        eprintln!("      Run `wsl --install` in an elevated PowerShell, reboot, and re-run `wso setup`.");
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
            .args(["--import", DISTRO_NAME, install_dir, &tar_str, "--version", "2"])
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
        println!("[wso] WSL2 distro not found; launching native GPU preview: {}", exe.display());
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

fn cmd_run(app: &str) -> i32 {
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

fn main() {
    let cli = Cli::parse();
    let code = match cli.command {
        Commands::Setup { rootfs, install_dir } => cmd_setup(rootfs.as_deref(), &install_dir),
        Commands::Shell => cmd_shell(),
        Commands::Run { app } => cmd_run(&app),
        Commands::Install { path } => cmd_install(&path),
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
}
