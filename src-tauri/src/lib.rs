mod app_state;
mod commands;

use app_state::Shared;
use carrier_core::notify::exit_reminder;
use std::time::Duration;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, WindowEvent,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogResult};
use tauri_plugin_notification::NotificationExt;

const POLL: Duration = Duration::from_secs(2);
const RESTORE_AND_QUIT: &str = "Trả ngay rồi thoát";
const QUIT_ANYWAY: &str = "Vẫn thoát";
const CANCEL: &str = "Hủy";

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn window_visible(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

/// Background poll: pushes status to the UI and sends the "not restored" reminder.
fn start_polling(app: AppHandle, shared: Shared) {
    std::thread::spawn(move || {
        let mut prev_game = false;
        loop {
            let status = match shared.lock() {
                Ok(c) => c.status(),
                Err(_) => return,
            };
            let _ = app.emit("status", &status);
            if let Some(body) = exit_reminder(prev_game, &status, window_visible(&app)) {
                let _ = app
                    .notification()
                    .builder()
                    .title("Valorant Settings Carrier")
                    .body(body)
                    .show();
            }
            prev_game = status.game_running;
            std::thread::sleep(POLL);
        }
    });
}

/// Tray "Thoát": confirm when some account still has the owner's settings pending.
fn quit_flow(app: AppHandle, shared: Shared) {
    std::thread::spawn(move || {
        let status = match shared.lock() {
            Ok(c) => c.status(),
            Err(_) => return app.exit(0),
        };
        if status.pending.is_empty() {
            return app.exit(0);
        }
        let names: Vec<String> = status.pending.iter().map(|p| format!("\"{}\"", p.name)).collect();
        let message = format!("Acc {} chưa được trả settings.", names.join(", "));
        let buttons = if status.can_restore {
            MessageDialogButtons::YesNoCancelCustom(
                RESTORE_AND_QUIT.into(),
                QUIT_ANYWAY.into(),
                CANCEL.into(),
            )
        } else {
            MessageDialogButtons::OkCancelCustom(QUIT_ANYWAY.into(), CANCEL.into())
        };
        let choice = app
            .dialog()
            .message(message)
            .title("Valorant Settings Carrier")
            .buttons(buttons)
            .blocking_show_with_result();
        let label = match &choice {
            MessageDialogResult::Custom(s) => s.as_str(),
            MessageDialogResult::Yes => RESTORE_AND_QUIT,
            MessageDialogResult::No | MessageDialogResult::Ok => QUIT_ANYWAY,
            _ => CANCEL,
        };
        match label {
            RESTORE_AND_QUIT => {
                let result = shared.lock().map_err(|_| anyhow::anyhow!("app state poisoned")).and_then(|c| c.restore());
                match result {
                    Ok(_) => app.exit(0),
                    Err(e) => {
                        show_main(&app);
                        app.dialog()
                            .message(format!("Chưa trả được settings: {e:#}"))
                            .title("Valorant Settings Carrier")
                            .blocking_show();
                    }
                }
            }
            QUIT_ANYWAY => app.exit(0),
            _ => {}
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let shared = app_state::build();
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(shared.clone())
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::save_mine,
            commands::apply,
            commands::restore
        ])
        .setup(move |app| {
            let open = MenuItem::with_id(app, "open", "Mở", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            let quit_shared = shared.clone();
            TrayIconBuilder::with_id("main-tray")
                .icon(app.default_window_icon().expect("bundle icon").clone())
                .tooltip("Valorant Settings Carrier")
                .menu(&menu)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "open" => show_main(app),
                    "quit" => quit_flow(app.clone(), quit_shared.clone()),
                    _ => {}
                })
                .build(app)?;
            start_polling(app.handle().clone(), shared.clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Spec §5.5: X only hides the window to the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
