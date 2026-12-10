//! Skin names and icons from valorant-api.com (public, no auth), cached on
//! disk (`skin-catalog.json`) per game version and language.

use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

const API: &str = "https://valorant-api.com/v1";

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SkinInfo {
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Catalog {
    pub version: String,
    pub language: String,
    /// Key: skin level uuid, lowercase.
    pub skins: HashMap<String, SkinInfo>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Level {
    uuid: String,
    display_name: String,
    display_icon: Option<String>,
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: T,
}

pub fn parse_skinlevels(json: &str, version: &str, language: &str) -> anyhow::Result<Catalog> {
    let env: Envelope<Vec<Level>> = serde_json::from_str(json).context("skin list format")?;
    let skins = env
        .data
        .into_iter()
        .map(|l| (l.uuid.to_lowercase(), SkinInfo { name: l.display_name, icon: l.display_icon }))
        .collect();
    Ok(Catalog { version: version.to_string(), language: language.to_string(), skins })
}

impl Catalog {
    pub fn info(&self, id: &str) -> Option<&SkinInfo> {
        self.skins.get(&id.to_lowercase())
    }

    pub fn load(path: &Path) -> Option<Catalog> {
        serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_string(self)?)?;
        Ok(())
    }
}

/// Download a new catalogue? Always when missing or in another language;
/// for unknown skin ids only once per app run (valorant-api.com can lag a
/// patch, and every refetch is a full download).
pub fn should_fetch(cached: Option<&Catalog>, language: &str, need_ids: &[String], tried_this_run: bool) -> bool {
    match cached {
        None => true,
        Some(c) if c.language != language => true,
        Some(c) => !tried_this_run && need_ids.iter().any(|id| c.info(id).is_none()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameVersion {
    pub riot_client_version: String,
}

pub(crate) fn http() -> anyhow::Result<reqwest::blocking::Client> {
    Ok(reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(10)).build()?)
}

/// Current game client version (also needed by the store request).
pub fn fetch_version() -> anyhow::Result<String> {
    let v: Envelope<GameVersion> = http()?.get(format!("{API}/version")).send()?.error_for_status()?.json()?;
    Ok(v.data.riot_client_version)
}

/// `language`: "vi-VN" or "en-US".
pub fn fetch_catalog(language: &str) -> anyhow::Result<Catalog> {
    let version = fetch_version()?;
    let body = http()?
        .get(format!("{API}/weapons/skinlevels?language={language}"))
        .send()?
        .error_for_status()?
        .text()?;
    parse_skinlevels(&body, &version, language)
}

#[cfg(test)]
mod tests {
    use super::*;

    const J: &str = r#"{"status":200,"data":[
      {"uuid":"AAA-1","displayName":"Prime Vandal","displayIcon":"https://media.valorant-api.com/x.png"},
      {"uuid":"bbb-2","displayName":"Reaver Knife","displayIcon":null}
    ]}"#;

    #[test]
    fn parses_two_skins() {
        let c = parse_skinlevels(J, "v1", "vi-VN").unwrap();
        assert_eq!(c.skins.len(), 2);
        assert_eq!(c.version, "v1");
        assert_eq!(c.info("aaa-1").unwrap().name, "Prime Vandal");
        assert_eq!(c.info("bbb-2").unwrap().icon, None);
    }

    #[test]
    fn info_is_case_insensitive() {
        let c = parse_skinlevels(J, "v1", "vi-VN").unwrap();
        assert!(c.info("BBB-2").is_some());
    }

    #[test]
    fn missing_id_is_none() {
        let c = parse_skinlevels(J, "v1", "vi-VN").unwrap();
        assert!(c.info("zzz").is_none());
    }

    #[test]
    fn refetch_missing_skins_only_once() {
        let c = parse_skinlevels(J, "v1", "vi-VN").unwrap();
        let known = ["aaa-1".to_string()];
        let unknown = ["zzz".to_string()];
        assert!(should_fetch(None, "vi-VN", &known, true), "no catalogue: always");
        assert!(should_fetch(Some(&c), "en-US", &known, true), "other language: always");
        assert!(!should_fetch(Some(&c), "vi-VN", &known, false));
        assert!(should_fetch(Some(&c), "vi-VN", &unknown, false));
        assert!(!should_fetch(Some(&c), "vi-VN", &unknown, true), "already tried this run");
    }

    #[test]
    fn roundtrip_disk() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("skin-catalog.json");
        let c = parse_skinlevels(J, "v1", "en-US").unwrap();
        c.save(&p).unwrap();
        assert_eq!(Catalog::load(&p), Some(c));
        assert_eq!(Catalog::load(&d.path().join("none.json")), None);
    }
}
