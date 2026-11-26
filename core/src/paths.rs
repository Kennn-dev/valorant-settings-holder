use std::path::{Path, PathBuf};

/// Layout of the app's data directory (`%AppData%\valorant-settings-carrier\`).
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    pub my_settings: PathBuf,
    pub backups_dir: PathBuf,
    pub config: PathBuf,
}

impl AppPaths {
    pub fn under(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            my_settings: root.join("my-settings.json"),
            backups_dir: root.join("backups"),
            config: root.join("config.json"),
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
    }
}
