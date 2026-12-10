//! What the Shop tab may see: names, icons, prices, times. Never sessions.

use super::cache::{is_stale, Offer, ShopCache};
use super::catalog::Catalog;
use crate::accounts::{AccountsFile, SessionState};
pub use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum ShopState {
    /// Today's shop is cached.
    Ok,
    /// Has a session; cache missing or from before today's reset.
    Stale,
    Never,
    NeedsRelogin,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TierView {
    pub name: String,
    /// CSS hex for the tile background, like the in-game store.
    pub color: String,
    pub icon: Option<String>,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OfferView {
    pub name: String,
    pub icon: Option<String>,
    pub cost_vp: u32,
    pub tier: Option<TierView>,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ShopView {
    pub account_id: String,
    pub label: String,
    pub state: ShopState,
    pub read_at: Option<String>,
    pub offers: Vec<OfferView>,
}

pub fn offer_views(offers: &[Offer], catalog: Option<&Catalog>) -> Vec<OfferView> {
    offers
        .iter()
        .map(|o| {
            let info = catalog.and_then(|c| c.info(&o.skin_level_id));
            OfferView {
                name: info.map_or_else(|| "?".to_string(), |i| i.name.clone()),
                icon: info.and_then(|i| i.icon.clone()),
                cost_vp: o.cost_vp,
                tier: catalog.and_then(|c| c.tier_of(&o.skin_level_id)).map(|t| TierView {
                    name: t.name.clone(),
                    color: t.color.clone(),
                    icon: t.icon.clone(),
                }),
            }
        })
        .collect()
}

/// True when every offer has a name in the catalogue.
pub fn covers(catalog: &Catalog, offers: &[Offer]) -> bool {
    offers.iter().all(|o| catalog.info(&o.skin_level_id).is_some())
}

pub fn build_views(f: &AccountsFile, cache: &ShopCache, catalog: Option<&Catalog>, now: DateTime<Utc>) -> Vec<ShopView> {
    f.accounts
        .iter()
        .map(|a| {
            let cached = cache.by_account.get(&a.id);
            let state = match a.session_state() {
                SessionState::Never => ShopState::Never,
                SessionState::NeedsRelogin => ShopState::NeedsRelogin,
                SessionState::Ready => match cached {
                    Some(c) if !is_stale(c.read_at, now) => ShopState::Ok,
                    _ => ShopState::Stale,
                },
            };
            ShopView {
                account_id: a.id.clone(),
                label: a.label.clone(),
                state,
                read_at: cached.map(|c| c.read_at.to_rfc3339()),
                offers: cached.map(|c| offer_views(&c.offers, catalog)).unwrap_or_default(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::AccountsFile;
    use crate::shop::cache::{CachedShop, Offer};
    use crate::shop::catalog::parse_catalog;

    fn t(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    fn setup() -> (AccountsFile, ShopCache, Catalog, [String; 4]) {
        let mut f = AccountsFile::default();
        let ok = f.add("Ok", None, None).unwrap();
        let old = f.add("Old", None, None).unwrap();
        let never = f.add("Never", None, None).unwrap();
        let bad = f.add("Bad", None, None).unwrap();
        for id in [&ok, &old, &bad] {
            f.get_mut(id).unwrap().session = Some("S".into());
        }
        f.get_mut(&bad).unwrap().needs_relogin = true;
        let mut c = ShopCache::default();
        let offers = vec![Offer { skin_level_id: "AAA-1".into(), cost_vp: 1775 }, Offer { skin_level_id: "new".into(), cost_vp: 875 }];
        c.by_account.insert(ok.clone(), CachedShop { offers: offers.clone(), read_at: t("2026-12-10T01:00:00Z") });
        c.by_account.insert(old.clone(), CachedShop { offers, read_at: t("2026-12-09T01:00:00Z") });
        let cat = parse_catalog(
            r#"{"data":[{"displayName":"Prime Vandal","contentTierUuid":"t-p","displayIcon":null,"levels":[{"uuid":"aaa-1","displayIcon":"i.png"}]}]}"#,
            r#"{"data":[{"uuid":"t-p","devName":"Premium","rank":2,"highlightColor":"d1548dff","displayIcon":"p.png"}]}"#,
            "v",
            "vi-VN",
        )
        .unwrap();
        (f, c, cat, [ok, old, never, bad])
    }

    #[test]
    fn states_follow_cache_and_session() {
        let (f, c, cat, ids) = setup();
        let v = build_views(&f, &c, Some(&cat), t("2026-12-10T10:00:00Z"));
        let st: Vec<_> = v.iter().map(|x| x.state).collect();
        assert_eq!(st, vec![ShopState::Ok, ShopState::Stale, ShopState::Never, ShopState::NeedsRelogin]);
        assert_eq!(v[0].account_id, ids[0]);
        assert!(v[1].read_at.is_some(), "stale still shows yesterday's shop");
    }

    #[test]
    fn unknown_skin_gets_fallback_name() {
        let (f, c, cat, _) = setup();
        let v = build_views(&f, &c, Some(&cat), t("2026-12-10T10:00:00Z"));
        assert_eq!(v[0].offers[0].name, "Prime Vandal");
        assert_eq!(v[0].offers[0].icon.as_deref(), Some("i.png"));
        assert_eq!(v[0].offers[0].cost_vp, 1775);
        assert_eq!(v[0].offers[1].name, "?");
        assert_eq!(v[0].offers[1].tier, None);
        assert!(!covers(&cat, &c.by_account[&v[0].account_id].offers));
    }

    #[test]
    fn offer_carries_tier_color_and_icon() {
        let (f, c, cat, _) = setup();
        let v = build_views(&f, &c, Some(&cat), t("2026-12-10T10:00:00Z"));
        assert_eq!(v[0].offers[0].tier, Some(TierView { name: "Premium".into(), color: "#d1548d".into(), icon: Some("p.png".into()) }));
    }

    #[test]
    fn view_json_has_no_session() {
        let (f, c, cat, _) = setup();
        let json = serde_json::to_string(&build_views(&f, &c, Some(&cat), t("2026-12-10T10:00:00Z"))).unwrap();
        assert!(!json.contains("\"S\""));
        assert!(json.contains("\"costVp\":1775"));
        assert!(json.contains("\"needsRelogin\""));
    }
}
