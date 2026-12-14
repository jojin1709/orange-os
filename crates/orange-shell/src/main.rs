mod installer;
mod store;
mod system;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use slint::{Model, ModelRc, VecModel};
use store::OrangeStore;
use system::{NoteRecord, ShellSettings};

slint::include_modules!();

#[derive(Clone, Debug)]
struct ManagedWindow {
    id: &'static str,
    title: &'static str,
    icon_kind: &'static str,
    workspace: i32,
    minimized: bool,
    maximized: bool,
    win_x: f32,
    win_y: f32,
    default_w: f32,
    default_h: f32,
}

#[derive(Default)]
struct WindowManager {
    stack: Vec<ManagedWindow>,
    taskbar_order: Vec<&'static str>,
    active_workspace: i32,
}

impl WindowManager {
    fn new() -> Self {
        Self {
            stack: Vec::new(),
            taskbar_order: Vec::new(),
            active_workspace: 1,
        }
    }

    fn spec_for(id: &str, workspace: i32) -> Option<ManagedWindow> {
        match id {
            "store" => Some(ManagedWindow {
                id: "store",
                title: "Orange Store",
                icon_kind: "store",
                workspace,
                minimized: false,
                maximized: false,
                win_x: 210.0,
                win_y: 26.0,
                default_w: 700.0,
                default_h: 520.0,
            }),
            "settings" => Some(ManagedWindow {
                id: "settings",
                title: "Settings",
                icon_kind: "settings",
                workspace,
                minimized: false,
                maximized: false,
                win_x: 240.0,
                win_y: 44.0,
                default_w: 760.0,
                default_h: 510.0,
            }),
            "notes" => Some(ManagedWindow {
                id: "notes",
                title: "Citrus Notes",
                icon_kind: "notes",
                workspace,
                minimized: false,
                maximized: false,
                win_x: 270.0,
                win_y: 62.0,
                default_w: 660.0,
                default_h: 490.0,
            }),
            "files" => Some(ManagedWindow {
                id: "files",
                title: "Files",
                icon_kind: "files",
                workspace,
                minimized: false,
                maximized: false,
                win_x: 190.0,
                win_y: 34.0,
                default_w: 740.0,
                default_h: 515.0,
            }),
            "monitor" => Some(ManagedWindow {
                id: "monitor",
                title: "System Monitor",
                icon_kind: "monitor",
                workspace,
                minimized: false,
                maximized: false,
                win_x: 300.0,
                win_y: 78.0,
                default_w: 580.0,
                default_h: 440.0,
            }),
            "terminal" => Some(ManagedWindow {
                id: "terminal",
                title: "Terminal",
                icon_kind: "terminal",
                workspace,
                minimized: false,
                maximized: false,
                win_x: 324.0,
                win_y: 92.0,
                default_w: 690.0,
                default_h: 465.0,
            }),
            _ => None,
        }
    }

    fn focused_id(&self) -> Option<&'static str> {
        self.stack
            .iter()
            .rev()
            .find(|w| !w.minimized && w.workspace == self.active_workspace)
            .map(|w| w.id)
    }

    fn open(&mut self, id: &str) {
        if let Some(pos) = self.stack.iter().position(|w| w.id == id) {
            let mut w = self.stack.remove(pos);
            w.workspace = self.active_workspace;
            w.minimized = false;
            self.stack.push(w);
        } else if let Some(w) = Self::spec_for(id, self.active_workspace) {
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

    fn move_window(&mut self, id: &str, x: f32, y: f32) {
        if let Some(w) = self.stack.iter_mut().find(|w| w.id == id) {
            w.win_x = x;
            w.win_y = y;
        }
    }

    fn resize_window(&mut self, id: &str, w: f32, h: f32) {
        if let Some(win) = self.stack.iter_mut().find(|win| win.id == id) {
            win.default_w = w.max(380.0);
            win.default_h = h.max(320.0);
        }
    }

    fn snap_left(&mut self, id: &str, ws_w: f32, ws_h: f32) {
        if let Some(win) = self.stack.iter_mut().find(|win| win.id == id) {
            win.maximized = false;
            win.minimized = false;
            win.win_x = 8.0;
            win.win_y = 8.0;
            win.default_w = (ws_w / 2.0 - 12.0).max(360.0);
            win.default_h = (ws_h - 16.0).max(320.0);
        }
        self.focus(id);
    }

    fn snap_right(&mut self, id: &str, ws_w: f32, ws_h: f32) {
        if let Some(win) = self.stack.iter_mut().find(|win| win.id == id) {
            let half = (ws_w / 2.0 - 12.0).max(360.0);
            win.maximized = false;
            win.minimized = false;
            win.win_x = (ws_w - half - 8.0).max(8.0);
            win.win_y = 8.0;
            win.default_w = half;
            win.default_h = (ws_h - 16.0).max(320.0);
        }
        self.focus(id);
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
            workspace: w.workspace,
            minimized: w.minimized,
            maximized: w.maximized,
            focused: focused == Some(w.id),
            win_x: w.win_x,
            win_y: w.win_y,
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
            entrypoint: app.manifest.entrypoint.as_str().into(),
            permissions: app.manifest.permissions.join(", ").into(),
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
            let is_builtin = matches!(
                m.package_id.as_str(),
                "com.orangeos.notes" | "com.orangeos.terminal"
            );
            InstalledAppData {
                package_id: m.package_id.into(),
                name: m.name.into(),
                glyph: glyph.into(),
                runtime: m.runtime.label().into(),
                is_builtin,
            }
        })
        .collect();
    ModelRc::new(VecModel::from(items))
}

