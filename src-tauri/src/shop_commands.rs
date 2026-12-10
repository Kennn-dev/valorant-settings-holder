//! v3 Shop tab commands. Sessions stay in core; only `ShopView`s leave.
use crate::app_state::{AppState, Shared};
use crate::commands::{error_kind, spawn};
use crate::errors::{ui_error, UiError};
use carrier_core::config::Lang;
use carrier_core::shop::cache::{next_reset, CachedShop, ShopCache, Utc};
use carrier_core::shop::catalog::{fetch_catalog, Catalog};
use carrier_core::shop::reader::{read_shop, ShopError};
use carrier_core::shop::view::{build_views, covers, ShopView};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShopList {
    pub next_reset: String,
    pub accounts: Vec<ShopView>,
}

fn language(st: &AppState) -> &'static str {
    match st.config.lock().unwrap().lang {
        Lang::Vi => "vi-VN",
        Lang::En => "en-US",
    }
}

/// Cached catalogue in the current language; fetched when missing, or when
/// `need` lists skins it does not know (new patch). Network errors keep the
/// old one (names then show as "?").
fn catalog(st: &AppState, need: &[CachedShop]) -> Option<Catalog> {
    let lang = language(st);
    let cached = Catalog::load(&st.paths.skin_catalog).filter(|c| c.language == lang);
    let fresh_enough = cached.as_ref().is_some_and(|c| need.iter().all(|s| covers(c, &s.offers)));
    if fresh_enough {
        return cached;
    }
    match fetch_catalog(lang) {
        Ok(c) => {
            let _ = c.save(&st.paths.skin_catalog);
            Some(c)
        }
        Err(e) => {
            st.log.line("WARN", "skin_catalog", &format!("{e:#}"));
            cached
        }
    }
}

fn list(st: &AppState) -> anyhow::Result<ShopList> {
    let f = st.switcher.lock().unwrap().store().load()?;
    let _guard = st.shop_cache.lock().unwrap();
    let cache = ShopCache::load(&st.paths.shop_cache);
    let need: Vec<CachedShop> = cache.by_account.values().cloned().collect();
    let cat = catalog(st, &need);
    let now = Utc::now();
    Ok(ShopList { next_reset: next_reset(now).to_rfc3339(), accounts: build_views(&f, &cache, cat.as_ref(), now) })
}

#[tauri::command]
pub async fn shop_list(state: State<'_, Shared>) -> Result<ShopList, UiError> {
    let st = state.inner().clone();
    spawn(move || list(&st).map_err(|e| ui_error(&st, "shop_list", error_kind(&e), &e))).await
}

/// Reads one account's shop now. A rejected or missing session is not an
/// error: the returned view says "needsRelogin"/"never".
#[tauri::command]
pub async fn shop_refresh(app: AppHandle, state: State<'_, Shared>, id: String) -> Result<ShopView, UiError> {
    let st = state.inner().clone();
    spawn(move || {
        // Bind first: the switcher lock must be released before ui_error.
        let res = {
            let sw = st.switcher.lock().unwrap();
            read_shop(&*sw, &st.shop_api, &id)
        };
        match res {
            Ok(offers) => {
                let _guard = st.shop_cache.lock().unwrap();
                let mut cache = ShopCache::load(&st.paths.shop_cache);
                cache.by_account.insert(id.clone(), CachedShop { offers, read_at: Utc::now() });
                if let Err(e) = cache.save(&st.paths.shop_cache) {
                    st.log.line("WARN", "shop_cache", &format!("{e:#}"));
                }
            }
            Err(ShopError::NoSession) | Err(ShopError::SessionRejected) => {
                let _ = app.emit("accounts-changed", ());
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
