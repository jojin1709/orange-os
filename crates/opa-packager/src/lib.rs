//! Orange Package Archive (`.opa`) manifest, packager, inspector, and installer.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpaRuntime {
    Native,
    AndroidApk,
    Wasm,
}

impl OpaRuntime {
    pub fn label(self) -> &'static str {
        match self {
            OpaRuntime::Native => "Native Rust",
            OpaRuntime::AndroidApk => "Android .apk",
            OpaRuntime::Wasm => "WebAssembly",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpaManifest {
    pub name: String,
    pub package_id: String,
    pub version: String,
    pub runtime: OpaRuntime,
    pub entrypoint: String,
    #[serde(default)]
    pub permissions: Vec<String>,
}

/// Returns the local OrangeOS app registry directory:
/// - Windows: `%LOCALAPPDATA%\OrangeOS\apps`
/// - Linux/macOS: `~/.local/share/orangeos/apps`
pub fn app_registry_dir() -> PathBuf {
    if let Some(override_dir) = std::env::var_os("ORANGEOS_APPS_DIR") {
        return PathBuf::from(override_dir);
    }

    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("OrangeOS").join("apps")
    }

    #[cfg(not(target_os = "windows"))]
    {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        home.join(".local")
            .join("share")
            .join("orangeos")
            .join("apps")
    }
}

fn validate_package_id(package_id: &str) -> Result<(), String> {
    if package_id.is_empty()
        || package_id.contains("..")
        || package_id.contains('/')
        || package_id.contains('\\')
    {
        return Err(format!("invalid package_id '{package_id}'"));
    }
    Ok(())
}

/// Packs `source_dir` (containing `manifest.toml`, optional `icon.png`, and `bin/`) into `output_opa`.
pub fn pack_opa(source_dir: &Path, output_opa: &Path) -> Result<OpaManifest, String> {
    let manifest_path = source_dir.join("manifest.toml");
    let manifest_src = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("failed to read {}: {e}", manifest_path.display()))?;
    let manifest: OpaManifest =
        toml::from_str(&manifest_src).map_err(|e| format!("invalid manifest.toml: {e}"))?;
    validate_package_id(&manifest.package_id)?;

    if let Some(parent) = output_opa.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| format!("create output dir: {e}"))?;
    }

    let file =
        File::create(output_opa).map_err(|e| format!("create {}: {e}", output_opa.display()))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    add_dir_recursive(source_dir, source_dir, &mut zip, options)?;
    zip.finish().map_err(|e| format!("finalize zip: {e}"))?;

    Ok(manifest)
}

fn add_dir_recursive(
    root: &Path,
    current: &Path,
    zip: &mut ZipWriter<File>,
    options: SimpleFileOptions,
) -> Result<(), String> {
    let entries =
        fs::read_dir(current).map_err(|e| format!("read dir {}: {e}", current.display()))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("dir entry: {e}"))?;
        let path = entry.path();
        let rel = path
            .strip_prefix(root)
            .map_err(|e| format!("strip prefix: {e}"))?;
        let rel_str = rel.to_string_lossy().replace('\\', "/");

        if path.is_dir() {
            zip.add_directory(format!("{rel_str}/"), options)
                .map_err(|e| format!("zip dir {rel_str}: {e}"))?;
            add_dir_recursive(root, &path, zip, options)?;
        } else {
            zip.start_file(&rel_str, options)
                .map_err(|e| format!("zip file {rel_str}: {e}"))?;
            let bytes = fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
            zip.write_all(&bytes)
                .map_err(|e| format!("write {rel_str}: {e}"))?;
        }
    }
    Ok(())
}

/// Reads and parses `manifest.toml` from an `.opa` archive without installing it.
pub fn inspect_opa(opa_path: &Path) -> Result<OpaManifest, String> {
    let file = File::open(opa_path).map_err(|e| format!("open {}: {e}", opa_path.display()))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("invalid .opa archive: {e}"))?;
    let mut entry = archive
        .by_name("manifest.toml")
        .map_err(|_| "archive missing manifest.toml".to_string())?;
    let mut buf = String::new();
    entry
        .read_to_string(&mut buf)
        .map_err(|e| format!("read manifest.toml: {e}"))?;
    let manifest: OpaManifest =
        toml::from_str(&buf).map_err(|e| format!("invalid manifest.toml: {e}"))?;
    validate_package_id(&manifest.package_id)?;
    Ok(manifest)
}

/// Installs an `.opa` archive into the default local OrangeOS app registry.
pub fn install_opa(opa_path: &Path) -> Result<(OpaManifest, PathBuf), String> {
    install_opa_to(opa_path, &app_registry_dir())
}

