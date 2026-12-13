//! Orange Store package catalog backed by the local `.opa` app registry.

use std::path::Path;

use opa_packager::{install_manifest_to, list_installed_apps_in, OpaManifest, OpaRuntime};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreApp {
    pub manifest: OpaManifest,
    pub subtitle: &'static str,
    pub installed: bool,
}

#[derive(Debug)]
pub struct OrangeStore {
    pub apps: Vec<StoreApp>,
}

impl OrangeStore {
    pub fn load_from_registry(registry_root: &Path) -> Self {
        let installed_list = list_installed_apps_in(registry_root);
        let is_installed = |pkg_id: &str| installed_list.iter().any(|m| m.package_id == pkg_id);

        let catalog = vec![
            StoreApp {
                manifest: OpaManifest {
                    name: "Citrus Notes".to_string(),
                    package_id: "com.orangeos.notes".to_string(),
                    version: "1.2.0".to_string(),
                    runtime: OpaRuntime::Native,
                    entrypoint: "bin/citrus-notes".to_string(),
                    permissions: vec!["storage".to_string(), "keyboard".to_string()],
                },
                subtitle: "Native Slint notes & scratchpad",
                installed: is_installed("com.orangeos.notes"),
            },
            StoreApp {
                manifest: OpaManifest {
                    name: "Expo Dev Client".to_string(),
                    package_id: "dev.expo.client".to_string(),
                    version: "52.0.4".to_string(),
                    runtime: OpaRuntime::AndroidApk,
                    entrypoint: "bin/expo-client.apk".to_string(),
                    permissions: vec!["network".to_string(), "camera".to_string()],
                },
                subtitle: "React Native .apk runtime container",
                installed: is_installed("dev.expo.client"),
            },
            StoreApp {
                manifest: OpaManifest {
                    name: "Orange Terminal".to_string(),
                    package_id: "com.orangeos.terminal".to_string(),
                    version: "0.4.1".to_string(),
                    runtime: OpaRuntime::Native,
                    entrypoint: "bin/orange-term".to_string(),
                    permissions: vec!["pty".to_string(), "filesystem".to_string()],
                },
                subtitle: "GPU-accelerated Wayland PTY shell",
                installed: is_installed("com.orangeos.terminal"),
            },
            StoreApp {
                manifest: OpaManifest {
                    name: "Wasm Sandbox".to_string(),
                    package_id: "com.orangeos.wasmsandbox".to_string(),
                    version: "0.9.0".to_string(),
                    runtime: OpaRuntime::Wasm,
                    entrypoint: "bin/sandbox.wasm".to_string(),
                    permissions: vec!["compute".to_string()],
                },
                subtitle: "Portable WebAssembly app runner",
                installed: is_installed("com.orangeos.wasmsandbox"),
            },
        ];

        Self { apps: catalog }
    }

    pub fn install_or_launch(
        &mut self,
        package_id: &str,
        registry_root: &Path,
    ) -> Result<&'static str, String> {
        let app = self
            .apps
            .iter_mut()
            .find(|a| a.manifest.package_id == package_id)
            .ok_or_else(|| format!("unknown package '{package_id}'"))?;

        if app.installed {
            if app.manifest.runtime != OpaRuntime::Native {
                return Ok("Coming soon");
            }
            Ok("Launched")
        } else {
            install_manifest_to(&app.manifest, registry_root)?;
            app.installed = true;
            Ok("Installed")
        }
    }

    pub fn uninstall(&mut self, package_id: &str, registry_root: &Path) -> Result<(), String> {
        opa_packager::validate_package_id(package_id)?;
        let app = self
            .apps
            .iter_mut()
            .find(|a| a.manifest.package_id == package_id)
            .ok_or_else(|| format!("unknown package '{package_id}'"))?;
        let pkg_dir = registry_root.join(package_id);
        if let Ok(meta) = std::fs::symlink_metadata(&pkg_dir) {
            if meta.file_type().is_symlink() {
                return Err("refusing to delete symlinked app directory".to_string());
            }
            let canon_root = std::fs::canonicalize(registry_root)
                .map_err(|e| format!("canonicalize registry root: {e}"))?;
            let canon_pkg =
                std::fs::canonicalize(&pkg_dir).map_err(|e| format!("canonicalize pkg: {e}"))?;
            if !canon_pkg.starts_with(&canon_root) || canon_pkg == canon_root {
                return Err("refusing to delete outside app registry".to_string());
            }
            std::fs::remove_dir_all(&canon_pkg)
                .map_err(|e| format!("failed to remove {}: {e}", canon_pkg.display()))?;
        }
        app.installed = false;
        Ok(())
    }

    pub fn installed_registry_apps(&self, registry_root: &Path) -> Vec<OpaManifest> {
        list_installed_apps_in(registry_root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn temp_registry(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("orangeos_store_test_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn store_get_persists_manifest_across_restarts() {
        let reg = temp_registry("persist");
        let mut store = OrangeStore::load_from_registry(&reg);
        assert!(!store.apps[0].installed);

        let res = store.install_or_launch("com.orangeos.notes", &reg).unwrap();
        assert_eq!(res, "Installed");
        assert!(reg
            .join("com.orangeos.notes")
            .join("manifest.toml")
            .exists());

        // Simulate app restart
        let reloaded = OrangeStore::load_from_registry(&reg);
        assert!(reloaded.apps[0].installed);
        let installed = reloaded.installed_registry_apps(&reg);
        assert_eq!(installed.len(), 1);
        assert_eq!(installed[0].package_id, "com.orangeos.notes");

        let _ = fs::remove_dir_all(&reg);
    }

    #[test]
    fn non_native_runtimes_return_coming_soon_on_launch() {
        let reg = temp_registry("coming_soon");
        let mut store = OrangeStore::load_from_registry(&reg);
        assert_eq!(
            store.install_or_launch("dev.expo.client", &reg).unwrap(),
            "Installed"
        );
        assert_eq!(
            store.install_or_launch("dev.expo.client", &reg).unwrap(),
            "Coming soon"
        );
        assert_eq!(
            store
                .install_or_launch("com.orangeos.wasmsandbox", &reg)
                .unwrap(),
            "Installed"
        );
        assert_eq!(
            store
                .install_or_launch("com.orangeos.wasmsandbox", &reg)
                .unwrap(),
            "Coming soon"
        );
        let _ = fs::remove_dir_all(&reg);
    }

    #[test]
    fn uninstall_never_deletes_outside_registry_root() {
        let root = temp_registry("uninstall_guard");
        let reg = root.join("apps");
        let outside = root.join("outside_secret");
        fs::create_dir_all(&reg).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("keep.txt"), b"important").unwrap();

        let mut store = OrangeStore::load_from_registry(&reg);
        assert!(store.uninstall("../outside_secret", &reg).is_err());
        assert!(store.uninstall("", &reg).is_err());
        assert!(store.uninstall(".", &reg).is_err());
        assert!(outside.join("keep.txt").exists());
        assert!(reg.exists());

        let _ = fs::remove_dir_all(&root);
    }
}
