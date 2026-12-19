//! The three user actions (save / apply / restore) and a read-only status.
//! Nothing here runs on its own: every write happens because the user clicked.
use crate::ini::IniStore;
use crate::probe::GameProbe;
use crate::riot::{RiotApi, Session};
use crate::store::{Backup, BackupStatus, MySettings, Snapshot, Store};
use anyhow::{anyhow, Context};
use serde::Serialize;

pub const MSG_NO_API: &str = "Mở Valorant để dùng";
pub const MSG_OWN_ACCOUNT: &str = "Đây là acc của bạn";
pub const MSG_NOT_SAVED: &str = "Chưa lưu settings của bạn";
pub const MSG_NOTHING_TO_RESTORE: &str = "Acc này không có settings nào cần trả";
pub const MSG_NOT_OWN_ACCOUNT: &str = "Chỉ lấy lại được trên acc của bạn";
pub const MSG_SAVE_ON_BORROWED: &str = "Acc này đang mang settings của bạn — hãy Trả lại trước, rồi lưu trên acc của bạn";

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PendingItem {
    pub puuid: String,
    pub name: String,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub api_available: bool,
    pub account: Option<String>,
    pub account_puuid: Option<String>,
    pub is_my_account: bool,
    pub game_running: bool,
    pub my_saved_at: Option<String>,
    pub pending: Vec<PendingItem>,
    pub can_save: bool,
    pub can_apply: bool,
    pub can_restore: bool,
    /// On my own account: write my saved settings back over whatever it has now
    /// (e.g. after lending the account and someone changed them).
    pub can_reload: bool,
}

pub struct Carrier<R: RiotApi, G: GameProbe, I: IniStore> {
    riot: R,
    probe: G,
    ini: I,
    store: Store,
}

fn now() -> String {
    chrono::Local::now().to_rfc3339()
}

impl<R: RiotApi, G: GameProbe, I: IniStore> Carrier<R, G, I> {
    pub fn new(riot: R, probe: G, ini: I, store: Store) -> Self {
        Self { riot, probe, ini, store }
    }

    fn session(&self) -> anyhow::Result<Session> {
        match self.riot.session() {
            Ok(Some(s)) => Ok(s),
            _ => Err(anyhow!(MSG_NO_API)),
        }
    }

    fn has_pending(&self, puuid: &str) -> bool {
        matches!(self.store.load_backup(puuid), Ok(Some(b)) if b.status == BackupStatus::Pending)
    }

    /// Read-only snapshot for the UI. Never writes.
    pub fn status(&self) -> Status {
        let session = self.riot.session().ok().flatten();
        let mine = self.store.load_mine().ok().flatten();
        let pending: Vec<PendingItem> = self
            .store
            .pending()
            .unwrap_or_default()
            .into_iter()
            .map(|b| PendingItem { puuid: b.puuid, name: b.display_name })
            .collect();
        let api = session.is_some();
        let puuid = session.as_ref().map(|s| s.puuid.clone());
        let is_mine = matches!((&puuid, &mine), (Some(p), Some(m)) if *p == m.puuid);
        let current_pending = puuid
            .as_ref()
            .map(|p| pending.iter().any(|i| &i.puuid == p))
            .unwrap_or(false);
        Status {
            api_available: api,
            account: session.as_ref().map(|s| s.display_name.clone()),
            account_puuid: puuid,
            is_my_account: is_mine,
            game_running: self.probe.game_running(),
            my_saved_at: mine.as_ref().map(|m| m.saved_at.clone()),
            pending,
            can_save: api && !current_pending,
            can_apply: api && mine.is_some() && !is_mine,
            can_restore: api && current_pending,
            can_reload: api && is_mine,
        }
    }

    /// Saves the logged-in account's current settings as "mine". Returns saved_at.
    pub fn save_mine(&self) -> anyhow::Result<String> {
        let s = self.session()?;
        if self.has_pending(&s.puuid) {
            return Err(anyhow!(MSG_SAVE_ON_BORROWED));
        }
        let snapshot = Snapshot { server: self.riot.get_settings(&s)?, ini: self.ini.read(&s.puuid)? };
        let saved_at = now();
        self.store.save_mine(&MySettings { puuid: s.puuid, snapshot, saved_at: saved_at.clone() })?;
        Ok(saved_at)
    }

