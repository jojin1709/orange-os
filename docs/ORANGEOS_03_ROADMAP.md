# OrangeOS 0.3.0 Roadmap — Audit & Security

**Audit Date:** 2026-12-13  
**Baseline Commit:** `330e543` (`Cargo.toml` workspace version `0.2.0`)

---

## 1. Current Workspace Status

### What Works
- **`opa-packager`**: `.opa` ZIP creation (`pack_opa`), manifest parsing (`inspect_opa`), registry installation (`install_opa_to`, `install_manifest_to`), and listing (`list_installed_apps_in`).
- **`orange-shell`**: Adaptive Slint UI (Compact / Medium / Desktop), multi-window `WindowManager` (drag, resize, snap left/right, minimize, maximize, `W1`/`W2` workspaces), live Windows/Linux clock (`GetLocalTime` / `GetTimeFormatEx`), Win32 `GlobalMemoryStatusEx` & `GetDiskFreeSpaceExW`, Files browser + preview, Citrus Notes, Terminal, Monitor, and 9-category Settings.
- **`orange-compositor`**: Linux DRM/KMS + `seatd` session launcher with `linuxkms-software` fallback and unit-tested compositor state.
- **`wso-cli`**: Windows Subsystem for OrangeOS CLI (`setup`, `shell`, `run`, `install`, `vm`, `vphone`) with non-native runtime launch blocking.

### What Is Incomplete
- **Android `.apk` and WebAssembly runtimes:** Cataloged in Orange Store and `.opa` manifest schema, but runtimes are not implemented (launches are blocked and labeled `"Coming soon"`).
- **External Wayland client surface embedding:** `orange-compositor` launches `orange-shell` full-screen; multi-client `xdg-shell` surface embedding inside `orange-shell` is future work.
- **ARM64 (`.img`) builds:** Currently `x86_64` ISO and WSL2 tarball only.

### What Is Simulated (Host-Scoped on Windows)
- **Control Center / Settings toggles:** Wi-Fi, Bluetooth, and Volume are *Shell Preview* UI state on Windows and do not alter Windows OS hardware/drivers. Brightness applies a viewport dimmer overlay inside `orange-shell`.
- **Mobile Weather widget:** Static preview card (`24°C · Clear`) labeled `Weather (Preview)`.

---

## 2. Security & Reliability Findings (Ordered by Risk)

### Critical / High Risk
1. **Zip Slip Symlinks & Unbounded Extraction (Zip Bomb) in `.opa` Install (`crates/opa-packager/src/lib.rs`)**
   - `install_opa_to` does not reject symlink entries (`unix_mode & 0o170000 == 0o120000`) and calls `std::io::copy` without any extracted byte limit.
   - `inspect_opa` reads `manifest.toml` unbounded into memory.
   - `entrypoint` is never validated (allows `../`, absolute paths, or drive prefixes).
   - `validate_package_id` allows `:` drive letters, whitespace, leading dots, and control characters.
2. **Unchecked Uninstall Path Deletion (`crates/orange-shell/src/store.rs`)**
   - `OrangeStore::uninstall` joins `package_id` directly to `registry_root` and calls `remove_dir_all` without validating `package_id`, checking symlinks, or verifying canonical containment inside `registry_root`.

### Medium Risk
3. **Synchronous Terminal Execution Freezes UI & Risks Orphaned Processes (`crates/orange-shell/src/system.rs`, `main.rs`)**
   - `run_terminal_command` blocks the Slint UI thread via `Command::output()` with no timeout or `child.kill()` cleanup.
4. **Unbounded File Read & Symlink Following in Files (`crates/orange-shell/src/system.rs`)**
   - `read_file_preview` calls `fs::read_to_string` on arbitrarily large files and does not detect binary NUL bytes or symlinks.
   - `list_directory_filtered` follows symlinks via `entry.metadata()`.
5. **Non-Atomic Saves & Silent Data Loss on Corrupt Notes/Settings (`crates/orange-shell/src/system.rs`)**
## 3. Unresolved Security & Architectural Items (Future Stages)
1. **No `.opa` Package Signing (High Risk):** `.opa` archives are plain ZIP files without cryptographic signatures or publisher verification; any local `.opa` file can be installed if it passes structural checks.
2. **Manifest Permissions Not Enforced at Runtime (High Risk):** `OpaManifest.permissions` (`storage`, `network`, `camera`, `filesystem`, etc.) is parsed and displayed in Orange Store, but launched apps are not sandboxed or restricted by capability permissions.
3. **Host-Scoped Preview Controls on Windows:** Wi-Fi, Bluetooth, and Volume remain *Shell Preview* controls on Windows.
4. **Unimplemented Runtimes:** `Android .apk` and `WebAssembly` runtimes remain `"Coming soon"` and are blocked on all launch paths.
