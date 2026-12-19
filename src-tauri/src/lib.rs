mod app_state;
mod commands;
mod errors;
mod shop_commands;
mod updates;

use app_state::Shared;
use carrier_core::notify::exit_reminder;
use std::time::Duration;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, WindowEvent,
};
use carrier_core::i18n::pick;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogResult};
use tauri_plugin_notification::NotificationExt;

const POLL: Duration = Duration::from_secs(2);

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
            // A panic elsewhere must not stop status updates for good.
            let status = shared.carrier.lock().unwrap_or_else(std::sync::PoisonError::into_inner).status();
            let _ = app.emit("status", &status);
            // First login of an account: keep its new session as soon as Riot writes it.
            let captured = shared
                .switcher
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .capture_if_new()
                .unwrap_or(false);
            if captured {
                let _ = app.emit("accounts-changed", ());
            }
            if let Some(body) = exit_reminder(prev_game, &status, window_visible(&app), shared.is_en()) {
                let _ = app
                    .notification()
                    .builder()
                    .title("Bình Dân Manager")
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
        // Never exit while a shop read holds a freshly rotated session.
        shared.wait_idle();
        let status = shared.carrier.lock().unwrap_or_else(std::sync::PoisonError::into_inner).status();
        if status.pending.is_empty() {
            return app.exit(0);
        }
        let en = shared.is_en();
        let restore_and_quit = pick(en, "Trả ngay rồi thoát", "Give back and quit");
        let quit_anyway = pick(en, "Vẫn thoát", "Quit anyway");
        let cancel = pick(en, "Hủy", "Cancel");
        let names: Vec<String> = status.pending.iter().map(|p| format!("\"{}\"", p.name)).collect();
        let message = carrier_core::i18n::pending_quit(en, &names.join(", "));
        let buttons = if status.can_restore {
            MessageDialogButtons::YesNoCancelCustom(restore_and_quit.into(), quit_anyway.into(), cancel.into())
        } else {
            MessageDialogButtons::OkCancelCustom(quit_anyway.into(), cancel.into())
        };
        let choice = app
            .dialog()
            .message(message)
            .title("Bình Dân Manager")
            .buttons(buttons)
            .blocking_show_with_result();
        let label = match &choice {
            MessageDialogResult::Custom(s) => s.as_str(),
            MessageDialogResult::Yes => restore_and_quit,
            MessageDialogResult::No | MessageDialogResult::Ok => quit_anyway,
            _ => cancel,
        };
        if label == restore_and_quit {
            let result = shared.carrier.lock().unwrap_or_else(std::sync::PoisonError::into_inner).restore();
            match result {
                Ok(_) => app.exit(0),
                Err(e) => {
                    show_main(&app);
                    app.dialog()
                        .message(carrier_core::i18n::localize(en, &format!("Chưa trả được settings: {e:#}")))
                        .title("Bình Dân Manager")
                        .blocking_show();
                }
            }
        } else if label == quit_anyway {
            app.exit(0);
        }
    });
}

/// Tray menu in the chosen language.
pub(crate) fn tray_menu(app: &AppHandle, en: bool) -> tauri::Result<Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, "open", pick(en, "Mở", "Open"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", pick(en, "Thoát", "Quit"), true, None::<&str>)?;
    Menu::with_items(app, &[&open, &quit])
}

/// Rebuilds the tray menu after the language changes.
pub(crate) fn retranslate_tray(app: &AppHandle, en: bool) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("main-tray"), tray_menu(app, en)) {
        let _ = tray.set_menu(Some(menu));
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let shared = app_state::build();
    tauri::Builder::default()
        // Must be first: a second launch (e.g. desktop icon while the app hides
        // in the tray) only brings this window back. Two copies would race on
        // accounts.dat and on rotating shop sessions.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(shared.clone())
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::save_mine,
            commands::apply,
            commands::restore,
            commands::reload_mine,
            commands::list_accounts,
            commands::add_account,
            commands::update_account,
            commands::remove_account,
            commands::set_main,
            commands::reveal_password,
            commands::copy_secret,
            commands::startup_info,
            commands::import_current,
            commands::mark_needs_relogin,
            commands::switch_account,
            commands::logout_riot,
            commands::get_config,
            commands::set_config,
            shop_commands::shop_list,
            shop_commands::shop_refresh,
            updates::check_update,
            updates::install_update
        ])
        .setup(move |app| {
            if updates::has_updater_config(app.handle()) {
                app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;
            }
            let menu = tray_menu(app.handle(), app.state::<Shared>().is_en())?;
            let quit_shared = shared.clone();
            TrayIconBuilder::with_id("main-tray")
                .icon(app.default_window_icon().expect("bundle icon").clone())
                .tooltip("Bình Dân Manager")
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