    /// Backs up the owner (unless a pending backup already holds the original),
    /// then writes my settings. Returns the account name.
    pub fn apply(&self) -> anyhow::Result<String> {
        let s = self.session()?;
        let mine = self.store.load_mine()?.ok_or_else(|| anyhow!(MSG_NOT_SAVED))?;
        if s.puuid == mine.puuid {
            return Err(anyhow!(MSG_OWN_ACCOUNT));
        }
        // A pending backup is the owner's original: never replace it, whatever
        // the account holds now (my settings, or mine plus in-game tweaks).
        let has_pending = self
            .store
            .load_backup(&s.puuid)?
            .map(|b| b.status == BackupStatus::Pending)
            .unwrap_or(false);
        if !has_pending {
            let current = self.riot.get_settings(&s)?;
            self.store.write_backup(&Backup {
                puuid: s.puuid.clone(),
                display_name: s.display_name.clone(),
                snapshot: Snapshot { server: current, ini: self.ini.read(&s.puuid)? },
                status: BackupStatus::Pending,
                taken_at: now(),
            })?;
        }
        self.riot.put_settings(&s, &mine.snapshot.server).context("không ghi được settings lên server")?;
        if let Some(ini) = &mine.snapshot.ini {
            self.ini.write(&s.puuid, ini)?;
        }
        Ok(s.display_name)
    }

    /// On my own account, puts my saved settings back (server + INI). What the
    /// account held just before is kept in `my-settings.before-reload.json`
    /// so a mistaken click can be undone by hand. Returns the account name.
    pub fn reload_mine(&self) -> anyhow::Result<String> {
        let s = self.session()?;
        let mine = self.store.load_mine()?.ok_or_else(|| anyhow!(MSG_NOT_SAVED))?;
        if s.puuid != mine.puuid {
            return Err(anyhow!(MSG_NOT_OWN_ACCOUNT));
        }
        let current = Snapshot { server: self.riot.get_settings(&s)?, ini: self.ini.read(&s.puuid)? };
        self.store.save_before_reload(&MySettings { puuid: s.puuid.clone(), snapshot: current, saved_at: now() })?;
        self.riot.put_settings(&s, &mine.snapshot.server).context("không ghi được settings lên server")?;
        if let Some(ini) = &mine.snapshot.ini {
            self.ini.write(&s.puuid, ini)?;
        }
        Ok(s.display_name)
    }

