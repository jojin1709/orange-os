mod store;
mod system;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use slint::{Model, ModelRc, VecModel};
use store::OrangeStore;

slint::include_modules!();

#[derive(Clone, Debug)]
struct ManagedWindow {
    id: &'static str,
    title: &'static str,
    icon_kind: &'static str,
    minimized: bool,
    maximized: bool,
    default_x: f32,
    default_y: f32,
    default_w: f32,
    default_h: f32,
}

#[derive(Default)]
struct WindowManager {
    /// Ordered bottom-to-top (last non-minimized window is focused on top).
    stack: Vec<ManagedWindow>,
    /// Stable creation order for the bottom taskbar.
    taskbar_order: Vec<&'static str>,
}

impl WindowManager {
    fn spec_for(id: &str) -> Option<ManagedWindow> {
        match id {
            "store" => Some(ManagedWindow {
                id: "store",
                title: "Orange Store",
                icon_kind: "store",
                minimized: false,
                maximized: false,
                default_x: 240.0,
                default_y: 28.0,
                default_w: 680.0,
                default_h: 520.0,
            }),
            "settings" => Some(ManagedWindow {
                id: "settings",
                title: "Settings",
                icon_kind: "settings",
                minimized: false,
                maximized: false,
                default_x: 268.0,
                default_y: 48.0,
                default_w: 720.0,
                default_h: 490.0,
            }),
            "notes" => Some(ManagedWindow {
                id: "notes",
                title: "Citrus Notes",
                icon_kind: "notes",
                minimized: false,
                maximized: false,
                default_x: 296.0,
                default_y: 68.0,
                default_w: 640.0,
                default_h: 480.0,
            }),
            "files" => Some(ManagedWindow {
                id: "files",
                title: "Files",
                icon_kind: "files",
                minimized: false,
                maximized: false,
                default_x: 220.0,
                default_y: 36.0,
                default_w: 700.0,
                default_h: 510.0,
            }),
            "monitor" => Some(ManagedWindow {
                id: "monitor",
                title: "System Monitor",
                icon_kind: "monitor",
                minimized: false,
                maximized: false,
                default_x: 320.0,
                default_y: 80.0,
                default_w: 580.0,
                default_h: 440.0,
            }),
            "terminal" => Some(ManagedWindow {
                id: "terminal",
                title: "Terminal",
                icon_kind: "terminal",
                minimized: false,
                maximized: false,
                default_x: 344.0,
                default_y: 96.0,
                default_w: 680.0,
                default_h: 460.0,
            }),
            _ => None,
        }
    }

    fn focused_id(&self) -> Option<&'static str> {
        self.stack
            .iter()
            .rev()
            .find(|w| !w.minimized)
            .map(|w| w.id)
    }

    fn open(&mut self, id: &str) {
        if let Some(pos) = self.stack.iter().position(|w| w.id == id) {
            let mut w = self.stack.remove(pos);
            w.minimized = false;
            self.stack.push(w);
        } else if let Some(w) = Self::spec_for(id) {
            self.taskbar_order.push(w.id);
            self.stack.push(w);
        }
    }

    fn focus(&mut self, id: &str) {
        if let Some(pos) = self.stack.iter().position(|w| w.id == id) {
            let mut w = self.stack.remove(pos);
            w.minimized = false;
            self.stack.push(w);
        }
    }

    fn minimize(&mut self, id: &str) {
        if let Some(w) = self.stack.iter_mut().find(|w| w.id == id) {
            w.minimized = true;
        }
    }

    fn toggle_maximize(&mut self, id: &str) {
        if let Some(w) = self.stack.iter_mut().find(|w| w.id == id) {
            w.maximized = !w.maximized;
            w.minimized = false;
        }
        self.focus(id);
    }

    fn close(&mut self, id: &str) {
        self.stack.retain(|w| w.id != id);
        self.taskbar_order.retain(|tid| *tid != id);
    }

    fn taskbar_click(&mut self, id: &str) {
        let is_top = self.focused_id() == Some(id);
        if is_top {
            self.minimize(id);
        } else {
            self.focus(id);
        }
    }

    fn to_item(w: &ManagedWindow, focused: Option<&'static str>) -> WindowItemData {
        WindowItemData {
            id: w.id.into(),
            title: w.title.into(),
            icon_kind: w.icon_kind.into(),
            minimized: w.minimized,
            maximized: w.maximized,
            focused: focused == Some(w.id),
            default_x: w.default_x,
            default_y: w.default_y,
            default_w: w.default_w,
            default_h: w.default_h,
        }
    }

    fn sync_ui(&self, ui: &OrangeShellWindow) {
        let focused = self.focused_id();
        let open_items: Vec<WindowItemData> = self
            .stack
            .iter()
            .map(|w| Self::to_item(w, focused))
            .collect();
        let taskbar_items: Vec<WindowItemData> = self
            .taskbar_order
            .iter()
            .filter_map(|id| self.stack.iter().find(|w| w.id == *id))
            .map(|w| Self::to_item(w, focused))
            .collect();
        ui.set_open_windows(ModelRc::new(VecModel::from(open_items)));
        ui.set_taskbar_windows(ModelRc::new(VecModel::from(taskbar_items)));
    }
}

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