fn to_notes_model(notes: &[NoteRecord]) -> ModelRc<NoteItemData> {
    let items: Vec<NoteItemData> = notes
        .iter()
        .map(|n| NoteItemData {
            category: n.category.as_str().into(),
            pinned: n.pinned,
            text: n.text.as_str().into(),
        })
        .collect();
    ModelRc::new(VecModel::from(items))
}

fn push_notification(ui: &OrangeShellWindow, category: &str, message: impl Into<String>) {
    let mut items: Vec<NotificationItemData> = ui.get_notifications().iter().collect();
    items.insert(
        0,
        NotificationItemData {
            category: category.into(),
            message: message.into().into(),
            unread: true,
        },
    );
    if items.len() > 25 {
        items.truncate(25);
    }
    let unread = items.iter().filter(|n| n.unread).count() as i32;
    ui.set_unread_notifications(unread);
    ui.set_notifications(ModelRc::new(VecModel::from(items)));
}

fn is_safe_mode_cmdline(cmdline: &str) -> bool {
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

fn is_safe_mode_active() -> bool {
    if std::env::var_os("ORANGEOS_SAFE_MODE").is_some() {
        return true;
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(cmdline) = std::fs::read_to_string("/proc/cmdline") {
            return is_safe_mode_cmdline(&cmdline);
        }
    }
    false
}

fn is_software_backend() -> bool {
    if std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_some() {
        return true;
    }
    std::env::var("SLINT_BACKEND")
        .map(|b| b.to_ascii_lowercase().contains("software"))
        .unwrap_or(false)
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

    let data_dir = system::orangeos_data_dir();
    system::install_crash_hook(data_dir.clone());
    let registry_dir = opa_packager::app_registry_dir();
    let store = Rc::new(RefCell::new(OrangeStore::load_from_registry(&registry_dir)));
    let wm = Rc::new(RefCell::new(WindowManager::new()));

    // Load persisted Settings
    let safe_mode = is_safe_mode_active();
    let sw_backend = is_software_backend();
    let initial_settings = system::load_settings(&data_dir);
    ui.set_user_name(initial_settings.user_name.into());
    ui.set_wallpaper_id(initial_settings.wallpaper_id);
    ui.global::<OrangeTheme>()
        .set_theme_id(initial_settings.wallpaper_id);
    ui.set_accent_id(initial_settings.accent_id);
    ui.set_slate_theme(initial_settings.slate_theme);
    ui.set_text_scale(initial_settings.text_scale);
    let effective_reduced_motion = initial_settings.reduced_motion || safe_mode;
    ui.set_safe_mode(safe_mode);
    ui.set_reduced_motion(effective_reduced_motion);
    ui.global::<OrangeTheme>()
        .set_reduced_motion(effective_reduced_motion || sw_backend);
    ui.global::<OrangeTheme>()
        .set_low_effects(effective_reduced_motion || sw_backend);
    ui.set_wifi_enabled(initial_settings.wifi_enabled);
    ui.set_bluetooth_enabled(initial_settings.bluetooth_enabled);
    ui.set_brightness(initial_settings.brightness);
    ui.set_volume(initial_settings.volume);
    if !initial_settings.timezone.is_empty() {
        let _ = system::apply_timezone(&initial_settings.timezone);
    }
    ui.set_current_timezone(initial_settings.timezone.into());
    let tz_list: Vec<slint::SharedString> = system::list_timezones()
        .into_iter()
        .map(slint::SharedString::from)
        .collect();
    ui.set_available_timezones(ModelRc::new(VecModel::from(tz_list)));

    ui.set_app_version(env!("CARGO_PKG_VERSION").into());
    let (init_clock, init_date) = system::read_local_clock_and_date();
    ui.set_clock_text(init_clock.into());
    ui.set_date_text(init_date.into());
    let clock_timer = slint::Timer::default();
    {
        let ui_weak = ui.as_weak();
        clock_timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_secs(10),
            move || {
                if let Some(ui) = ui_weak.upgrade() {
                    let (t, d) = system::read_local_clock_and_date();
                    if ui.get_clock_text().as_str() != t {
                        ui.set_clock_text(t.into());
                    }
                    if ui.get_date_text().as_str() != d {
                        ui.set_date_text(d.into());
                    }
                }
            },
        );
    }

    ui.set_store_items(to_store_model(&store.borrow()));
    ui.set_installed_apps(to_installed_model(&store.borrow(), &registry_dir));

    // Load persisted Citrus Notes
    let notes_state = Rc::new(RefCell::new(system::load_notes(&data_dir)));
    ui.set_notes(to_notes_model(&notes_state.borrow()));

    // System Monitor snapshot
    let apply_snapshot = |ui: &OrangeShellWindow| {
        let snap = system::read_system_snapshot();
        ui.set_sys_os(snap.os_name.into());
        ui.set_sys_arch(snap.arch.into());
        ui.set_sys_hostname(snap.hostname.into());
        ui.set_sys_cpu(format!("{} cores", snap.cpu_cores).into());
        ui.set_sys_memory(snap.memory_summary.into());
        ui.set_sys_memory_ratio(system::read_memory_ratio());
        ui.set_sys_storage(snap.storage_summary.into());
        ui.set_sys_backend(snap.backend_label.into());
    };
    apply_snapshot(&ui);

    // Files bookmarks & directory state
    let bookmarks: Vec<FolderBookmarkData> = system::known_folders()
        .into_iter()
        .map(|b| FolderBookmarkData {
            label: b.label.into(),
            path: b.path.into(),
        })
        .collect();
    ui.set_folder_bookmarks(ModelRc::new(VecModel::from(bookmarks)));

    let files_history = Rc::new(RefCell::new(vec![system::user_home_dir()]));
    let files_query = Rc::new(RefCell::new(String::new()));
    let files_sort_size = Rc::new(RefCell::new(false));

    let load_dir_into_ui = |ui: &OrangeShellWindow, dir: &Path, q: &str, sort_sz: bool| {
        ui.set_files_path(dir.to_string_lossy().to_string().into());
        match system::list_directory_filtered(dir, q, sort_sz) {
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
            Err(err) => push_notification(ui, "Files", err),
        }
    };
    load_dir_into_ui(&ui, &files_history.borrow()[0], "", false);

    // Terminal state + command history
    let terminal_cwd = Rc::new(RefCell::new(system::user_home_dir()));
    let terminal_hist = Rc::new(RefCell::new(Vec::<String>::new()));
    let terminal_hist_idx = Rc::new(RefCell::new(0usize));
    ui.set_terminal_cwd(terminal_cwd.borrow().to_string_lossy().to_string().into());

    // Settings persistence callback
    {
        let ui_weak = ui.as_weak();
        let cfg_dir = data_dir.clone();
        ui.on_settings_changed(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.global::<OrangeTheme>()
                    .set_theme_id(ui.get_wallpaper_id());
                let rm = ui.get_reduced_motion() || safe_mode;
                ui.global::<OrangeTheme>()
                    .set_reduced_motion(rm || sw_backend);
                ui.global::<OrangeTheme>().set_low_effects(rm || sw_backend);
                let s = ShellSettings {
                    user_name: ui.get_user_name().to_string(),
                    wallpaper_id: ui.get_wallpaper_id(),
                    accent_id: ui.get_accent_id(),
                    slate_theme: ui.get_slate_theme(),
                    text_scale: ui.get_text_scale(),
                    reduced_motion: ui.get_reduced_motion(),
                    wifi_enabled: ui.get_wifi_enabled(),
                    bluetooth_enabled: ui.get_bluetooth_enabled(),
                    brightness: ui.get_brightness(),
                    volume: ui.get_volume(),
                    timezone: ui.get_current_timezone().to_string(),
                };
                system::save_settings(&cfg_dir, &s);
            }
        });
    }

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
        let wm_ref = Rc::clone(&wm);
        ui.on_win_move(move |id, x, y| {
            wm_ref.borrow_mut().move_window(id.as_str(), x, y);
        });
    }
    {
        let wm_ref = Rc::clone(&wm);
        ui.on_win_resize(move |id, w, h| {
            wm_ref.borrow_mut().resize_window(id.as_str(), w, h);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let wm_ref = Rc::clone(&wm);
        ui.on_win_snap_left(move |id, ws_w, ws_h| {
            let mut m = wm_ref.borrow_mut();
            m.snap_left(id.as_str(), ws_w, ws_h);
            if let Some(ui) = ui_weak.upgrade() {
                m.sync_ui(&ui);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let wm_ref = Rc::clone(&wm);
        ui.on_win_snap_right(move |id, ws_w, ws_h| {
            let mut m = wm_ref.borrow_mut();
            m.snap_right(id.as_str(), ws_w, ws_h);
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
    {
        let ui_weak = ui.as_weak();
        let wm_ref = Rc::clone(&wm);
        ui.on_switch_workspace(move |ws| {
            let mut m = wm_ref.borrow_mut();
            m.active_workspace = ws;
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_active_workspace(ws);
                m.sync_ui(&ui);
            }
        });
    }

    // Orange Store install/open & uninstall
    {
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
                            push_notification(&ui, "Orange Store", format!("{action} {id}"));
                        }
                    }
                }
                Err(err) => {
                    if let Some(ui) = ui_weak.upgrade() {
                        push_notification(&ui, "Orange Store", format!("Error: {err}"));
                    }
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let store_ref = Rc::clone(&store);
        let reg_clone = registry_dir.clone();
        ui.on_store_uninstall(move |id| {
            let mut s = store_ref.borrow_mut();
            match s.uninstall(id.as_str(), &reg_clone) {
                Ok(()) => {
                    if let Some(ui) = ui_weak.upgrade() {
                        ui.set_store_items(to_store_model(&s));
                        ui.set_installed_apps(to_installed_model(&s, &reg_clone));
                        push_notification(&ui, "Orange Store", format!("Uninstalled {id}"));
                    }
                }
                Err(err) => {
                    if let Some(ui) = ui_weak.upgrade() {
                        push_notification(&ui, "Orange Store", format!("Error: {err}"));
                    }
                }
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let store_ref = Rc::clone(&store);
        ui.on_store_search(move |q| {
            let query = q.trim().to_lowercase();
            let s = store_ref.borrow();
            let filtered: Vec<StoreItemData> = s
                .apps
                .iter()
                .filter(|app| {
                    query.is_empty()
                        || app.manifest.name.to_lowercase().contains(&query)
                        || app.subtitle.to_lowercase().contains(&query)
                })
                .map(|app| StoreItemData {
                    id: app.manifest.package_id.as_str().into(),
                    name: app.manifest.name.as_str().into(),
                    subtitle: app.subtitle.into(),
                    kind: app.manifest.runtime.label().into(),
                    version: app.manifest.version.as_str().into(),
                    entrypoint: app.manifest.entrypoint.as_str().into(),
                    permissions: app.manifest.permissions.join(", ").into(),
                    installed: app.installed,
                })
                .collect();
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_store_items(ModelRc::new(VecModel::from(filtered)));
            }
        });
    }

    // Citrus Notes CRUD + Search
    {
        let ui_weak = ui.as_weak();
        let notes_ref = Rc::clone(&notes_state);
        let ndir = data_dir.clone();
        ui.on_add_note(move |text, category| {
            let mut list = notes_ref.borrow_mut();
            list.insert(
                0,
                NoteRecord {
                    category: category.to_string(),
                    pinned: false,
                    text: text.to_string(),
                },
            );
            system::save_notes(&ndir, &list);
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_notes(to_notes_model(&list));
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let notes_ref = Rc::clone(&notes_state);
        let ndir = data_dir.clone();
        ui.on_update_note(move |idx, text| {
            let mut list = notes_ref.borrow_mut();
            if let Some(n) = list.get_mut(idx as usize) {
                n.text = text.to_string();
                system::save_notes(&ndir, &list);
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_notes(to_notes_model(&list));
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let notes_ref = Rc::clone(&notes_state);
        let ndir = data_dir.clone();
        ui.on_toggle_pin_note(move |idx| {
            let mut list = notes_ref.borrow_mut();
            if let Some(n) = list.get_mut(idx as usize) {
                n.pinned = !n.pinned;
                list.sort_by_key(|item| !item.pinned);
                system::save_notes(&ndir, &list);
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_notes(to_notes_model(&list));
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let notes_ref = Rc::clone(&notes_state);
        let ndir = data_dir.clone();
        ui.on_delete_note(move |idx| {
            let mut list = notes_ref.borrow_mut();
            let i = idx as usize;
            if i < list.len() {
                list.remove(i);
                system::save_notes(&ndir, &list);
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_notes(to_notes_model(&list));
                }
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let notes_ref = Rc::clone(&notes_state);
        ui.on_notes_search(move |q| {
            let query = q.trim().to_lowercase();
            let list = notes_ref.borrow();
            let filtered: Vec<NoteRecord> = list
                .iter()
                .filter(|n| {
                    query.is_empty()
                        || n.text.to_lowercase().contains(&query)
                        || n.category.to_lowercase().contains(&query)
                })
                .cloned()
                .collect();
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_notes(to_notes_model(&filtered));
            }
        });
    }

    // Files navigation & filter callbacks
    {
        let ui_weak = ui.as_weak();
        let hist = Rc::clone(&files_history);
        let fq = Rc::clone(&files_query);
        let fsort = Rc::clone(&files_sort_size);
        ui.on_files_open(move |path_str| {
            let next = PathBuf::from(path_str.as_str());
            if next.is_dir() {
                hist.borrow_mut().push(next.clone());
                if let Some(ui) = ui_weak.upgrade() {
                    load_dir_into_ui(&ui, &next, &fq.borrow(), *fsort.borrow());
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let hist = Rc::clone(&files_history);
        let fq = Rc::clone(&files_query);
        let fsort = Rc::clone(&files_sort_size);
        ui.on_files_back(move || {
            let mut h = hist.borrow_mut();
            if h.len() > 1 {
                h.pop();
                if let Some(prev) = h.last().cloned() {
                    if let Some(ui) = ui_weak.upgrade() {
                        load_dir_into_ui(&ui, &prev, &fq.borrow(), *fsort.borrow());
                    }
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let hist = Rc::clone(&files_history);
        let fq = Rc::clone(&files_query);
        let fsort = Rc::clone(&files_sort_size);
        ui.on_files_up(move || {
            let parent = hist
                .borrow()
                .last()
                .and_then(|p| p.parent().map(Path::to_path_buf));
            if let Some(p) = parent {
                hist.borrow_mut().push(p.clone());
                if let Some(ui) = ui_weak.upgrade() {
                    load_dir_into_ui(&ui, &p, &fq.borrow(), *fsort.borrow());
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let hist = Rc::clone(&files_history);
        let fq = Rc::clone(&files_query);
        let fsort = Rc::clone(&files_sort_size);
        ui.on_files_home(move || {
            let home = system::user_home_dir();
            hist.borrow_mut().push(home.clone());
            if let Some(ui) = ui_weak.upgrade() {
                load_dir_into_ui(&ui, &home, &fq.borrow(), *fsort.borrow());
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let hist = Rc::clone(&files_history);
        let fq = Rc::clone(&files_query);
        let fsort = Rc::clone(&files_sort_size);
        ui.on_files_filter_changed(move |q, sort_sz| {
            *fq.borrow_mut() = q.to_string();
            *fsort.borrow_mut() = sort_sz;
            if let Some(cur) = hist.borrow().last().cloned() {
                if let Some(ui) = ui_weak.upgrade() {
                    load_dir_into_ui(&ui, &cur, q.as_str(), sort_sz);
                }
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        ui.on_files_select(move |path_str| {
            let preview = system::read_file_preview(Path::new(path_str.as_str()));
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_files_preview_text(preview.into());
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let hist = Rc::clone(&files_history);
        let fq = Rc::clone(&files_query);
        let fsort = Rc::clone(&files_sort_size);
        let files_tab_dirs = Rc::new(RefCell::new([
            system::user_home_dir(),
            system::user_home_dir(),
        ]));
        let files_active_tab = Rc::new(RefCell::new(0usize));
        ui.on_files_tab_switch(move |tab| {
            let next_tab = (tab as usize).min(1);
            let prev_tab = *files_active_tab.borrow();
            if let Some(cur) = hist.borrow().last().cloned() {
                files_tab_dirs.borrow_mut()[prev_tab] = cur;
            }
            *files_active_tab.borrow_mut() = next_tab;
            let target_dir = files_tab_dirs.borrow()[next_tab].clone();
            hist.borrow_mut().push(target_dir.clone());
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_files_active_tab(next_tab as i32);
                load_dir_into_ui(&ui, &target_dir, &fq.borrow(), *fsort.borrow());
            }
        });
    }

    // Monitor refresh
    {
        let ui_weak = ui.as_weak();
        ui.on_refresh_monitor(move || {
            if let Some(ui) = ui_weak.upgrade() {
                apply_snapshot(&ui);
            }
        });
    }

    // Terminal execution + history + tabs
    {
        let ui_weak = ui.as_weak();
        let cwd_ref = Rc::clone(&terminal_cwd);
        let term_tabs_cwd = Rc::new(RefCell::new([
            system::user_home_dir(),
            system::user_home_dir(),
        ]));
        let term_tabs_out = Rc::new(RefCell::new([
            format!("OrangeOS {} Terminal (Shell 1).", env!("CARGO_PKG_VERSION")),
            format!("OrangeOS {} Terminal (Shell 2).", env!("CARGO_PKG_VERSION")),
        ]));
        let term_active = Rc::new(RefCell::new(0usize));
        ui.on_terminal_tab_switch(move |tab| {
            let next_tab = (tab as usize).min(1);
            let prev_tab = *term_active.borrow();
            if let Some(ui) = ui_weak.upgrade() {
                term_tabs_cwd.borrow_mut()[prev_tab] = cwd_ref.borrow().clone();
                term_tabs_out.borrow_mut()[prev_tab] = ui.get_terminal_output().to_string();
                *term_active.borrow_mut() = next_tab;
                *cwd_ref.borrow_mut() = term_tabs_cwd.borrow()[next_tab].clone();
                ui.set_terminal_active_tab(next_tab as i32);
                ui.set_terminal_cwd(cwd_ref.borrow().to_string_lossy().to_string().into());
                ui.set_terminal_output(term_tabs_out.borrow()[next_tab].as_str().into());
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let cwd_ref = Rc::clone(&terminal_cwd);
        let h_ref = Rc::clone(&terminal_hist);
        let idx_ref = Rc::clone(&terminal_hist_idx);
        ui.on_terminal_run(move |cmd| {
            let cmd_str = cmd.to_string();
            {
                let mut h = h_ref.borrow_mut();
                h.push(cmd_str.clone());
                *idx_ref.borrow_mut() = h.len();
            }
            let trimmed = cmd_str.trim();
            if trimmed == "clear" || trimmed == "cls" || trimmed.starts_with("cd ") {
                let (out, cleared) =
                    system::run_terminal_command(&mut cwd_ref.borrow_mut(), trimmed);
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_terminal_cwd(cwd_ref.borrow().to_string_lossy().to_string().into());
                    if cleared {
                        ui.set_terminal_output("".into());
                    } else {
                        let prev = ui.get_terminal_output().to_string();
                        let next = if prev.is_empty() {
                            format!("$ {cmd_str}\n{out}")
                        } else {
                            format!("{prev}\n\n$ {cmd_str}\n{out}")
                        };
                        ui.set_terminal_output(next.into());
                    }
                }
                return;
            }

            let mut cwd_copy = cwd_ref.borrow().clone();
            let ui_weak_bg = ui_weak.clone();
            std::thread::spawn(move || {
                let (out, _cleared) = system::run_terminal_command(&mut cwd_copy, &cmd_str);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak_bg.upgrade() {
                        let prev = ui.get_terminal_output().to_string();
                        let next = if prev.is_empty() {
                            format!("$ {cmd_str}\n{out}")
                        } else {
                            format!("{prev}\n\n$ {cmd_str}\n{out}")
                        };
                        ui.set_terminal_output(next.into());
                    }
                });
            });
        });
    }
    {
        let ui_weak = ui.as_weak();
        let h_ref = Rc::clone(&terminal_hist);
        let idx_ref = Rc::clone(&terminal_hist_idx);
        ui.on_terminal_history_prev(move || {
            let h = h_ref.borrow();
            if h.is_empty() {
                return;
            }
            let mut idx = idx_ref.borrow_mut();
            if *idx > 0 {
                *idx -= 1;
            }
            if let (Some(cmd), Some(ui)) = (h.get(*idx), ui_weak.upgrade()) {
                ui.set_terminal_input_text(cmd.as_str().into());
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let h_ref = Rc::clone(&terminal_hist);
        let idx_ref = Rc::clone(&terminal_hist_idx);
        ui.on_terminal_history_next(move || {
            let h = h_ref.borrow();
            let mut idx = idx_ref.borrow_mut();
            if *idx + 1 < h.len() {
                *idx += 1;
                if let (Some(cmd), Some(ui)) = (h.get(*idx), ui_weak.upgrade()) {
                    ui.set_terminal_input_text(cmd.as_str().into());
                }
            } else {
                *idx = h.len();
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_terminal_input_text("".into());
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_terminal_clear(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_terminal_output("".into());
            }
        });
    }

    // Notifications dismiss / clear
    {
        let ui_weak = ui.as_weak();
        ui.on_dismiss_notification(move |idx| {
            if let Some(ui) = ui_weak.upgrade() {
                let mut items: Vec<NotificationItemData> = ui.get_notifications().iter().collect();
                let i = idx as usize;
                if i < items.len() {
                    items.remove(i);
                    let unread = items.iter().filter(|n| n.unread).count() as i32;
                    ui.set_unread_notifications(unread);
                    ui.set_notifications(ModelRc::new(VecModel::from(items)));
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_clear_notifications(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_unread_notifications(0);
                ui.set_notifications(ModelRc::new(VecModel::<NotificationItemData>::default()));
            }
        });
    }

    // Timezone selection
    {
        let ui_weak = ui.as_weak();
        let cfg_dir = data_dir.clone();
        ui.on_select_timezone(move |tz| {
            if let Some(ui) = ui_weak.upgrade() {
                match system::apply_timezone(tz.as_str()) {
                    Ok(msg) => {
                        ui.set_current_timezone(tz.clone());
                        let (t, d) = system::read_local_clock_and_date();
                        ui.set_clock_text(t.into());
                        ui.set_date_text(d.into());
                        let s = ShellSettings {
                            user_name: ui.get_user_name().to_string(),
                            wallpaper_id: ui.get_wallpaper_id(),
                            accent_id: ui.get_accent_id(),
                            slate_theme: ui.get_slate_theme(),
                            text_scale: ui.get_text_scale(),
                            reduced_motion: ui.get_reduced_motion(),
                            wifi_enabled: ui.get_wifi_enabled(),
                            bluetooth_enabled: ui.get_bluetooth_enabled(),
                            brightness: ui.get_brightness(),
                            volume: ui.get_volume(),
                            timezone: tz.to_string(),
                        };
                        system::save_settings(&cfg_dir, &s);
                        push_notification(&ui, "Time Zone", msg);
                    }
                    Err(err) => push_notification(&ui, "Time Zone", err),
                }
            }
        });
    }

    // Power actions (Shutdown / Reboot)
    {
        let ui_weak = ui.as_weak();
        ui.on_power_action(move |action| {
            if let Some(ui) = ui_weak.upgrade() {
                match system::trigger_power_action(action.as_str()) {
                    Ok(msg) => push_notification(&ui, "Power", msg),
                    Err(err) => push_notification(&ui, "Power", err),
                }
            }
        });
    }

    // Installer: refresh disks & run install
    {
        let ui_weak = ui.as_weak();
        ui.on_refresh_install_disks(move || {
            if let Some(ui) = ui_weak.upgrade() {
                match installer::list_install_candidates() {
                    Ok((disks, req_bytes)) => {
                        let model: Vec<DiskItemData> = disks
                            .into_iter()
                            .map(|d| DiskItemData {
                                name: d.name.into(),
                                path: d.path.into(),
                                size_label: d.size_label.into(),
                                model: d.model.into(),
                                transport: d.transport.into(),
                                has_partitions: d.has_partitions,
                                selectable: d.selectable,
                                refusal_reason: d.refusal_reason.unwrap_or_default().into(),
                            })
                            .collect();
                        ui.set_install_disks(ModelRc::new(VecModel::from(model)));
                        ui.set_install_status_text(
                            format!(
                                "Minimum required disk size: {}. Select a target disk (none preselected).",
                                installer::format_disk_size(req_bytes)
                            )
                            .into(),
                        );
                    }
                    Err(err) => {
                        ui.set_install_disks(ModelRc::new(VecModel::<DiskItemData>::default()));
                        ui.set_install_status_text(err.into());
                    }
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_run_disk_install(move |disk_path, disk_name, confirm| {
            if let Some(ui) = ui_weak.upgrade() {
                if ui.get_install_running() {
                    return;
                }
                ui.set_install_running(true);
                ui.set_install_status_text("Starting installation...".into());
                let ui_weak_bg = ui_weak.clone();
                let d_path = disk_path.to_string();
                let d_name = disk_name.to_string();
                let typed = confirm.to_string();
                std::thread::spawn(move || {
                    let res = installer::run_install(&d_path, &d_name, &typed, |step_msg| {
                        let msg = step_msg.to_string();
                        let ui_step = ui_weak_bg.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = ui_step.upgrade() {
                                ui.set_install_status_text(msg.into());
                            }
                        });
                    });
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_weak_bg.upgrade() {
                            ui.set_install_running(false);
                            match res {
                                Ok(done_msg) => {
                                    ui.set_install_status_text(done_msg.clone().into());
                                    push_notification(&ui, "Installer", done_msg);
                                }
                                Err(err_msg) => {
                                    ui.set_install_status_text(err_msg.clone().into());
                                    push_notification(&ui, "Installer Error", err_msg);
                                }
                            }
                        }
                    });
                });
            }
        });
    }

    // Monitor Logs & Crash Reports tab
    {
        let ui_weak = ui.as_weak();
        let cfg_dir = data_dir.clone();
        ui.on_select_monitor_tab(move |tab| {
            if let Some(ui) = ui_weak.upgrade() {
                if tab.as_str() != "overview" {
                    let logs = system::read_system_logs(&cfg_dir, tab.as_str());
                    ui.set_monitor_logs_text(logs.into());
                }
            }
        });
    }

    // Launch installed .opa apps
    {
        let ui_weak = ui.as_weak();
        let store_ref = Rc::clone(&store);
        let reg_clone = registry_dir.clone();
        let wm_ref = Rc::clone(&wm);
        ui.on_launch_compositor_app(move |pkg_id| {
            if let Some(ui) = ui_weak.upgrade() {
                let s = store_ref.borrow();
                let found = s
                    .installed_registry_apps(&reg_clone)
                    .into_iter()
                    .find(|m| m.package_id == pkg_id.as_str());

                if let Some(manifest) = found {
                    if manifest.runtime != opa_packager::OpaRuntime::Native {
                        push_notification(
                            &ui,
                            "Runtime",
                            format!(
                                "{} ({}) — coming soon, launch blocked",
                                manifest.name,
                                manifest.runtime.label()
                            ),
                        );
                    } else if manifest.package_id == "com.orangeos.notes" {
                        let mut m = wm_ref.borrow_mut();
                        m.open("notes");
                        m.sync_ui(&ui);
                    } else if manifest.package_id == "com.orangeos.terminal" {
                        let mut m = wm_ref.borrow_mut();
                        m.open("terminal");
                        m.sync_ui(&ui);
                    } else {
                        push_notification(
                            &ui,
                            "Compositor",
                            format!("Launched {} via orange-compositor", manifest.package_id),
                        );
                    }
                } else {
                    let mut m = wm_ref.borrow_mut();
                    m.open("store");
                    m.sync_ui(&ui);
                    push_notification(
                        &ui,
                        "Orange Store",
                        format!("Tap Get in Orange Store to install {pkg_id}"),
                    );
                }
            }
        });
    }

    ui.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_manager_focus_minimize_move_and_close() {
        let mut wm = WindowManager::new();
        wm.open("files");
        wm.open("store");
        assert_eq!(wm.focused_id(), Some("store"));

        wm.move_window("files", 120.0, 64.0);
        assert_eq!(wm.stack[0].win_x, 120.0);

        wm.focus("files");
        assert_eq!(wm.focused_id(), Some("files"));
        assert_eq!(wm.taskbar_order, vec!["files", "store"]);

        wm.taskbar_click("files");
        assert_eq!(wm.focused_id(), Some("store"));

        wm.close("store");
        assert_eq!(wm.taskbar_order, vec!["files"]);
    }

    #[test]
    fn safe_mode_cmdline_detection() {
        assert!(is_safe_mode_cmdline(
            "root=UUID=1234 rw orangeos.safemode=1 console=tty0"
        ));
        assert!(is_safe_mode_cmdline(
            "rw LIBGL_ALWAYS_SOFTWARE=1 SLINT_BACKEND=linuxkms-software"
        ));
        assert!(!is_safe_mode_cmdline("rw loglevel=3 console=tty0"));
    }
}
