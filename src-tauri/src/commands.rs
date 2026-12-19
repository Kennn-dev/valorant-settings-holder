//! Tauri commands. Blocking work (Riot API, process control, DPAPI) runs off
//! the main thread so the window never freezes.
use crate::app_state::{AppState, Shared};
use crate::errors::{ui_error, UiError};
use carrier_core::accounts::{AccountView, StoreError};
use carrier_core::carrier::Status;
use carrier_core::config::{save_config, AfterLogin, AppConfig};
use carrier_core::riot_client::{Game, RiotClientControl};
use carrier_core::switcher::SwitchError;
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_clipboard_manager::ClipboardExt;

const APPLY_WAIT: Duration = Duration::from_secs(120);
const CLIPBOARD_CLEAR: Duration = Duration::from_secs(30);

fn game_name(g: Game, en: bool) -> &'static str {
    match g {
        Game::Valorant => "Valorant",
        Game::League => carrier_core::i18n::pick(en, "Liên Minh", "League of Legends"),
    }
}

/// Runs a blocking closure off the UI thread. A thread-join failure becomes a
/// generic `UiError`; the closure owns its own error shape.
pub(crate) async fn spawn<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, UiError> + Send + 'static,
) -> Result<T, UiError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| UiError { kind: "other".into(), message: e.to_string(), details: e.to_string() })?
}

/// "unreadableAccounts" when accounts.dat cannot be opened, else "other".
pub(crate) fn error_kind(e: &anyhow::Error) -> &'static str {
    if e.downcast_ref::<StoreError>().is_some_and(|s| matches!(s, StoreError::Unreadable(_))) {
        "unreadableAccounts"
    } else {
        "other"
    }
}

/// Runs `f` against the app state; an `anyhow` error becomes `UiError` of kind
/// "other" (or "unreadableAccounts" when accounts.dat cannot be opened).
async fn run<T: Send + 'static>(
    state: &Shared,
    step: &'static str,
    f: impl FnOnce(&AppState) -> anyhow::Result<T> + Send + 'static,
) -> Result<T, UiError> {
    let state = state.clone();
    spawn(move || {
        f(&state).map_err(|e| ui_error(&state, step, error_kind(&e), &e))
    })
    .await
}

fn switch_err(state: &AppState, step: &str, e: SwitchError) -> UiError {
    match e {
        SwitchError::GameRunning(g) => UiError {
            kind: "gameRunning".into(),
            message: game_name(g, state.is_en()).into(),
            details: String::new(),
        },
        SwitchError::Other(e) => ui_error(state, step, "other", &e),
    }
}

// ---------- v1 Valorant settings ----------

#[tauri::command]
pub async fn get_status(state: State<'_, Shared>) -> Result<Status, UiError> {
    run(&state, "get_status", |s| Ok(s.carrier.lock().unwrap_or_else(std::sync::PoisonError::into_inner).status())).await
}

#[tauri::command]
pub async fn save_mine(state: State<'_, Shared>) -> Result<String, UiError> {
    run(&state, "save_mine", |s| s.carrier.lock().unwrap_or_else(std::sync::PoisonError::into_inner).save_mine()).await
}

#[tauri::command]
pub async fn apply(state: State<'_, Shared>) -> Result<String, UiError> {
    run(&state, "apply", |s| s.carrier.lock().unwrap_or_else(std::sync::PoisonError::into_inner).apply()).await
}

#[tauri::command]
pub async fn reload_mine(state: State<'_, Shared>) -> Result<String, UiError> {
    run(&state, "reload_mine", |s| s.carrier.lock().unwrap_or_else(std::sync::PoisonError::into_inner).reload_mine()).await
}

#[tauri::command]
pub async fn restore(state: State<'_, Shared>) -> Result<String, UiError> {
    run(&state, "restore", |s| s.carrier.lock().unwrap_or_else(std::sync::PoisonError::into_inner).restore()).await
}

// ---------- accounts ----------

#[tauri::command]
pub async fn list_accounts(state: State<'_, Shared>) -> Result<Vec<AccountView>, UiError> {
    run(&state, "list_accounts", |s| Ok(s.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner).store().load()?.views())).await
}