    /// Gives the owner's settings back for the logged-in account. On failure
    /// the backup stays `pending`. Returns the account name.
    pub fn restore(&self) -> anyhow::Result<String> {
        let s = self.session()?;
        let b = self
            .store
            .load_backup(&s.puuid)?
            .filter(|b| b.status == BackupStatus::Pending)
            .ok_or_else(|| anyhow!(MSG_NOTHING_TO_RESTORE))?;
        self.riot.put_settings(&s, &b.snapshot.server).context("không ghi được settings lên server")?;
        if let Some(ini) = &b.snapshot.ini {
            self.ini.write(&s.puuid, ini)?;
        }
        self.store.mark_restored(&s.puuid)?;
        Ok(s.display_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{BackupStatus, MySettings};
    use crate::test_fakes::*;

    fn carrier(r: &Rig) -> Carrier<FakeRiot, FakeProbe, FakeIni> {
        Carrier::new(r.riot.clone(), r.probe.clone(), r.ini.clone(), r.store())
    }

    #[test]
    fn apply_backs_up_owner_and_applies_mine() {
        let r = Rig::new();
        assert_eq!(carrier(&r).apply().unwrap(), "fr#VN2");
        let b = r.store().load_backup("fr").unwrap().unwrap();
        assert_eq!(b.status, BackupStatus::Pending);
        assert_eq!(b.snapshot.server, owner_server());
        assert_eq!(b.snapshot.ini.as_deref(), Some("owner-ini"));
        assert_eq!(b.display_name, "fr#VN2");
        assert_eq!(r.riot.0.borrow().settings["fr"], mine_server());
        assert_eq!(r.ini.0.borrow().files["fr"], "my-ini");
    }

    #[test]
    fn apply_twice_keeps_original_backup() {
        let r = Rig::new();
        carrier(&r).apply().unwrap();
        carrier(&r).apply().unwrap(); // e.g. after an app crash
        let b = r.store().load_backup("fr").unwrap().unwrap();
        assert_eq!(b.snapshot.server, owner_server());
        assert_eq!(b.snapshot.ini.as_deref(), Some("owner-ini"));
    }

    #[test]
    fn apply_after_in_game_change_keeps_original_backup() {
        let r = Rig::new();
        let c = carrier(&r);
        c.apply().unwrap();
        // I tweak the crosshair in game: current is now neither mine nor the owner's.
        r.riot.0.borrow_mut().settings.insert("fr".into(), serde_json::json!({"sens": 0.3, "xhair": 1}));
        c.apply().unwrap();
        let b = r.store().load_backup("fr").unwrap().unwrap();
        assert_eq!(b.snapshot.server, owner_server());
        c.restore().unwrap();
        assert_eq!(r.riot.0.borrow().settings["fr"], owner_server());
    }

    #[test]
    fn save_mine_refused_on_account_with_pending_backup() {
        let r = Rig::new();
        let c = carrier(&r);
        c.apply().unwrap();
        assert_eq!(c.save_mine().unwrap_err().to_string(), MSG_SAVE_ON_BORROWED);
        assert_eq!(r.store().load_mine().unwrap().unwrap().puuid, "me");
        assert!(!c.status().can_save);
    }

    #[test]
    fn save_mine_keeps_previous_copy() {
        let r = Rig::new();
        r.login("me");
        carrier(&r).save_mine().unwrap();
        let prev: MySettings = serde_json::from_str(
            &std::fs::read_to_string(r.paths.my_settings.with_extension("json.prev")).unwrap(),
        )
        .unwrap();
        assert_eq!(prev.snapshot.server, mine_server());
    }

    #[test]
    fn apply_refused_on_own_account() {
        let r = Rig::new();
        r.login("me");
        let e = carrier(&r).apply().unwrap_err();
        assert_eq!(e.to_string(), "Đây là acc của bạn");
        assert!(r.riot.0.borrow().puts.is_empty());
    }

    #[test]
    fn apply_refused_without_saved_settings() {
        let r = Rig::new();
        std::fs::remove_file(&r.paths.my_settings).unwrap();
        assert_eq!(carrier(&r).apply().unwrap_err().to_string(), "Chưa lưu settings của bạn");
        assert!(r.riot.0.borrow().puts.is_empty());
    }

    #[test]
    fn status_when_api_down_is_unavailable() {
        let r = Rig::new();
        r.riot.0.borrow_mut().session_error = true;
        let s = carrier(&r).status();
        assert!(!s.api_available);
        assert!(!s.can_save && !s.can_apply && !s.can_restore);
        assert_eq!(s.account, None);
        assert_eq!(s.my_saved_at.as_deref(), Some("2026-11-25T21:40:00+07:00"));
        assert!(!r.paths.backups_dir.exists());
        assert_eq!(carrier(&r).apply().unwrap_err().to_string(), "Mở Valorant để dùng");
    }

    #[test]
    fn restore_puts_owner_back_and_marks_restored() {
        let r = Rig::new();
        let c = carrier(&r);
        c.apply().unwrap();
        assert_eq!(c.restore().unwrap(), "fr#VN2");
        assert_eq!(r.riot.0.borrow().settings["fr"], owner_server());
        assert_eq!(r.ini.0.borrow().files["fr"], "owner-ini");
        assert_eq!(r.store().load_backup("fr").unwrap().unwrap().status, BackupStatus::Restored);
    }

    #[test]
    fn failed_restore_stays_pending() {
        let r = Rig::new();
        let c = carrier(&r);
        c.apply().unwrap();
        r.riot.0.borrow_mut().fail_next_puts = 1;
        assert!(c.restore().is_err());
        assert_eq!(r.store().load_backup("fr").unwrap().unwrap().status, BackupStatus::Pending);
        c.restore().unwrap();
        assert_eq!(r.store().load_backup("fr").unwrap().unwrap().status, BackupStatus::Restored);
    }

    #[test]
    fn restore_refused_for_other_account() {
        let r = Rig::new();
        let c = carrier(&r);
        c.apply().unwrap();
        r.login("x");
        let puts = r.riot.0.borrow().puts.len();
        assert_eq!(c.restore().unwrap_err().to_string(), "Acc này không có settings nào cần trả");
        assert_eq!(r.riot.0.borrow().puts.len(), puts);
    }

    #[test]
    fn restore_without_ini_backup_skips_ini() {
        let r = Rig::new();
        r.ini.0.borrow_mut().files.remove("fr");
        let c = carrier(&r);
        c.apply().unwrap();
        let writes = r.ini.0.borrow().writes.len();
        c.restore().unwrap();
        assert_eq!(r.ini.0.borrow().writes.len(), writes);
    }

    #[test]
    fn save_mine_captures_server_and_ini() {
        let r = Rig::new();
        r.login("me");
        r.riot.0.borrow_mut().settings.insert("me".into(), serde_json::json!({"sens": 0.25}));
        r.ini.0.borrow_mut().files.insert("me".into(), "new-ini".into());
        carrier(&r).save_mine().unwrap();
        let m = r.store().load_mine().unwrap().unwrap();
        assert_eq!(m.puuid, "me");
        assert_eq!(m.snapshot.server, serde_json::json!({"sens": 0.25}));
        assert_eq!(m.snapshot.ini.as_deref(), Some("new-ini"));
    }

    #[test]
    fn reload_mine_overwrites_changes_on_own_account() {
        let r = Rig::new();
        r.login("me");
        // Someone borrowed my account and changed things in game.
        r.riot.0.borrow_mut().settings.insert("me".into(), serde_json::json!({"sens": 2.0}));
        r.ini.0.borrow_mut().files.insert("me".into(), "their-ini".into());
        let c = carrier(&r);
        assert!(c.status().can_reload);
        assert_eq!(c.reload_mine().unwrap(), "me#VN2");
        assert_eq!(r.riot.0.borrow().settings["me"], mine_server());
        assert_eq!(r.ini.0.borrow().files["me"], "my-ini");
        // Saved settings untouched, overwritten state kept aside.
        assert_eq!(r.store().load_mine().unwrap().unwrap().snapshot.server, mine_server());
        let before: MySettings =
            serde_json::from_str(&std::fs::read_to_string(&r.paths.before_reload).unwrap()).unwrap();
        assert_eq!(before.snapshot.server, serde_json::json!({"sens": 2.0}));
        assert_eq!(before.snapshot.ini.as_deref(), Some("their-ini"));
    }

    #[test]
    fn reload_mine_refused_on_other_account() {
        let r = Rig::new();
        let c = carrier(&r);
        assert!(!c.status().can_reload);
        assert_eq!(c.reload_mine().unwrap_err().to_string(), MSG_NOT_OWN_ACCOUNT);
        assert!(r.riot.0.borrow().puts.is_empty());
        assert!(!r.paths.before_reload.exists());
    }

    #[test]
    fn reload_mine_refused_without_saved_settings() {
        let r = Rig::new();
        std::fs::remove_file(&r.paths.my_settings).unwrap();
        r.login("me");
        let c = carrier(&r);
        assert!(!c.status().can_reload);
        assert_eq!(c.reload_mine().unwrap_err().to_string(), MSG_NOT_SAVED);
        assert!(r.riot.0.borrow().puts.is_empty());
    }

    #[test]
    fn status_flags() {
        let r = Rig::new();
        *r.probe.0.borrow_mut() = true;
        let c = carrier(&r);
        let s = c.status();
        assert!(s.api_available && s.can_save && s.can_apply && !s.can_restore && s.game_running);
        assert_eq!(s.account.as_deref(), Some("fr#VN2"));
        assert!(!s.is_my_account);
        c.apply().unwrap();
        let s = c.status();
        assert!(s.can_restore);
        assert_eq!(s.pending, vec![PendingItem { puuid: "fr".into(), name: "fr#VN2".into() }]);
        r.login("me");
        let s = c.status();
        assert!(s.is_my_account && !s.can_apply && !s.can_restore);
    }
}
