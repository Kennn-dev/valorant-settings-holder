//! Auto-update (spec v2 §5.7). The updater plugin is only registered when the
//! build carries an updater config (release builds from CI, see
//! `tauri.updater.conf.json`); local builds simply report "no update".
use crate::errors::UiError;
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_updater::UpdaterExt;

pub fn has_updater_config<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.config().plugins.0.contains_key("updater")
}

#[derive(Serialize)]
pub struct UpdateInfo {
    version: String,
}

fn ui(e: impl std::fmt::Display) -> UiError {
    UiError { kind: "other".into(), message: e.to_string(), details: e.to_string() }
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, UiError> {
    if !has_updater_config(&app) {
        return Ok(None);
    }
    let update = app.updater().map_err(ui)?.check().await.map_err(ui)?;
    Ok(update.map(|u| UpdateInfo { version: u.version }))
}

/// Only runs when the user clicks "Cập nhật"; never installs on its own.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), UiError> {
    if !has_updater_config(&app) {
        return Ok(());
    }
    // The update restarts the app: let a shop read finish saving first.
    let shared = app.state::<crate::app_state::Shared>().inner().clone();
    let _ = tauri::async_runtime::spawn_blocking(move || shared.wait_idle()).await;
    if let Some(update) = app.updater().map_err(ui)?.check().await.map_err(ui)? {
        update.download_and_install(|_, _| {}, || {}).await.map_err(ui)?;
        app.restart();
    }
    Ok(())
}