#[tauri::command]
pub async fn update_account(
    state: State<'_, Shared>,
    id: String,
    label: String,
    username: Option<String>,
    password: Option<String>,
) -> Result<(), UiError> {
    run(&state, "update_account", move |s| {
        let sw = s.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut f = sw.store().load()?;
        f.update(&id, &label, username, password)?;
        sw.store().save(&f)
    })
    .await
}

#[tauri::command]
pub async fn remove_account(state: State<'_, Shared>, id: String) -> Result<(), UiError> {
    run(&state, "remove_account", move |s| {
        let sw = s.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut f = sw.store().load()?;
        f.remove(&id)?;
        sw.store().save(&f)
    })
    .await
}

#[tauri::command]
pub async fn set_main(state: State<'_, Shared>, id: String, main: bool) -> Result<(), UiError> {
    run(&state, "set_main", move |s| {
        let sw = s.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut f = sw.store().load()?;
        f.set_main(&id, main)?;
        sw.store().save(&f)
    })
    .await
}

/// Only called while the eye icon is held down.
#[tauri::command]
pub async fn reveal_password(state: State<'_, Shared>, id: String) -> Result<Option<String>, UiError> {
    run(&state, "reveal_password", move |s| {
        Ok(s.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner).store().load()?.get(&id).and_then(|a| a.password.clone()))
    })
    .await
}

#[tauri::command]
pub async fn copy_secret(app: AppHandle, state: State<'_, Shared>, id: String, field: String) -> Result<(), UiError> {
    run(&state, "copy_secret", move |s| {
        let f = s.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner).store().load()?;
        let a = f.get(&id).ok_or_else(|| anyhow::anyhow!("Không tìm thấy acc"))?;
        let (value, is_password) = match field.as_str() {
            "username" => (a.username.clone(), false),
            "password" => (a.password.clone(), true),
            _ => anyhow::bail!("unknown field"),
        };
        let value = value.ok_or_else(|| anyhow::anyhow!("Chưa lưu thông tin này"))?;
        // Passwords skip Windows clipboard history and cloud sync.
        let private = is_password && carrier_core::clipboard::copy_private(&value)?;
        if !private {
            app.clipboard().write_text(value.clone())?;
        }
        if is_password {
            std::thread::spawn(move || {
                std::thread::sleep(CLIPBOARD_CLEAR);
                if app.clipboard().read_text().ok().as_deref() == Some(value.as_str()) {
                    let _ = app.clipboard().clear();
                }
            });
        }
        Ok(())
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupInfo {
    has_live_session: bool,
    accounts_empty: bool,
    unreadable: bool,
}

#[tauri::command]
pub async fn startup_info(state: State<'_, Shared>) -> Result<StartupInfo, UiError> {
    run(&state, "startup_info", |s| {
        let sw = s.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let live = sw.client().read_session()?.is_some_and(|s| carrier_core::shop::session::is_session(&s));
        Ok(match sw.store().load() {
            Ok(f) => StartupInfo { has_live_session: live, accounts_empty: f.accounts.is_empty(), unreadable: false },
            Err(StoreError::Unreadable(_)) => StartupInfo { has_live_session: live, accounts_empty: false, unreadable: true },
            Err(e) => return Err(e.into()),
        })
    })
    .await
}

#[tauri::command]
pub async fn import_current(state: State<'_, Shared>, label: String) -> Result<Option<String>, UiError> {
    run(&state, "import_current", move |s| s.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner).import_current(&label)).await
}

#[tauri::command]
pub async fn mark_needs_relogin(state: State<'_, Shared>, id: String) -> Result<(), UiError> {
    run(&state, "mark_needs_relogin", move |s| s.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner).mark_needs_relogin(&id)).await
}

#[tauri::command]
pub async fn add_account(
    state: State<'_, Shared>,
    label: String,
    username: Option<String>,
    password: Option<String>,
) -> Result<String, UiError> {
    let st = state.inner().clone();
    spawn(move || {
        let _switching = crate::shop_commands::begin_switch(&st)?;
        restore_first(&st, false)?;
        let res = st.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner).begin_add(&label, username, password);
        res.map_err(|e| switch_err(&st, "add_account", e))
    })
    .await
}

