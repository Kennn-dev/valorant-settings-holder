//! v3 Shop tab commands. Sessions stay in core; only `ShopView`s leave.
use crate::app_state::{AppState, Shared};
use crate::commands::{error_kind, spawn};
use crate::errors::{ui_error, UiError};
use carrier_core::config::Lang;
use carrier_core::shop::cache::{next_reset, CachedShop, ShopCache, Utc};
use carrier_core::shop::catalog::{fetch_catalog, should_fetch, Catalog};
use carrier_core::shop::reader::{read_shop, ShopError};
use carrier_core::shop::view::{build_views, ShopView};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShopList {
    pub next_reset: String,
    pub accounts: Vec<ShopView>,
}

fn language(st: &AppState) -> &'static str {
    match st.config.lock().unwrap_or_else(std::sync::PoisonError::into_inner).lang {
        Lang::Vi => "vi-VN",
        Lang::En => "en-US",
    }
}

fn catalog_path(st: &AppState, lang: &str) -> std::path::PathBuf {
    st.paths.skin_catalog.with_file_name(format!("skin-catalog-{lang}.json"))
}

/// Cached catalogue for the current language (one file per language), fetched
/// when `should_fetch` says so. Network errors keep the old one (names then
/// show as "?") and wait 5 minutes before the next attempt.
fn catalog(st: &AppState, need_ids: &[String]) -> Option<Catalog> {
    let lang = language(st);
    let path = catalog_path(st, lang);
    let cached = Catalog::load(&path).filter(|c| c.language == lang);
    let now = Utc::now();
    {
        let mut gates = st.catalog_gate.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let gate = gates.entry(lang.to_string()).or_default();
        if !should_fetch(cached.as_ref(), lang, need_ids, gate, now) {
            return cached;
        }
        gate.record(cached.as_ref(), now);
    }
    match fetch_catalog(lang) {
        Ok(c) => {
            let _ = c.save(&path);
            Some(c)
        }
        Err(e) => {
            st.log.line("WARN", "skin_catalog", &format!("{e:#}"));
            cached
        }
    }
}

fn list(st: &AppState) -> anyhow::Result<ShopList> {
    let f = st.switcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner).store().load()?;
    let ids: Vec<String> = f.accounts.iter().map(|a| a.id.clone()).collect();
    let cache = {
        let _guard = st.shop_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut cache = ShopCache::load(&st.paths.shop_cache);
        let before = cache.by_account.len();
        cache.retain_accounts(&ids);
        if cache.by_account.len() != before {
            let _ = cache.save(&st.paths.shop_cache);
        }
        cache
    };
    let need: Vec<String> =
        cache.by_account.values().flat_map(|c| c.offers.iter().map(|o| o.skin_level_id.clone())).collect();
    let cat = catalog(st, &need);
    let now = Utc::now();
    Ok(ShopList { next_reset: next_reset(now).to_rfc3339(), accounts: build_views(&f, &cache, cat.as_ref(), now) })
}

#[tauri::command]
pub async fn shop_list(state: State<'_, Shared>) -> Result<ShopList, UiError> {
    let st = state.inner().clone();
    spawn(move || list(&st).map_err(|e| ui_error(&st, "shop_list", error_kind(&e), &e))).await
}

fn busy() -> UiError {
    UiError { kind: "shopBusy".into(), message: String::new(), details: String::new() }
}

/// Refuse while a shop read holds an account's session mid-rotation.
pub(crate) fn ensure_not_rotating(st: &AppState) -> Result<(), UiError> {
    if st.rotating.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_empty() {
        Ok(())
    } else {
        Err(busy())
    }
}

/// Marks an account as mid-rotation until dropped.
struct Rotating<'a> {
    st: &'a AppState,
    id: String,
}

impl<'a> Rotating<'a> {
    fn start(st: &'a AppState, id: &str) -> Option<Self> {
        let fresh = st.rotating.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(id.to_string());
        fresh.then(|| Rotating { st, id: id.to_string() })
    }
}

impl Drop for Rotating<'_> {
    fn drop(&mut self) {
        self.st.rotating.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&self.id);
    }
}

/// Reads one account's shop now. A rejected or missing session is not an
/// error: the returned view says "needsRelogin"/"never". `stop_client`: the
/// user chose "close Riot Client and read" for the active account.
#[tauri::command]
pub async fn shop_refresh(
    app: AppHandle,
    state: State<'_, Shared>,
    id: String,
    stop_client: Option<bool>,
) -> Result<ShopView, UiError> {
    let st = state.inner().clone();
    spawn(move || {
        let res = {
            let Some(_rotating) = Rotating::start(&st, &id) else { return Err(busy()) };
            read_shop(&st.switcher, &st.shop_api, &id, stop_client.unwrap_or(false))
        };
        match res {
            Ok(offers) => {
                let _guard = st.shop_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                let mut cache = ShopCache::load(&st.paths.shop_cache);
                cache.by_account.insert(id.clone(), CachedShop { offers, read_at: Utc::now() });
                if let Err(e) = cache.save(&st.paths.shop_cache) {
                    st.log.line("WARN", "shop_cache", &format!("{e:#}"));
                }
            }
            Err(ShopError::NoSession) | Err(ShopError::SessionRejected) => {
                let _ = app.emit("accounts-changed", ());
            }
            Err(ShopError::GameRunning) => {
                return Err(UiError { kind: "gameRunningShop".into(), message: String::new(), details: String::new() })
            }
            Err(ShopError::ClientRunning) => {
                return Err(UiError { kind: "clientRunning".into(), message: String::new(), details: String::new() })
            }
            Err(ShopError::Other(e)) => return Err(ui_error(&st, "shop_refresh", error_kind(&e), &e)),
        }
        let l = list(&st).map_err(|e| ui_error(&st, "shop_refresh", error_kind(&e), &e))?;
        l.accounts
            .into_iter()
            .find(|v| v.account_id == id)
            .ok_or_else(|| ui_error(&st, "shop_refresh", "other", &anyhow::anyhow!("Không tìm thấy acc")))
    })
    .await
}
