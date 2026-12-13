<p align="center"><img src="assets/branding/orangeos-icon.svg" width="128" alt="OrangeOS icon"></p>
<h1 align="center">OrangeOS</h1>
<p align="center"><strong>100% Pure-Rust Mobile Operating System &amp; WSO</strong><br>Native Wayland compositor, Slint GPU shell, <code>.opa</code> packages, and Windows Subsystem for OrangeOS.</p>
<p align="center">
  <img src="https://img.shields.io/badge/version-0.2.0-ff7a1a?style=flat-square" alt="Version 0.2.0">
  <img src="https://img.shields.io/badge/rust-pure%20rust-b7410e?style=flat-square&logo=rust" alt="100% Pure Rust">
  <img src="https://img.shields.io/badge/platform-Linux%20x86__64%20%7C%20WSL2%20%7C%20Windows-0b0c12?style=flat-square" alt="Platforms">
  <img src="https://img.shields.io/badge/license-GPL--3.0--only-4ade80?style=flat-square" alt="GPL-3.0-only License">
</p>

**OrangeOS** (`orangeos-system`) is a pure-Rust mobile operating system workspace built from the ground up with a GPU-accelerated Wayland compositor (**Smithay**), a native declarative UI shell (**Slint**), a custom `.opa` (**Orange Package Archive**) application format, and **WSO** (*Windows Subsystem for OrangeOS*) so it runs seamlessly on bare-metal/VMs (`orangeos-x86_64.iso`), inside **WSL2/WSLg** on Windows (`orangeos-wsl.tar.gz`), and natively on desktop.

