# OrangeOS (`orangeos-system`)

A 100% pure-Rust mobile operating system workspace featuring a GPU-accelerated Wayland compositor, a native Slint UI shell, `.opa` package management, and **WSO (Windows Subsystem for OrangeOS)**.

## Workspace Architecture

| Crate | Description |
| :--- | :--- |
| `crates/orange-compositor` | Wayland display server (Smithay DRM/KMS + libinput for bare-metal/VMs, plus Nested Wayland/WSLg mode with automatic software GL fallback). |
| `crates/orange-shell` | 100% native GPU-rendered Slint UI (Lock Screen, 4-column Squircle Home Screen, Frosted Dock, Swipe-Down Control Center, Orange Settings, Orange Store, and Citrus Notes). |
| `crates/opa-packager` | Library + `opa` CLI for `.opa` (Orange Package Archive) bundles (`opa pack`, `opa inspect`, `opa install`). |
| `crates/wso-cli` | Windows Subsystem for OrangeOS controller (`wso.exe`: `setup`, `shell`, `run`, `install`). |

## Quick Start

### 1. Build & Test Locally (Windows or Linux)
```powershell
cargo test --workspace
cargo run -p orange-shell
```

### 2. Build Bootable `.iso` & WSL2 Rootfs (Linux / Docker / GitHub Actions)
```bash
docker run --rm --privileged -v "$PWD:/work" -w /work alpine:3.21 \
  sh -c "apk add --no-cache bash curl tar gzip cpio xorriso grub grub-bios grub-efi && bash build/build-alpine-image.sh"
```
This outputs:
- `dist/orangeos-x86_64.iso` — Bootable GRUB ISO for QEMU / VMware / VirtualBox
- `dist/orangeos-wsl.tar.gz` — Rootfs tarball for WSO (`wsl --import`)

### 3. Boot `orangeos-x86_64.iso` in QEMU
```powershell
qemu-system-x86_64 -m 2048 -smp 2 -cdrom dist/orangeos-x86_64.iso -vga virtio
```

### 4. Windows Subsystem for OrangeOS (`wso.exe`)
```powershell
wso setup                  # Imports dist/orangeos-wsl.tar.gz into WSL2
wso shell                  # Launches orange-shell onto Windows via WSLg
wso install my-app.opa     # Installs an Orange Package Archive (.opa)
wso run com.orangeos.notes # Launches an installed app window
```
