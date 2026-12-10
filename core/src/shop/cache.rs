//! Last-read shop per account (`shop-cache.json`) and the daily reset
//! (00:00 UTC = 07:00 Vietnam). Holds only public offer ids/prices.

pub use chrono::{DateTime, Utc};
use chrono::{Duration, TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub skin_level_id: String,
    pub cost_vp: u32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CachedShop {
    pub offers: Vec<Offer>,
    pub read_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ShopCache {
    pub by_account: BTreeMap<String, CachedShop>,
}

impl ShopCache {
    /// Missing or unreadable → empty (it is only a cache).
    pub fn load(path: &Path) -> ShopCache {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Forget accounts that no longer exist.
    pub fn retain_accounts(&mut self, ids: &[String]) {
        self.by_account.retain(|k, _| ids.contains(k));
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

pub fn last_reset(now: DateTime<Utc>) -> DateTime<Utc> {
    let d = now.date_naive();
    Utc.from_utc_datetime(&d.and_hms_opt(0, 0, 0).expect("midnight"))
}

pub fn next_reset(now: DateTime<Utc>) -> DateTime<Utc> {
    last_reset(now) + Duration::days(1)
}

pub fn is_stale(read_at: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    read_at < last_reset(now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn t(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn last_reset_is_midnight_utc() {
        assert_eq!(last_reset(t("2026-12-10T16:30:00Z")), Utc.with_ymd_and_hms(2026, 12, 10, 0, 0, 0).unwrap());
    }

    #[test]
    fn next_reset_is_next_midnight() {
        assert_eq!(next_reset(t("2026-12-10T16:30:00Z")), t("2026-12-11T00:00:00Z"));
    }

    #[test]
    fn stale_when_read_before_reset() {
        assert!(is_stale(t("2026-12-09T23:59:00Z"), t("2026-12-10T00:01:00Z")));
    }

    #[test]
    fn fresh_same_day() {
        assert!(!is_stale(t("2026-12-10T00:00:00Z"), t("2026-12-10T23:00:00Z")));
    }

    #[test]
    fn load_corrupt_gives_empty() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("shop-cache.json");
        std::fs::write(&p, "{nope").unwrap();
        assert_eq!(ShopCache::load(&p), ShopCache::default());
        assert_eq!(ShopCache::load(&d.path().join("missing.json")), ShopCache::default());
    }

    #[test]
    fn retain_drops_deleted_accounts() {
        let mut c = ShopCache::default();
        for id in ["a", "b"] {
            c.by_account.insert(id.into(), CachedShop { offers: vec![], read_at: t("2026-12-10T01:00:00Z") });
        }
        c.retain_accounts(&["b".to_string()]);
        assert_eq!(c.by_account.keys().collect::<Vec<_>>(), vec!["b"]);
    }

    #[test]
    fn save_load_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("shop-cache.json");
        let mut c = ShopCache::default();
        c.by_account.insert(
            "a1".into(),
            CachedShop { offers: vec![Offer { skin_level_id: "s1".into(), cost_vp: 1775 }], read_at: t("2026-12-10T01:00:00Z") },
        );
        c.save(&p).unwrap();
        assert_eq!(ShopCache::load(&p), c);
    }
}