/// Installs an `.opa` archive into `registry_root/<package_id>/`.
pub fn install_opa_to(
    opa_path: &Path,
    registry_root: &Path,
) -> Result<(OpaManifest, PathBuf), String> {
    let manifest = inspect_opa(opa_path)?;
    let target_dir = registry_root.join(&manifest.package_id);
    if target_dir.exists() {
        let _ = fs::remove_dir_all(&target_dir);
    }
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("create install dir {}: {e}", target_dir.display()))?;

    let file = File::open(opa_path).map_err(|e| format!("open {}: {e}", opa_path.display()))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("invalid .opa archive: {e}"))?;

    for idx in 0..archive.len() {
        let mut entry = archive
            .by_index(idx)
            .map_err(|e| format!("zip entry {idx}: {e}"))?;
        let Some(rel_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            return Err("unsafe path in .opa archive".to_string());
        };
        if rel_path.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
            return Err("unsafe path traversal in .opa archive".to_string());
        }

        let out_path = target_dir.join(&rel_path);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("mkdir {}: {e}", out_path.display()))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
            }
            let mut out_file = File::create(&out_path)
                .map_err(|e| format!("create {}: {e}", out_path.display()))?;
            std::io::copy(&mut entry, &mut out_file)
                .map_err(|e| format!("extract {}: {e}", out_path.display()))?;
        }
    }

    Ok((manifest, target_dir))
}

/// Registers a manifest directly into `registry_root/<package_id>/manifest.toml`
/// (used by the built-in Orange Store when installing store packages).
pub fn install_manifest_to(
    manifest: &OpaManifest,
    registry_root: &Path,
) -> Result<PathBuf, String> {
    validate_package_id(&manifest.package_id)?;
    let target_dir = registry_root.join(&manifest.package_id);
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("create install dir {}: {e}", target_dir.display()))?;
    let toml_text = toml::to_string_pretty(manifest).map_err(|e| format!("serialize toml: {e}"))?;
    let manifest_path = target_dir.join("manifest.toml");
    fs::write(&manifest_path, toml_text)
        .map_err(|e| format!("write {}: {e}", manifest_path.display()))?;
    Ok(target_dir)
}

/// Lists all installed `.opa` manifests from the default local OrangeOS app registry.
pub fn list_installed_apps() -> Vec<OpaManifest> {
    list_installed_apps_in(&app_registry_dir())
}

/// Lists all installed `.opa` manifests from `registry_root`.
pub fn list_installed_apps_in(registry_root: &Path) -> Vec<OpaManifest> {
    let Ok(entries) = fs::read_dir(registry_root) else {
        return Vec::new();
    };
    let mut apps = Vec::new();
    for entry in entries.flatten() {
        let manifest_path = entry.path().join("manifest.toml");
        if let Ok(content) = fs::read_to_string(&manifest_path) {
            if let Ok(manifest) = toml::from_str::<OpaManifest>(&content) {
                apps.push(manifest);
            }
        }
    }
    apps.sort_by(|a, b| a.name.cmp(&b.name));
    apps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let pid = std::process::id();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("orangeos_opa_test_{label}_{pid}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn pack_inspect_and_install_sample_opa() {
        let root = unique_temp_dir("pack_install");
        let src_dir = root.join("sample_app");
        let bin_dir = src_dir.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();

        let manifest_toml = r#"
name = "Citrus Notes"
package_id = "com.orangeos.notes"
version = "1.2.0"
runtime = "native"
entrypoint = "bin/citrus-notes"
permissions = ["storage", "keyboard"]
"#;
        fs::write(src_dir.join("manifest.toml"), manifest_toml).unwrap();
        fs::write(src_dir.join("icon.png"), b"PNG_PLACEHOLDER").unwrap();
        fs::write(bin_dir.join("citrus-notes"), b"ELF_OR_PE_PLACEHOLDER").unwrap();

        let opa_path = root.join("citrus-notes.opa");
        let packed = pack_opa(&src_dir, &opa_path).unwrap();
        assert_eq!(packed.package_id, "com.orangeos.notes");
        assert_eq!(packed.runtime, OpaRuntime::Native);
        assert!(opa_path.exists());

        let inspected = inspect_opa(&opa_path).unwrap();
        assert_eq!(inspected, packed);

        let registry = root.join("registry");
        let (installed, install_dir) = install_opa_to(&opa_path, &registry).unwrap();
        assert_eq!(installed.name, "Citrus Notes");
        assert!(install_dir.join("manifest.toml").exists());
        assert!(install_dir.join("icon.png").exists());
        assert!(install_dir.join("bin").join("citrus-notes").exists());

        let list = list_installed_apps_in(&registry);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].package_id, "com.orangeos.notes");

        let _ = fs::remove_dir_all(&root);
    }
}
