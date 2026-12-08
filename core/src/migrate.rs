//! One-time copy of v1 data (`valorant-settings-carrier`) into the v2 folder.
use std::path::Path;

fn has_v2_data(new_root: &Path) -> bool {
    new_root.join("my-settings.json").exists()
        || std::fs::read_dir(new_root.join("backups"))
            .map(|mut d| d.next().is_some())
            .unwrap_or(false)
}

/// Copies `my-settings.json` and `backups/*` from `old_root` when `new_root`
/// has neither. Never deletes anything. Returns whether anything was copied.
pub fn migrate_v1(old_root: &Path, new_root: &Path) -> anyhow::Result<bool> {
    if !old_root.exists() || has_v2_data(new_root) {
        return Ok(false);
    }
    let mut copied = false;
    let mine = old_root.join("my-settings.json");
    if mine.exists() {
        std::fs::create_dir_all(new_root)?;
        std::fs::copy(&mine, new_root.join("my-settings.json"))?;
        copied = true;
    }
    if let Ok(entries) = std::fs::read_dir(old_root.join("backups")) {
        let dest = new_root.join("backups");
        for entry in entries {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                std::fs::create_dir_all(&dest)?;
                std::fs::copy(entry.path(), dest.join(entry.file_name()))?;
                copied = true;
            }
        }
    }
    Ok(copied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn v1(dir: &std::path::Path) {
        fs::create_dir_all(dir.join("backups")).unwrap();
        fs::write(dir.join("my-settings.json"), "mine").unwrap();
        fs::write(dir.join("backups/p1.json"), "b1").unwrap();
    }

    #[test]
    fn migrate_copies_v1_files_once() {
        let t = tempfile::tempdir().unwrap();
        let (old, new) = (t.path().join("old"), t.path().join("new"));
        v1(&old);
        assert!(migrate_v1(&old, &new).unwrap());
        assert_eq!(fs::read_to_string(new.join("my-settings.json")).unwrap(), "mine");
        assert_eq!(fs::read_to_string(new.join("backups/p1.json")).unwrap(), "b1");
        fs::write(old.join("my-settings.json"), "changed").unwrap();
        assert!(!migrate_v1(&old, &new).unwrap());
        assert_eq!(fs::read_to_string(new.join("my-settings.json")).unwrap(), "mine");
    }

    #[test]
    fn migrate_skips_when_new_root_has_data() {
        let t = tempfile::tempdir().unwrap();
        let (old, new) = (t.path().join("old"), t.path().join("new"));
        v1(&old);
        fs::create_dir_all(new.join("backups")).unwrap();
        fs::write(new.join("backups/p9.json"), "x").unwrap();
        assert!(!migrate_v1(&old, &new).unwrap());
        assert!(!new.join("my-settings.json").exists());
    }

    #[test]
    fn migrate_never_deletes_old() {
        let t = tempfile::tempdir().unwrap();
        let (old, new) = (t.path().join("old"), t.path().join("new"));
        v1(&old);
        migrate_v1(&old, &new).unwrap();
        assert!(old.join("my-settings.json").exists());
        assert!(old.join("backups/p1.json").exists());
    }

    #[test]
    fn migrate_without_v1_is_noop() {
        let t = tempfile::tempdir().unwrap();
        assert!(!migrate_v1(&t.path().join("old"), &t.path().join("new")).unwrap());
    }
}
