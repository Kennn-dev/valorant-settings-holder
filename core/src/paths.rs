use std::path::{Path, PathBuf};

/// Folder name under `%AppData%` (v2).
pub const DATA_DIR_NAME: &str = "binh-dan-manager";
/// v1 folder name, migrated from on first run.
pub const V1_DATA_DIR_NAME: &str = "valorant-settings-carrier";

/// Layout of the app's data directory (`%AppData%\binh-dan-manager\`).
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    pub my_settings: PathBuf,
    /// What my account held right before "reload my settings" overwrote it.
    pub before_reload: PathBuf,
    pub backups_dir: PathBuf,
    pub config: PathBuf,
    pub accounts: PathBuf,
    pub logs_dir: PathBuf,
    pub shop_cache: PathBuf,
    pub skin_catalog: PathBuf,
}

impl AppPaths {
    pub fn under(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            my_settings: root.join("my-settings.json"),
            before_reload: root.join("my-settings.before-reload.json"),
            backups_dir: root.join("backups"),
            config: root.join("config.json"),
            accounts: root.join("accounts.dat"),
            logs_dir: root.join("logs"),
            shop_cache: root.join("shop-cache.json"),
            skin_catalog: root.join("skin-catalog.json"),
        }
    }

    pub fn backup(&self, puuid: &str) -> PathBuf {
        self.backups_dir.join(format!("{puuid}.json"))
    }

    pub fn backup_prev(&self, puuid: &str) -> PathBuf {
        self.backups_dir.join(format!("{puuid}.json.prev"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn paths_layout() {
        let p = AppPaths::under(Path::new("/x"));
        assert_eq!(p.root, PathBuf::from("/x"));
        assert_eq!(p.my_settings, PathBuf::from("/x/my-settings.json"));
        assert_eq!(p.backups_dir, PathBuf::from("/x/backups"));
        assert_eq!(p.backup("abc"), PathBuf::from("/x/backups/abc.json"));
        assert_eq!(p.backup_prev("abc"), PathBuf::from("/x/backups/abc.json.prev"));
        assert_eq!(p.config, PathBuf::from("/x/config.json"));
        assert_eq!(p.accounts, PathBuf::from("/x/accounts.dat"));
        assert_eq!(p.logs_dir, PathBuf::from("/x/logs"));
        assert_eq!(DATA_DIR_NAME, "binh-dan-manager");
        assert_eq!(V1_DATA_DIR_NAME, "valorant-settings-carrier");
    }
}
