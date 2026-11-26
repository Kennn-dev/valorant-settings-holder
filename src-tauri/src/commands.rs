//! Tauri commands. Each runs the (blocking, network) carrier call off the
//! main thread so the window never freezes.
use crate::app_state::Shared;
use carrier_core::carrier::Status;
use tauri::State;

async fn run<T: Send + 'static>(
    shared: &Shared,
    f: impl FnOnce(&crate::app_state::RealCarrier) -> anyhow::Result<T> + Send + 'static,
) -> Result<T, String> {
    let shared = shared.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let c = shared.lock().map_err(|_| "app state poisoned".to_string())?;
        f(&c).map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_status(state: State<'_, Shared>) -> Result<Status, String> {
    run(&state, |c| Ok(c.status())).await
}

#[tauri::command]
pub async fn save_mine(state: State<'_, Shared>) -> Result<String, String> {
    run(&state, |c| c.save_mine()).await
}

#[tauri::command]
pub async fn apply(state: State<'_, Shared>) -> Result<String, String> {
    run(&state, |c| c.apply()).await
}

#[tauri::command]
pub async fn restore(state: State<'_, Shared>) -> Result<String, String> {
    run(&state, |c| c.restore()).await
}
