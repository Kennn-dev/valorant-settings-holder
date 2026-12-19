//! On-disk state: my settings and per-account backups of the owner's settings.
use crate::paths::AppPaths;
use anyhow::Context;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

/// One complete set of settings: the server part and the local graphics INI.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Snapshot {
    pub server: Value,
    pub ini: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct MySettings {
    pub puuid: String,
    pub snapshot: Snapshot,
    /// RFC3339
    pub saved_at: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum BackupStatus {
    Pending,
    Restored,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Backup {
    pub puuid: String,
    pub display_name: String,
    pub snapshot: Snapshot,
    pub status: BackupStatus,
    pub taken_at: String,
}

pub struct Store {
    paths: AppPaths,
}

impl Store {
    pub fn new(paths: AppPaths) -> Self {
        Self { paths }
    }

    pub fn load_mine(&self) -> anyhow::Result<Option<MySettings>> {
        read_json(&self.paths.my_settings)
    }

    /// Saves my settings; the previous file is kept as `my-settings.json.prev`.
    pub fn save_mine(&self, mine: &MySettings) -> anyhow::Result<()> {
        let path = &self.paths.my_settings;
        if path.exists() {
            std::fs::copy(path, path.with_extension("json.prev"))
                .context("could not keep previous settings")?;
        }
        write_json_atomic(path, mine)
    }

    /// Keeps what my account held before my saved settings were put back on it.
    pub fn save_before_reload(&self, current: &MySettings) -> anyhow::Result<()> {
        write_json_atomic(&self.paths.before_reload, current)
    }

    pub fn load_backup(&self, puuid: &str) -> anyhow::Result<Option<Backup>> {
        read_json(&self.paths.backup(puuid))
    }

    /// Writes a backup; an existing one is first copied to `<puuid>.json.prev`.
    pub fn write_backup(&self, b: &Backup) -> anyhow::Result<()> {
        let path = self.paths.backup(&b.puuid);
        if path.exists() {
            std::fs::copy(&path, self.paths.backup_prev(&b.puuid))
                .context("could not keep previous backup")?;
        }
        write_json_atomic(&path, b)
    }

    pub fn mark_restored(&self, puuid: &str) -> anyhow::Result<()> {
        let mut b = self
            .load_backup(puuid)?
            .with_context(|| format!("no backup for {puuid}"))?;
        b.status = BackupStatus::Restored;
        write_json_atomic(&self.paths.backup(puuid), &b)
    }

    pub fn pending(&self) -> anyhow::Result<Vec<Backup>> {
        let dir = &self.paths.backups_dir;
        if !dir.exists() {
            return Ok(vec![]);
        }
        let mut out = vec![];
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            // One unreadable file must not hide every other pending warning.
            if let Ok(Some(b)) = read_json::<Backup>(&path) {
                if b.status == BackupStatus::Pending {
                    out.push(b);
                }
            }
        }
        out.sort_by(|a, b| a.puuid.cmp(&b.puuid));
        Ok(out)
    }
}

fn read_json<T: DeserializeOwned>(path: &Path) -> anyhow::Result<Option<T>> {
    match std::fs::read_to_string(path) {
        Ok(s) => Ok(Some(
            serde_json::from_str(&s).with_context(|| format!("corrupt file {}", path.display()))?,
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn write_json_atomic<T: Serialize>(path: &Path, v: &T) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(v)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::AppPaths;
    use serde_json::json;

    fn snap(n: i64) -> Snapshot {
        Snapshot { server: json!({ "n": n }), ini: Some(format!("ini{n}")) }
    }
    fn backup(puuid: &str, n: i64, status: BackupStatus) -> Backup {
        Backup {
            puuid: puuid.into(),
            display_name: format!("{puuid}#VN2"),
            snapshot: snap(n),
            status,
            taken_at: "2026-11-25T21:40:00+07:00".into(),
        }
    }

    #[test]
    fn mine_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(AppPaths::under(dir.path()));
        assert!(store.load_mine().unwrap().is_none());
        let mine = MySettings { puuid: "me".into(), snapshot: snap(1), saved_at: "2026-11-25T21:40:00+07:00".into() };
        store.save_mine(&mine).unwrap();
        assert_eq!(store.load_mine().unwrap(), Some(mine));
    }

    #[test]
    fn write_backup_keeps_prev() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::under(dir.path());
        let store = Store::new(paths.clone());
        store.write_backup(&backup("p1", 1, BackupStatus::Pending)).unwrap();
        store.write_backup(&backup("p1", 2, BackupStatus::Pending)).unwrap();
        assert_eq!(store.load_backup("p1").unwrap().unwrap().snapshot, snap(2));
        let prev: Backup = serde_json::from_str(&std::fs::read_to_string(paths.backup_prev("p1")).unwrap()).unwrap();
        assert_eq!(prev.snapshot, snap(1));
    }

    #[test]
    fn pending_lists_only_pending() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(AppPaths::under(dir.path()));
        store.write_backup(&backup("p1", 1, BackupStatus::Pending)).unwrap();
        store.write_backup(&backup("p2", 2, BackupStatus::Restored)).unwrap();
        let pending = store.pending().unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].puuid, "p1");
    }

    #[test]
    fn pending_skips_corrupt_file() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::under(dir.path());
        let store = Store::new(paths.clone());
        store.write_backup(&backup("p1", 1, BackupStatus::Pending)).unwrap();
        std::fs::write(paths.backup("broken"), "{not json").unwrap();
        let pending = store.pending().unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].puuid, "p1");
    }

    #[test]
    fn mark_restored_sets_status() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(AppPaths::under(dir.path()));
        store.write_backup(&backup("p1", 1, BackupStatus::Pending)).unwrap();
        store.mark_restored("p1").unwrap();
        assert_eq!(store.load_backup("p1").unwrap().unwrap().status, BackupStatus::Restored);
        assert!(store.pending().unwrap().is_empty());
    }
}