#[tauri::command]
pub async fn logout_riot(state: State<'_, Shared>) -> Result<(), UiError> {
    let st = state.inner().clone();
    spawn(move || {
        let _switching = crate::shop_commands::begin_switch(&st)?;
        restore_first(&st, false)?;
        let res = st.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner).logout();
        res.map_err(|e| switch_err(&st, "logout", e))
    })
    .await
}

/// Spec §5.2 step 1–2: block while a game runs, then give settings back to
/// the account that is leaving (unless the user chose to skip it).
fn restore_first(st: &AppState, force_without_restore: bool) -> Result<(), UiError> {
    // Bind first: the switcher lock must be released before building an error
    // (ui_error locks the switcher again to collect secrets for redaction).
    let running = st.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner).client().running_game();
    if let Some(g) = running {
        return Err(switch_err(st, "switch", SwitchError::GameRunning(g)));
    }
    let carrier = st.carrier.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let status = carrier.status();
    if !status.can_restore {
        return Ok(());
    }
    match carrier.restore() {
        Err(e) if !force_without_restore => {
            let mut err = ui_error(st, "restore_before_switch", "restoreFailed", &e);
            err.message = status.account.unwrap_or_default();
            Err(err)
        }
        _ => Ok(()),
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ApplyResult {
    ok: bool,
    name: Option<String>,
    error: Option<UiError>,
}

#[tauri::command]
pub async fn switch_account(
    app: AppHandle,
    state: State<'_, Shared>,
    id: String,
    force_without_restore: bool,
) -> Result<(), UiError> {
    let st = state.inner().clone();
    spawn(move || {
        let _switching = crate::shop_commands::begin_switch(&st)?;
        restore_first(&st, force_without_restore)?;
        let cfg = st.config.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let launch = match cfg.after_login {
            AfterLogin::None => None,
            AfterLogin::Valorant => Some(Game::Valorant),
            AfterLogin::League => Some(Game::League),
        };
        let res = st.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner).switch_to(&id, launch);
        res.map_err(|e| switch_err(&st, "switch", e))?;
        let is_main = {
            let sw = st.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            sw.store().load().ok().and_then(|f| f.get(&id).map(|a| a.is_main)).unwrap_or(false)
        };
        if launch == Some(Game::Valorant) && cfg.apply_settings && !is_main {
            let st = st.clone();
            std::thread::spawn(move || apply_when_ready(app, st));
        }
        Ok(())
    })
    .await
}

/// After-login option: wait for Valorant's API (≤ 2 min) then apply my settings.
fn apply_when_ready(app: AppHandle, st: Shared) {
    let start = Instant::now();
    // Give Riot Client time to restart so we don't read the previous session's API.
    std::thread::sleep(Duration::from_secs(5));
    while start.elapsed() < APPLY_WAIT {
        let ready = st.carrier.lock().unwrap_or_else(std::sync::PoisonError::into_inner).status().can_apply;
        if ready {
            let res = st.carrier.lock().unwrap_or_else(std::sync::PoisonError::into_inner).apply();
            let payload = match res {
                Ok(name) => ApplyResult { ok: true, name: Some(name), error: None },
                Err(e) => ApplyResult { ok: false, name: None, error: Some(ui_error(&st, "apply_after_login", "other", &e)) },
            };
            let _ = app.emit("apply-result", payload);
            return;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    let e = anyhow::anyhow!("Valorant chưa sẵn sàng sau 2 phút — bấm Áp settings bằng tay");
    let _ = app.emit("apply-result", ApplyResult { ok: false, name: None, error: Some(ui_error(&st, "apply_after_login", "other", &e)) });
}

// ---------- config ----------

#[tauri::command]
pub async fn get_config(state: State<'_, Shared>) -> Result<AppConfig, UiError> {
    run(&state, "get_config", |s| Ok(s.config.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone())).await
}

#[tauri::command]
pub async fn set_config(app: AppHandle, state: State<'_, Shared>, config: AppConfig) -> Result<(), UiError> {
    run(&state, "set_config", move |s| {
        save_config(&s.paths.config, &config)?;
        let en = config.lang == carrier_core::config::Lang::En;
        *s.config.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = config;
        crate::retranslate_tray(&app, en);
        Ok(())
    })
    .await
}
