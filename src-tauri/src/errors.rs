//! Errors as the UI sees them: a kind, a short message, and copyable details
//! with every known secret redacted.
use crate::app_state::AppState;
use carrier_core::applog::{redact, ErrorDetails};
use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UiError {
    /// "gameRunning" | "restoreFailed" | "unreadableAccounts" | "clientRunning" | "other"
    pub kind: String,
    pub message: String,
    pub details: String,
}

/// Every password and session the app knows, for redaction.
fn secrets(state: &AppState) -> Vec<String> {
    let Ok(sw) = state.switcher.lock() else { return vec![] };
    let Ok(f) = sw.store().load() else { return vec![] };
    f.accounts
        .into_iter()
        .flat_map(|a| [a.password, a.session])
        .flatten()
        .collect()
}

fn windows_version() -> String {
    sysinfo::System::long_os_version().unwrap_or_else(|| "unknown".into())
}

pub fn ui_error(state: &AppState, step: &str, kind: &str, err: &anyhow::Error) -> UiError {
    let owned = secrets(state);
    let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
    let message = redact(&format!("{err:#}"), &refs);
    state.log.line("ERROR", step, &message);
    let details = ErrorDetails {
        app_version: env!("CARGO_PKG_VERSION").into(),
        windows: windows_version(),
        step: step.into(),
        message: message.clone(),
        time: chrono::Local::now().to_rfc3339(),
    };
    UiError { kind: kind.into(), message, details: details.to_text() }
}
