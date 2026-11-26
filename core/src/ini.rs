//! Local graphics settings: `<config_root>\<puuid>-<region>\Windows\GameUserSettings.ini`.
use std::path::PathBuf;

pub trait IniStore {
    fn read(&self, puuid: &str) -> anyhow::Result<Option<String>>;
    /// Returns `Ok(false)` (and writes nothing) when the account has no
    /// config folder on this PC yet.
    fn write(&self, puuid: &str, content: &str) -> anyhow::Result<bool>;
}

pub struct FsIniStore {
    config_root: PathBuf,
}

impl FsIniStore {
    pub fn new(config_root: PathBuf) -> Self {
        Self { config_root }
    }

    fn ini_path(&self, puuid: &str) -> Option<PathBuf> {
        let prefix = format!("{puuid}-");
        std::fs::read_dir(&self.config_root)
            .ok()?
            .filter_map(Result::ok)
            .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .find(|e| e.file_name().to_string_lossy().starts_with(&prefix))
            .map(|e| e.path().join("Windows").join("GameUserSettings.ini"))
    }
}

impl IniStore for FsIniStore {
    fn read(&self, puuid: &str) -> anyhow::Result<Option<String>> {
        match self.ini_path(puuid) {
            Some(p) if p.exists() => Ok(Some(std::fs::read_to_string(p)?)),
            _ => Ok(None),
        }
    }

    fn write(&self, puuid: &str, content: &str) -> anyhow::Result<bool> {
        let Some(p) = self.ini_path(puuid) else {
            return Ok(false);
        };
        let Some(dir) = p.parent() else { return Ok(false) };
        if !dir.exists() {
            return Ok(false);
        }
        std::fs::write(p, content)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_reads_account_dir() {
        let dir = tempfile::tempdir().unwrap();
        let win = dir.path().join("abc-ap").join("Windows");
        std::fs::create_dir_all(&win).unwrap();
        std::fs::write(win.join("GameUserSettings.ini"), "[x]\na=1").unwrap();
        std::fs::create_dir_all(dir.path().join("abcd-ap").join("Windows")).unwrap();
        let ini = FsIniStore::new(dir.path().to_path_buf());
        assert_eq!(ini.read("abc").unwrap().as_deref(), Some("[x]\na=1"));
        assert!(ini.write("abc", "[x]\na=2").unwrap());
        assert_eq!(std::fs::read_to_string(win.join("GameUserSettings.ini")).unwrap(), "[x]\na=2");
    }

    #[test]
    fn missing_account_dir_is_none_and_write_is_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let ini = FsIniStore::new(dir.path().to_path_buf());
        assert!(ini.read("zzz").unwrap().is_none());
        assert!(!ini.write("zzz", "data").unwrap());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
