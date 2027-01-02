//! crewdiary standalone app (Tauri v2) — the boss door.
//! Double-click, native window, tray, notifications. Zero terminal.
//! The glass GUI + API run in-process from the crewdiary core on a
//! token-guarded loopback port; the webview is the only client.

use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_notification::NotificationExt as _;

fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub fn run() {
    let url =
        crewdiary::desktop::start_embedded().expect("crewdiary embedded server failed to start");
    let parsed: tauri::Url = url.parse().expect("embedded url");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(parsed))
                .title("crewdiary")
                .inner_size(1280.0, 800.0)
                .min_inner_size(900.0, 600.0)
                .build()?;

            // Close = hide to tray; Quit lives in the tray menu.
            let w = window.clone();
            window.on_window_event(move |event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = w.hide();
                }
            });

            // Tray: pending count in tooltip, Open / Freeze / Autostart / Quit.
            let open = MenuItem::with_id(app, "open", "Open crewdiary", true, None::<&str>)?;
            // Providers: tray opens the switch sheet — key paste +
            // diff + boss approve happen in GUI, never silent.
            let providers =
                MenuItem::with_id(app, "providers", "Providers — switch…", true, None::<&str>)?;
            let freeze = MenuItem::with_id(app, "freeze", "Freeze crew", true, None::<&str>)?;
            let autostart =
                MenuItem::with_id(app, "autostart", "Start at login", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &providers, &freeze, &autostart, &quit])?;
            let icon = app.default_window_icon().cloned().expect("bundled CD icon");
            let tray = TrayIconBuilder::with_id("crewdiary-tray")
                .icon(icon)
                .tooltip("crewdiary")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main(app),
                    "providers" => {
                        show_main(app);
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.eval("location.hash='#providers';window.dispatchEvent(new HashChangeEvent('hashchange'))");
                        }
                    }
                    "freeze" => {
                        let on = !crewdiary::desktop::is_frozen();
                        let _ = crewdiary::desktop::set_freeze(on);
                    }
                    "autostart" => {
                        let mgr = app.autolaunch();
                        if mgr.is_enabled().unwrap_or(false) {
                            let _ = mgr.disable();
                        } else {
                            let _ = mgr.enable();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let tauri::tray::TrayIconEvent::Click {
                        button: tauri::tray::MouseButton::Left,
                        button_state: tauri::tray::MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;

            // Poll pending verdicts: tray tooltip + native notification
            // when the count rises. Local DB read only, no network.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut last = crewdiary::desktop::pending_count();
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(10));
                    let now = crewdiary::desktop::pending_count();
                    let frozen = crewdiary::desktop::is_frozen();
                    let tip = if frozen {
                        "crewdiary — FROZEN".to_string()
                    } else if now > 0 {
                        format!("crewdiary — {now} waiting on you")
                    } else {
                        "crewdiary — all clear".to_string()
                    };
                    let _ = tray.set_tooltip(Some(tip));
                    if now > last {
                        let _ = handle
                            .notification()
                            .builder()
                            .title("crewdiary")
                            .body(format!(
                                "{now} decision{} waiting on you",
                                if now == 1 { "" } else { "s" }
                            ))
                            .show();
                    }
                    last = now;
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("crewdiary app failed to run");
}
