mod store;

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use slint::{Model, ModelRc, VecModel};
use store::OrangeStore;

slint::include_modules!();

fn to_store_model(store: &OrangeStore) -> ModelRc<StoreItemData> {
    let items: Vec<StoreItemData> = store
        .apps
        .iter()
        .map(|app| StoreItemData {
            id: app.manifest.package_id.as_str().into(),
            name: app.manifest.name.as_str().into(),
            subtitle: app.subtitle.into(),
            kind: app.manifest.runtime.label().into(),
            version: app.manifest.version.as_str().into(),
            installed: app.installed,
        })
        .collect();
    ModelRc::new(VecModel::from(items))
}

fn to_installed_model(store: &OrangeStore, registry_root: &Path) -> ModelRc<InstalledAppData> {
    let items: Vec<InstalledAppData> = store
        .installed_registry_apps(registry_root)
        .into_iter()
        .map(|m| {
            let glyph = m
                .name
                .chars()
                .next()
                .unwrap_or('A')
                .to_uppercase()
                .to_string();
            InstalledAppData {
                package_id: m.package_id.into(),
                name: m.name.into(),
                glyph: glyph.into(),
                runtime: m.runtime.label().into(),
            }
        })
        .collect();
    ModelRc::new(VecModel::from(items))
}

fn create_shell_with_fallback() -> Result<OrangeShellWindow, slint::PlatformError> {
    match OrangeShellWindow::new() {
        Ok(ui) => Ok(ui),
        Err(first_err) => {
            // Automatic software renderer fallback if 3D hardware acceleration is unavailable
            // (e.g. QEMU/VMware/VirtualBox without virtio-gpu/3D accel).
            eprintln!("[orange-shell] GPU backend init failed ({first_err}); retrying with software renderer...");
            unsafe {
                std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1");
                #[cfg(target_os = "linux")]
                {
                    if std::env::var_os("WAYLAND_DISPLAY").is_none()
                        && std::env::var_os("DISPLAY").is_none()
                    {
                        std::env::set_var("SLINT_BACKEND", "linuxkms-software");
                    } else {
                        std::env::set_var("SLINT_BACKEND", "winit-software");
                    }
                }
                #[cfg(not(target_os = "linux"))]
                std::env::set_var("SLINT_BACKEND", "winit-software");
            }
            OrangeShellWindow::new()
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = create_shell_with_fallback()?;
    if std::env::var_os("ORANGEOS_FULLSCREEN").is_some()
        || std::env::args().any(|a| a == "--fullscreen")
    {
        ui.window().set_fullscreen(true);
    }
    let registry_dir = opa_packager::app_registry_dir();
    let store = Rc::new(RefCell::new(OrangeStore::load_from_registry(&registry_dir)));

    ui.set_store_items(to_store_model(&store.borrow()));
    ui.set_installed_apps(to_installed_model(&store.borrow(), &registry_dir));

    // Handle Orange Store Get / Open callbacks
    let ui_weak = ui.as_weak();
    let store_ref = Rc::clone(&store);
    let reg_clone = registry_dir.clone();
    ui.on_store_action(move |id| {
        let mut s = store_ref.borrow_mut();
        match s.install_or_launch(id.as_str(), &reg_clone) {
            Ok(action) => {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_store_items(to_store_model(&s));
                    ui.set_installed_apps(to_installed_model(&s, &reg_clone));
                    if action == "Launched" && id.as_str() == "com.orangeos.notes" {
                        ui.set_active_app("notes".into());
                    } else {
                        ui.set_status_toast(format!("{action}: {id}").into());
                    }
                }
            }
            Err(err) => {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_status_toast(format!("Store error: {err}").into());
                }
            }
        }
    });

    // Handle adding a note in Citrus Notes
    let ui_weak = ui.as_weak();
    ui.on_add_note(move |text| {
        if let Some(ui) = ui_weak.upgrade() {
            let model = ui.get_notes();
            let mut items: Vec<slint::SharedString> = model.iter().collect();
            items.insert(0, text);
            ui.set_notes(ModelRc::new(VecModel::from(items)));
        }
    });

    // Handle launching installed .opa apps from Home Screen / Dock
    let ui_weak = ui.as_weak();
    let store_ref = Rc::clone(&store);
    let reg_clone = registry_dir.clone();
    ui.on_launch_compositor_app(move |pkg_id| {
        if let Some(ui) = ui_weak.upgrade() {
            let s = store_ref.borrow();
            let installed = s
                .installed_registry_apps(&reg_clone)
                .into_iter()
                .any(|m| m.package_id == pkg_id.as_str());

            if pkg_id.as_str() == "com.orangeos.notes" && installed {
                ui.set_active_app("notes".into());
            } else if installed {
                ui.set_status_toast(format!("Launching {pkg_id} via orange-compositor...").into());
            } else {
                ui.set_active_app("store".into());
                ui.set_status_toast(format!("Tap Get to install {pkg_id}").into());
            }
        }
    });

    ui.run()
}