> **Early Development Notice:** OrangeOS is an active, fast-moving systems project. Core compositor, shell, `.opa` packaging, and Alpine Linux ISO/WSL2 pipelines are functional and continuously evolving. Please search existing [issues](https://github.com/jojin1709/orange-os/issues) before opening a new one, and include build or runtime logs when reporting bugs.

<p align="center">
  <a href="https://jojin1709.github.io/orange-os/">Docs Website</a> ·
  <a href="https://github.com/jojin1709/orange-os/releases/latest">Latest Release</a> ·
  <a href="https://github.com/jojin1709/orange-os/actions">CI Builds</a> ·
  <a href="#features">Features</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="#orange-package-archive-opa">.opa Packages</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#project-structure">Project structure</a> ·
  <a href="#credits-and-acknowledgments">Credits</a>
</p>

---

## Features

- **Native Wayland Compositor (`orange-compositor`)** — Powered by Smithay (`DRM/KMS` + `libinput` + `libseat`/`seatd`) for bare-metal/VM boots, plus Nested Wayland/WSLg mode with automatic `LIBGL_ALWAYS_SOFTWARE=1` fallback so VMs without 3D acceleration never boot to a black screen.
- **100% Native Adaptive OS Shell (`orange-shell`)** — Built with Slint (zero HTML/CSS/WebView) with **three adaptive layouts** (Compact Mobile, Medium Tablet, and Maximized Desktop):
  - **Multi-Window Desktop Manager:** Draggable titlebars, Snap Left/Right, corner resize, Minimize/Maximize/Close, `W1`/`W2` workspaces, floating bottom Dock, and right-click context menu.
  - **Live System & Control Center:** Real Windows/Linux local clock, physical memory (`GlobalMemoryStatusEx` / `/proc/meminfo`), disk capacity (`GetDiskFreeSpaceExW` / `df`), categorized Notifications, and *Shell Preview* quick toggles.
  - **Built-in Apps:** **Orange Store** (`.opa` install/uninstall, search, `"Coming soon"` guard for unimplemented Android APK / Wasm runtimes), **Files** (tabs, Places sidebar, file preview), **Citrus Notes** (persistent create/edit/pin/search), **Terminal** (dual shell tabs + history), **Monitor**, and 9-category **Settings**.
- **Orange Package Archive (`.opa`)** — Self-contained ZIP-based app bundles (`manifest.toml`, `icon.png`, `bin/`) supporting `native`, `android-apk`, and `wasm` runtimes. Apps installed via **Orange Store ("Get")** or CLI dynamically appear on the Home Screen and persist across restarts.
- **Windows Subsystem for OrangeOS (`wso.exe`)** — Bridges Windows and the OrangeOS WSL2 distro (`wso setup`, `wso shell`, `wso install <file.opa>`, `wso run <app>`), with a native Windows `orange-shell.exe` fallback when WSL2 is not yet installed.
- **Automated Alpine Linux ISO & WSL2 Pipeline** — Reproducible musl build via `build/build-alpine-image.sh` and GitHub Actions outputting `dist/orangeos-x86_64.iso` and `dist/orangeos-wsl.tar.gz`.

---

## Screenshots

**OrangeOS Desktop & Settings (Native Slint UI)**

![OrangeOS Desktop and Settings](assets/screenshots/orangeos-desktop-home.png)

**OrangeOS Desktop & Orange Store**

![OrangeOS Desktop and Orange Store](assets/screenshots/orangeos-desktop-store.png)

**OrangeOS Compact Mobile View**

<p align="center"><img src="assets/screenshots/orangeos-mobile-home.png" width="380" alt="OrangeOS Compact Mobile View"></p>

---

## Getting started

### Option 1: Run `orange-shell` Natively on Windows or Linux
```powershell
git clone https://github.com/jojin1709/orange-os.git
cd orange-os
cargo test --workspace
cargo run -p orange-shell
```

### Option 2: Boot `orangeos-x86_64.iso` in QEMU / VMware / VirtualBox
Download `orangeos-x86_64.iso` from the latest [GitHub Actions](https://github.com/jojin1709/orange-os/actions) artifact (or [Releases](https://github.com/jojin1709/orange-os/releases) on `v*` tags), then boot it with QEMU:
```powershell
qemu-system-x86_64 -m 2048 -smp 2 -cdrom dist/orangeos-x86_64.iso -vga std -display sdl -usb -device usb-tablet
```
OpenRC automatically logs in on `tty1`, starts `udev` and `seatd`, and launches `orange-compositor` → `orange-shell` full-screen. Click **Swipe Up or Click to Unlock** (or press `Enter` / `Space` / `↑`), and press `Esc` to return Home.

### Option 3: Windows Subsystem for OrangeOS (`wso.exe`)
1. Ensure WSL2 is enabled on Windows (`wsl --install` in an elevated PowerShell).
2. Place `orangeos-wsl.tar.gz` in `dist/` (or pass `--rootfs <path>`).
3. Run:
   ```powershell
   cargo run -p wso-cli -- setup
   cargo run -p wso-cli -- shell
   ```

---

## Orange Package Archive (`.opa`)

Use `opa` (from `crates/opa-packager`) or `wso.exe` to bundle, inspect, and install OrangeOS applications:

```powershell
# Pack an app directory (containing manifest.toml, icon.png, bin/)
cargo run -p opa-packager -- pack ./my-app -o my-app.opa

# Inspect a .opa manifest
cargo run -p opa-packager -- inspect my-app.opa

# Install into the local OrangeOS app registry
cargo run -p opa-packager -- install my-app.opa
# Or via WSO on Windows:
wso install my-app.opa
```

Example `manifest.toml`:
```toml
name = "Citrus Notes"
package_id = "com.orangeos.notes"
version = "1.2.0"
runtime = "native" # "native" | "android-apk" | "wasm"
entrypoint = "bin/citrus-notes"
permissions = ["storage", "keyboard"]
```

---

## How it works

```text
Windows Desktop (wso.exe / WSLg)   OR   Bare-Metal / QEMU / VMware (GRUB + Alpine Linux)
                │                                           │
                └─────────────────┬─────────────────────────┘
                                  ▼
              orange-compositor (Smithay DRM/KMS & Nested Wayland)
                                  │
                                  ▼
                orange-shell (Slint Native GPU / Software Fallback)
                                  │
                                  ▼
             Installed .opa Apps (Native Rust · Android .apk · Wasm)
```

---

## Project structure

- `crates/orange-compositor` — Wayland compositor (`DRM/KMS`, `libinput`, `seatd`, nested `winit`, spring transition math).
- `crates/orange-shell` — Slint declarative UI (`ui/shell.slint`, `ui/theme.slint`) and local `.opa` Store integration.
- `crates/opa-packager` — `.opa` archive library and `opa` CLI (`pack`, `inspect`, `install`).
- `crates/wso-cli` — Windows Subsystem for OrangeOS controller (`wso.exe`).
- `build/` — Reproducible Alpine Linux (`x86_64` musl) build script, OpenRC `inittab` & service, and GRUB config.
- `docs/` — Editorial GitHub Pages documentation website (`https://jojin1709.github.io/orange-os/`).
- `.github/workflows/` — Automated CI pipelines for `orangeos-x86_64.iso`, `orangeos-wsl.tar.gz`, and GitHub Pages.

---

## Roadmap

- Complete Smithay DRM/KMS + `xdg-shell` multi-surface window rendering for external Wayland clients.
- Add `android-apk` runtime bridge (Waydroid / binder integration) and `wasm` sandbox runner.
- Support ARM64 (`aarch64`) `.img` builds for mobile hardware alongside `x86_64`.
- Expand `Orange Store` remote package feeds and `wso.exe` system tray integration.

---

## Developer

- **Created & Developed by:** **Jojin John** ([@jojin1709](https://github.com/jojin1709))

---

## Credits and Acknowledgments

OrangeOS is built on the shoulders of remarkable open-source projects and communities:

- **[Rust](https://www.rust-lang.org/)** — Systems programming language & Cargo ecosystem.
- **[Slint](https://slint.dev/)** — Native, GPU-accelerated declarative UI toolkit for Rust.
- **[Smithay](https://github.com/Smithay/smithay)** — Rust Wayland compositor library (`DRM/KMS`, `libinput`, `winit`).
- **[Alpine Linux](https://alpinelinux.org/)** & **[OpenRC](https://github.com/OpenRC/openrc)** — Lightweight musl Linux base, kernel (`linux-lts`), and init system.
- **[seatd](https://git.sr.ht/~kennylevinsen/seatd)**, **[Mesa](https://www.mesa3d.org/)**, **[libinput](https://www.freedesktop.org/wiki/Software/libinput/)**, & **[GRUB](https://www.gnu.org/software/grub/)** — Linux session management, graphics, input, and bootloader plumbing.
- **[QEMU](https://www.qemu.org/)** — Open-source machine emulator and virtualizer (`virtio-gpu`) for local `.iso` testing.
- **[Microsoft WSL2 / WSLg](https://learn.microsoft.com/en-us/windows/wsl/)** — Inspiration and Linux-on-Windows runtime bridge for WSO.
- Core Rust crates: **[clap](https://github.com/clap-rs/clap)**, **[serde](https://serde.rs/)**, **[toml](https://github.com/toml-rs/toml)**, and **[zip](https://github.com/zip-rs/zip)**.

---

## License

OrangeOS (`orangeos-system`) is licensed under the **[GNU General Public License v3.0 only (`GPL-3.0-only`)](LICENSE)** — Copyright © 2026 **Jojin John**. See [NOTICE](NOTICE), [THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES), and [TRADEMARKS.md](TRADEMARKS.md) for attribution, third-party notices, and brand usage terms.

> **Prior Releases:** Releases made before this relicensing (`v0.1.0` through `v0.2.0`) remain licensed under the MIT License as originally published.

Third-party Rust crates, Alpine Linux packages, and upstream tools retain their respective open-source licenses.