fn push_notification(ui: &OrangeShellWindow, message: impl Into<String>) {
    let mut items: Vec<slint::SharedString> = ui.get_notifications().iter().collect();
    items.insert(0, message.into().into());
    if items.len() > 20 {
        items.truncate(20);
    }
    ui.set_notifications(ModelRc::new(VecModel::from(items)));
}

fn create_shell_with_fallback() -> Result<OrangeShellWindow, slint::PlatformError> {
    match OrangeShellWindow::new() {
        Ok(ui) => Ok(ui),
        Err(first_err) => {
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
    let wm = Rc::new(RefCell::new(WindowManager::default()));

    ui.set_store_items(to_store_model(&store.borrow()));
    ui.set_installed_apps(to_installed_model(&store.borrow(), &registry_dir));
    push_notification(&ui, "OrangeOS 1.0 desktop session started");

    let data_dir = system::orangeos_data_dir();
    let initial_notes: Vec<slint::SharedString> = system::load_notes(&data_dir)
        .into_iter()
        .map(Into::into)
        .collect();
    ui.set_notes(ModelRc::new(VecModel::from(initial_notes)));

    let apply_snapshot = |ui: &OrangeShellWindow| {
        let snap = system::read_system_snapshot();
        ui.set_sys_os(snap.os_name.into());
        ui.set_sys_arch(snap.arch.into());
        ui.set_sys_hostname(snap.hostname.into());
        ui.set_sys_cpu(format!("{} cores", snap.cpu_cores).into());
        ui.set_sys_memory(snap.memory_summary.into());
        ui.set_sys_backend(snap.backend_label.into());
    };
    apply_snapshot(&ui);

    let load_dir_into_ui = |ui: &OrangeShellWindow, dir: &Path| {
        ui.set_files_path(dir.to_string_lossy().to_string().into());
        match system::list_directory(dir) {
            Ok(entries) => {
                let model: Vec<FileItemData> = entries
                    .into_iter()
                    .map(|e| FileItemData {
                        name: e.name.into(),
                        is_dir: e.is_dir,
                        size_label: e.size_label.into(),
                        full_path: e.full_path.into(),
                    })
                    .collect();
                ui.set_file_entries(ModelRc::new(VecModel::from(model)));
            }
            Err(err) => push_notification(ui, err),
        }
    };

    let current_files_dir = Rc::new(RefCell::new(system::user_home_dir()));
    load_dir_into_ui(&ui, &current_files_dir.borrow());

    let terminal_cwd = Rc::new(RefCell::new(system::user_home_dir()));
    ui.set_terminal_cwd(terminal_cwd.borrow().to_string_lossy().to_string().into());

    // Window Manager callbacks
    {
        let ui_weak = ui.as_weak();
        let wm_ref = Rc::clone(&wm);
        ui.on_win_open(move |id| {
            let mut m = wm_ref.borrow_mut();
            m.open(id.as_str());
            if let Some(ui) = ui_weak.upgrade() {
                m.sync_ui(&ui);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let wm_ref = Rc::clone(&wm);
        ui.on_win_focus(move |id| {
            let mut m = wm_ref.borrow_mut();
            m.focus(id.as_str());
            if let Some(ui) = ui_weak.upgrade() {
                m.sync_ui(&ui);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let wm_ref = Rc::clone(&wm);
        ui.on_win_minimize(move |id| {
            let mut m = wm_ref.borrow_mut();
            m.minimize(id.as_str());
            if let Some(ui) = ui_weak.upgrade() {
                m.sync_ui(&ui);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let wm_ref = Rc::clone(&wm);
        ui.on_win_maximize(move |id| {
            let mut m = wm_ref.borrow_mut();
            m.toggle_maximize(id.as_str());
            if let Some(ui) = ui_weak.upgrade() {
                m.sync_ui(&ui);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let wm_ref = Rc::clone(&wm);
        ui.on_win_close(move |id| {
            let mut m = wm_ref.borrow_mut();
            m.close(id.as_str());
            if let Some(ui) = ui_weak.upgrade() {
                m.sync_ui(&ui);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let wm_ref = Rc::clone(&wm);
        ui.on_win_taskbar_click(move |id| {
            let mut m = wm_ref.borrow_mut();
            m.taskbar_click(id.as_str());
            if let Some(ui) = ui_weak.upgrade() {
                m.sync_ui(&ui);
            }
        });
    }

    // Handle Orange Store Get / Open callbacks
    let ui_weak = ui.as_weak();
    let store_ref = Rc::clone(&store);
    let reg_clone = registry_dir.clone();
    let wm_ref = Rc::clone(&wm);
    ui.on_store_action(move |id| {
        let mut s = store_ref.borrow_mut();
        match s.install_or_launch(id.as_str(), &reg_clone) {
            Ok(action) => {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_store_items(to_store_model(&s));
                    ui.set_installed_apps(to_installed_model(&s, &reg_clone));
                    if action == "Launched" && id.as_str() == "com.orangeos.notes" {
                        let mut m = wm_ref.borrow_mut();
                        m.open("notes");
                        m.sync_ui(&ui);
                    } else {
                        push_notification(&ui, format!("{action}: {id}"));
                    }
                }
            }
            Err(err) => {
                if let Some(ui) = ui_weak.upgrade() {
                    push_notification(&ui, format!("Store error: {err}"));
                }
            }
        }
    });

    // Citrus Notes persistence callbacks
    let ui_weak = ui.as_weak();
    let notes_dir = data_dir.clone();
    ui.on_add_note(move |text| {
        if let Some(ui) = ui_weak.upgrade() {
            let mut items: Vec<slint::SharedString> = ui.get_notes().iter().collect();
            items.insert(0, text);
            let plain: Vec<String> = items.iter().map(|s| s.to_string()).collect();
            system::save_notes(&notes_dir, &plain);
            ui.set_notes(ModelRc::new(VecModel::from(items)));
        }
    });

    let ui_weak = ui.as_weak();
    let notes_dir = data_dir;
    ui.on_delete_note(move |idx| {
        if let Some(ui) = ui_weak.upgrade() {
            let mut items: Vec<slint::SharedString> = ui.get_notes().iter().collect();
            let i = idx as usize;
            if i < items.len() {
                items.remove(i);
                let plain: Vec<String> = items.iter().map(|s| s.to_string()).collect();
                system::save_notes(&notes_dir, &plain);
                ui.set_notes(ModelRc::new(VecModel::from(items)));
            }
        }
    });

    // Files navigation callbacks
    let ui_weak = ui.as_weak();
    let files_dir_ref = Rc::clone(&current_files_dir);
    ui.on_files_open(move |path_str| {
        let next = PathBuf::from(path_str.as_str());
        if next.is_dir() {
            *files_dir_ref.borrow_mut() = next.clone();
            if let Some(ui) = ui_weak.upgrade() {
                load_dir_into_ui(&ui, &next);
            }
        }
    });

    let ui_weak = ui.as_weak();
    let files_dir_ref = Rc::clone(&current_files_dir);
    ui.on_files_up(move || {
        let parent = files_dir_ref.borrow().parent().map(Path::to_path_buf);
        if let Some(p) = parent {
            *files_dir_ref.borrow_mut() = p.clone();
            if let Some(ui) = ui_weak.upgrade() {
                load_dir_into_ui(&ui, &p);
            }
        }
    });

    let ui_weak = ui.as_weak();
    let files_dir_ref = Rc::clone(&current_files_dir);
    ui.on_files_home(move || {
        let home = system::user_home_dir();
        *files_dir_ref.borrow_mut() = home.clone();
        if let Some(ui) = ui_weak.upgrade() {
            load_dir_into_ui(&ui, &home);
        }
    });

    // Monitor refresh callback
    let ui_weak = ui.as_weak();
    ui.on_refresh_monitor(move || {
        if let Some(ui) = ui_weak.upgrade() {
            apply_snapshot(&ui);
        }
    });

    // Terminal callbacks
    let ui_weak = ui.as_weak();
    let cwd_ref = Rc::clone(&terminal_cwd);
    ui.on_terminal_run(move |cmd| {
        let (out, cleared) = system::run_terminal_command(&mut cwd_ref.borrow_mut(), cmd.as_str());
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_terminal_cwd(cwd_ref.borrow().to_string_lossy().to_string().into());
            if cleared {
                ui.set_terminal_output("".into());
            } else {
                let prev = ui.get_terminal_output().to_string();
                let next = if prev.is_empty() {
                    format!("$ {cmd}\n{out}")
                } else {
                    format!("{prev}\n\n$ {cmd}\n{out}")
                };
                ui.set_terminal_output(next.into());
            }
        }
    });

    let ui_weak = ui.as_weak();
    ui.on_terminal_clear(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_terminal_output("".into());
        }
    });

    // Notifications clear callback
    let ui_weak = ui.as_weak();
    ui.on_clear_notifications(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_notifications(ModelRc::new(VecModel::<slint::SharedString>::default()));
        }
    });

    // Handle launching installed .opa apps
    let ui_weak = ui.as_weak();
    let store_ref = Rc::clone(&store);
    let reg_clone = registry_dir.clone();
    let wm_ref = Rc::clone(&wm);
    ui.on_launch_compositor_app(move |pkg_id| {
        if let Some(ui) = ui_weak.upgrade() {
            let s = store_ref.borrow();
            let installed = s
                .installed_registry_apps(&reg_clone)
                .into_iter()
                .any(|m| m.package_id == pkg_id.as_str());

            if pkg_id.as_str() == "com.orangeos.notes" && installed {
                let mut m = wm_ref.borrow_mut();
                m.open("notes");
                m.sync_ui(&ui);
            } else if installed {
                push_notification(&ui, format!("Launched {pkg_id} via orange-compositor"));
            } else {
                let mut m = wm_ref.borrow_mut();
                m.open("store");
                m.sync_ui(&ui);
                push_notification(&ui, format!("Tap Get in Orange Store to install {pkg_id}"));
            }
        }
    });

    ui.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_manager_focus_minimize_and_close() {
        let mut wm = WindowManager::default();
        wm.open("files");
        wm.open("store");
        assert_eq!(wm.focused_id(), Some("store"));

        wm.focus("files");
        assert_eq!(wm.focused_id(), Some("files"));
        assert_eq!(wm.taskbar_order, vec!["files", "store"]);

        wm.taskbar_click("files");
        assert_eq!(wm.focused_id(), Some("store"));

        wm.close("store");
        assert_eq!(wm.taskbar_order, vec!["files"]);
    }
}
