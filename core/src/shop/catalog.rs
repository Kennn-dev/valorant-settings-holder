//! Skin names, icons and content tiers from valorant-api.com (public, no
//! auth), cached on disk (`skin-catalog.json`) per game version and language.
use anyhow::Context;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

const API: &str = "https://valorant-api.com/v1";
/// Bump when the cached shape changes so old caches are refetched.
pub const CATALOG_SCHEMA: u32 = 2;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SkinInfo {
    pub name: String,
    pub icon: Option<String>,
    /// Content tier uuid, lowercase.
    #[serde(default)]
    pub tier: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct TierInfo {
    /// Short name: Select, Deluxe, Premium, Exclusive, Ultra.
    pub name: String,
    /// CSS hex, e.g. "#d1548d".
    pub color: String,
    pub icon: Option<String>,
    pub rank: u32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Catalog {
    pub version: String,
    pub language: String,
    /// Key: skin level uuid, lowercase.
    pub skins: HashMap<String, SkinInfo>,
    /// Key: content tier uuid, lowercase.
    #[serde(default)]
    pub tiers: HashMap<String, TierInfo>,
    #[serde(default)]
    pub schema: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Level {
    uuid: String,
    display_icon: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Skin {
    display_name: String,
    content_tier_uuid: Option<String>,
    display_icon: Option<String>,
    #[serde(default)]
    levels: Vec<Level>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tier {
    uuid: String,
    dev_name: Option<String>,
    display_name: Option<String>,
    #[serde(default)]
    rank: u32,
    highlight_color: Option<String>,
    display_icon: Option<String>,
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: T,
}

fn css_hex(rgba: &str) -> String {
    let h = rgba.trim_start_matches('#');
    format!("#{}", h.chars().take(6).collect::<String>().to_lowercase())
}

pub fn parse_catalog(skins_json: &str, tiers_json: &str, version: &str, language: &str) -> anyhow::Result<Catalog> {
    let skins: Envelope<Vec<Skin>> = serde_json::from_str(skins_json).context("skin list format")?;
    let tiers: Envelope<Vec<Tier>> = serde_json::from_str(tiers_json).context("tier list format")?;
    let mut map = HashMap::new();
    for s in skins.data {
        let tier = s.content_tier_uuid.map(|t| t.to_lowercase());
        for l in s.levels {
            map.insert(
                l.uuid.to_lowercase(),
                SkinInfo { name: s.display_name.clone(), icon: l.display_icon.or_else(|| s.display_icon.clone()), tier: tier.clone() },
            );
        }
    }
    let tiers = tiers
        .data
        .into_iter()
        .map(|t| {
            let name = t.dev_name.or(t.display_name).unwrap_or_default();
            let color = t.highlight_color.as_deref().map(css_hex).unwrap_or_else(|| "#8b97a5".into());
            (t.uuid.to_lowercase(), TierInfo { name, color, icon: t.display_icon, rank: t.rank })
        })
        .collect();
    Ok(Catalog { version: version.into(), language: language.into(), skins: map, tiers, schema: CATALOG_SCHEMA })
}

impl Catalog {
    pub fn info(&self, id: &str) -> Option<&SkinInfo> {
        self.skins.get(&id.to_lowercase())
    }

    pub fn tier_of(&self, id: &str) -> Option<&TierInfo> {
        self.info(id)?.tier.as_ref().and_then(|t| self.tiers.get(t))
    }

    pub fn load(path: &Path) -> Option<Catalog> {
        serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Write then rename: a cut-off write never leaves a broken file.
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

/// Wait this long after a failed download before trying again.
pub const RETRY_AFTER_SECS: i64 = 300;

/// Download attempts this app run, for one language.
#[derive(Default, Clone, Debug)]
pub struct FetchGate {
    last_attempt: Option<DateTime<Utc>>,
    /// A refetch for unknown skin ids already happened this run.
    tried_missing: bool,
}

impl FetchGate {
    /// Note an attempt; `had` is the usable catalogue we already had (if any).
    pub fn record(&mut self, had: Option<&Catalog>, now: DateTime<Utc>) {
        self.last_attempt = Some(now);
        if had.is_some() {
            self.tried_missing = true;
        }
    }
}

/// Download a new catalogue? Never within 5 minutes of the last attempt.
/// Otherwise always when missing or older shape; for unknown skin ids only
/// once per app run (valorant-api.com can lag a patch, and every download is
/// several MB).
pub fn should_fetch(cached: Option<&Catalog>, language: &str, need_ids: &[String], gate: &FetchGate, now: DateTime<Utc>) -> bool {
    if gate.last_attempt.is_some_and(|t| (now - t).num_seconds() < RETRY_AFTER_SECS) {
        return false;
    }
    match cached {
        None => true,
        Some(c) if c.language != language || c.schema < CATALOG_SCHEMA => true,
        Some(c) => !gate.tried_missing && need_ids.iter().any(|id| c.info(id).is_none()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameVersion {
    pub riot_client_version: String,
}

pub(crate) fn http() -> anyhow::Result<reqwest::blocking::Client> {
    http_with(10)
}

fn http_with(secs: u64) -> anyhow::Result<reqwest::blocking::Client> {
    Ok(reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(secs)).build()?)
}

/// Current game client version (also needed by the store request).
pub fn fetch_version() -> anyhow::Result<String> {
    let v: Envelope<GameVersion> = http()?.get(format!("{API}/version")).send()?.error_for_status()?.json()?;
    Ok(v.data.riot_client_version)
}

/// The skin list is several MB: a slow line needs more than the API timeout.
fn get_text(path: &str) -> anyhow::Result<String> {
    Ok(http_with(60)?.get(format!("{API}{path}")).send()?.error_for_status()?.text()?)
}

/// `language`: "vi-VN" or "en-US".
pub fn fetch_catalog(language: &str) -> anyhow::Result<Catalog> {
    let version = fetch_version()?;
    let skins = get_text(&format!("/weapons/skins?language={language}"))?;
    let tiers = get_text("/contenttiers")?;
    parse_catalog(&skins, &tiers, &version, language)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SKINS: &str = r#"{"status":200,"data":[
      {"uuid":"s-1","displayName":"Prime Vandal","contentTierUuid":"T-PREM","displayIcon":null,
       "levels":[{"uuid":"AAA-1","displayName":"Prime Vandal","displayIcon":"https://x/a.png"},{"uuid":"aaa-2","displayName":"Prime Vandal Level 2","displayIcon":null}]},
      {"uuid":"s-2","displayName":"Melee","contentTierUuid":null,"displayIcon":"https://x/m.png",
       "levels":[{"uuid":"bbb-2","displayName":"Melee","displayIcon":null}]}
    ]}"#;
    const TIERS: &str = r#"{"status":200,"data":[
      {"uuid":"t-prem","displayName":"Premium Edition","devName":"Premium","rank":2,"highlightColor":"d1548dff","displayIcon":"https://x/p.png"}
    ]}"#;

    fn cat() -> Catalog {
        parse_catalog(SKINS, TIERS, "v1", "vi-VN").unwrap()
    }

    #[test]
    fn parses_levels_with_skin_name_and_tier() {
        let c = cat();
        assert_eq!(c.version, "v1");
        assert_eq!(c.schema, CATALOG_SCHEMA);
        let a = c.info("aaa-1").unwrap();
        assert_eq!(a.name, "Prime Vandal");
        assert_eq!(a.icon.as_deref(), Some("https://x/a.png"));
        assert_eq!(a.tier.as_deref(), Some("t-prem"));
        assert_eq!(c.info("aaa-2").unwrap().name, "Prime Vandal", "upgrade levels keep the skin name");
    }

    #[test]
    fn level_without_icon_falls_back_to_skin_icon() {
        let c = cat();
        let m = c.info("bbb-2").unwrap();
        assert_eq!(m.icon.as_deref(), Some("https://x/m.png"));
        assert_eq!(m.tier, None);
    }

    #[test]
    fn tier_color_is_css_hex() {
        let t = cat().tier_of("AAA-1").unwrap().clone();
        assert_eq!(t, TierInfo { name: "Premium".into(), color: "#d1548d".into(), icon: Some("https://x/p.png".into()), rank: 2 });
    }

    #[test]
    fn info_is_case_insensitive_and_missing_is_none() {
        let c = cat();
        assert!(c.info("AAA-1").is_some());
        assert!(c.info("zzz").is_none());
        assert!(c.tier_of("bbb-2").is_none());
    }

    fn t(s: &str) -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&chrono::Utc)
    }

    #[test]
    fn refetch_missing_skins_only_once() {
        let c = cat();
        let now = t("2026-12-11T10:00:00Z");
        let known = ["aaa-1".to_string()];
        let unknown = ["zzz".to_string()];
        let fresh = FetchGate::default();
        assert!(should_fetch(None, "vi-VN", &known, &fresh, now), "no catalogue");
        assert!(should_fetch(Some(&c), "en-US", &known, &fresh, now), "other language");
        assert!(!should_fetch(Some(&c), "vi-VN", &known, &fresh, now));
        assert!(should_fetch(Some(&c), "vi-VN", &unknown, &fresh, now));
        let mut g = FetchGate::default();
        g.record(Some(&c), t("2026-12-11T09:00:00Z"));
        assert!(!should_fetch(Some(&c), "vi-VN", &unknown, &g, now), "already tried this run");
    }

    #[test]
    fn failed_download_backs_off_five_minutes() {
        let mut g = FetchGate::default();
        g.record(None, t("2026-12-11T10:00:00Z"));
        assert!(!should_fetch(None, "vi-VN", &[], &g, t("2026-12-11T10:04:00Z")));
        assert!(should_fetch(None, "vi-VN", &[], &g, t("2026-12-11T10:05:01Z")));
    }

    #[test]
    fn old_catalogue_without_tiers_is_refetched() {
        let mut c = cat();
        c.schema = 0;
        assert!(should_fetch(Some(&c), "vi-VN", &["aaa-1".to_string()], &FetchGate::default(), t("2026-12-11T10:00:00Z")));
        let old: Catalog = serde_json::from_str(r#"{"version":"v","language":"vi-VN","skins":{"x":{"name":"n","icon":null}}}"#).unwrap();
        assert_eq!(old.schema, 0);
    }

    #[test]
    fn roundtrip_disk() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("skin-catalog.json");
        let c = cat();
        c.save(&p).unwrap();
        assert_eq!(Catalog::load(&p), Some(c));
        assert_eq!(Catalog::load(&d.path().join("none.json")), None);
    }
}
