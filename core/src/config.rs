//! App preferences (`config.json`): theme, language, what to do after login.
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Vi,
    En,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum AfterLogin {
    #[default]
    None,
    Valorant,
    League,
}

/// Tab shown when the app opens (the last one used).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Tab {
    #[default]
    Shop,
    Accounts,
    Settings,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub theme: Theme,
    pub lang: Lang,
    pub after_login: AfterLogin,
    pub apply_settings: bool,
    pub last_tab: Tab,
}

/// Missing or unreadable file → defaults.
pub fn load_config(path: &Path) -> AppConfig {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_config(path: &Path, c: &AppConfig) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(c)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let c = load_config(&dir.path().join("config.json"));
        assert_eq!(c, AppConfig::default());
        assert_eq!(c.theme, Theme::Dark);
        assert_eq!(c.lang, Lang::Vi);
        assert_eq!(c.after_login, AfterLogin::None);
        assert!(!c.apply_settings);
    }

    #[test]
    fn old_config_defaults_last_tab_to_shop() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.json");
        std::fs::write(&p, r#"{"theme":"light","lang":"en","afterLogin":"none","applySettings":false}"#).unwrap();
        let c = load_config(&p);
        assert_eq!(c.theme, Theme::Light);
        assert_eq!(c.last_tab, Tab::Shop);
    }

    #[test]
    fn config_corrupt_falls_back_to_default() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.json");
        std::fs::write(&p, "{nope").unwrap();
        assert_eq!(load_config(&p), AppConfig::default());
    }

    #[test]
    fn config_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.json");
        let c = AppConfig { theme: Theme::Light, lang: Lang::En, after_login: AfterLogin::Valorant, apply_settings: true, last_tab: Tab::Settings };
        save_config(&p, &c).unwrap();
        assert_eq!(load_config(&p), c);
        let raw = std::fs::read_to_string(&p).unwrap();
        assert!(raw.contains("\"afterLogin\": \"valorant\""), "{raw}");
    }
}
