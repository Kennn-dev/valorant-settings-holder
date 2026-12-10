//! Account switching by swapping Riot's "Stay signed in" session file
//! (spec v2 §5.1b–5.2, steps 1 and 3–6; settings restore lives in the app layer).
use crate::accounts::{AccountStore, AccountsFile};
use crate::riot_client::{Game, RiotClientControl};
use crate::vault::Vault;
use anyhow::anyhow;

#[derive(Debug, thiserror::Error)]
pub enum SwitchError {
    #[error("game running")]
    GameRunning(Game),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

fn now() -> String {
    chrono::Local::now().to_rfc3339()
}

pub struct Switcher<C: RiotClientControl, V: Vault> {
    client: C,
    store: AccountStore<V>,
}

impl<C: RiotClientControl, V: Vault> Switcher<C, V> {
    pub fn new(client: C, store: AccountStore<V>) -> Self {
        Self { client, store }
    }

    pub fn store(&self) -> &AccountStore<V> {
        &self.store
    }

    pub fn client(&self) -> &C {
        &self.client
    }

    fn load(&self) -> anyhow::Result<AccountsFile> {
        Ok(self.store.load()?)
    }

    fn check_ready(&self) -> Result<(), SwitchError> {
        if let Some(g) = self.client.running_game() {
            return Err(SwitchError::GameRunning(g));
        }
        self.client.client_path()?;
        Ok(())
    }

    /// Live session → active account (Riot refreshes it while running).
    fn save_back(&self, f: &mut AccountsFile) -> anyhow::Result<()> {
        let Some(active) = f.active_id.clone() else { return Ok(()) };
        let live = self.client.read_session()?;
        if let Some(a) = f.get_mut(&active) {
            match live {
                Some(s) => {
                    a.session = Some(s);
                    a.session_saved_at = Some(now());
                    a.needs_relogin = false;
                }
                None if a.session.is_some() => a.needs_relogin = true,
                None => {}
            }
        }
        Ok(())
    }

    pub fn switch_to(&self, id: &str, launch: Option<Game>) -> Result<(), SwitchError> {
        let mut f = self.load()?;
        let target = f.get(id).cloned().ok_or_else(|| anyhow!("Không tìm thấy acc"))?;
        self.check_ready()?;
        self.client.stop_client()?;
        self.save_back(&mut f)?;
        // Persist the saved-back session with no active account *before* touching
        // Riot's file: if anything below fails, no later save-back can file
        // another account's session under the one we just left.
        f.active_id = None;
        self.store.save(&f)?;
        match target.session.as_deref().filter(|_| !target.needs_relogin) {
            Some(s) => self.client.write_session(s)?,
            None => self.client.remove_session()?,
        }
        f.active_id = Some(id.to_string());
        self.store.save(&f)?;
        self.client.start_client(launch)?;
        Ok(())
    }

    /// App "Đăng xuất": only removes the local session file, never Riot's Sign out.
    pub fn logout(&self) -> Result<(), SwitchError> {
        let mut f = self.load()?;
        self.check_ready()?;
        self.client.stop_client()?;
        self.save_back(&mut f)?;
        f.active_id = None;
        self.store.save(&f)?;
        self.client.remove_session()?;
        self.client.start_client(None)?;
        Ok(())
    }

    pub fn begin_add(&self, label: &str, username: Option<String>, password: Option<String>) -> Result<String, SwitchError> {
        let mut f = self.load()?;
        self.check_ready()?;
        let id = f.add(label, username, password)?;
        self.store.save(&f)?;
        if let Err(e) = self.switch_to(&id, None) {
            // Don't leave a half-added account behind (a retry would duplicate it).
            if let Ok(mut f) = self.load() {
                if f.remove(&id).is_ok() {
                    let _ = self.store.save(&f);
                }
            }
            return Err(e);
        }
        Ok(id)
    }

    /// First run: keep the account Riot Client is already signed in to.
    pub fn import_current(&self, label: &str) -> anyhow::Result<Option<String>> {
        let mut f = self.load()?;
        if !f.accounts.is_empty() {
            return Err(anyhow!("Đã có acc trong danh sách — dùng + Thêm acc"));
        }
        let Some(live) = self.client.read_session()? else { return Ok(None) };
        let id = f.add(label, None, None)?;
        if let Some(a) = f.get_mut(&id) {
            a.session = Some(live);
            a.session_saved_at = Some(now());
        }
        f.active_id = Some(id.clone());
        self.store.save(&f)?;
        Ok(Some(id))
    }

    /// After a first login: store the new session right away if Riot wrote one.
    pub fn capture_if_new(&self) -> anyhow::Result<bool> {
        let mut f = self.load()?;
        let Some(active) = f.active_id.clone() else { return Ok(false) };
        let Some(a) = f.get(&active) else { return Ok(false) };
        if a.session.is_some() && !a.needs_relogin {
            return Ok(false);
        }
        let Some(live) = self.client.read_session()? else { return Ok(false) };
        // Same file as the one we saved: Riot hasn't written a new session yet
        // (e.g. the user just reported the saved one as expired).
        if a.session.as_deref() == Some(live.as_str()) {
            return Ok(false);
        }
        if let Some(a) = f.get_mut(&active) {
            a.session = Some(live);
            a.session_saved_at = Some(now());
            a.needs_relogin = false;
        }
        self.store.save(&f)?;
        Ok(true)
    }

    /// Run one session rotation for `id` (v3 shop). The active account's live
    /// session is saved back first; a new session from `f` is stored in the
    /// vault and, for the active account, written to Riot's file. Nothing is
    /// saved when the vault can't be opened.
    pub fn rotate_session<T>(
        &self,
        id: &str,
        f: impl FnOnce(&str) -> crate::shop::reader::Rotated<T>,
    ) -> Result<T, crate::shop::reader::ShopError> {
        use crate::shop::reader::ShopError;
        let mut file = self.load()?;
        let is_active = file.active_id.as_deref() == Some(id);
        if is_active {
            if self.client.client_running() || self.client.running_game().is_some() {
                return Err(ShopError::ClientRunning);
            }
            self.save_back(&mut file)?;
        }
        let acc = file.get(id).ok_or_else(|| anyhow!("Không tìm thấy acc"))?;
        let Some(session) = acc.session.clone().filter(|_| !acc.needs_relogin) else {
            if is_active {
                self.store.save(&file)?;
            }
            return Err(ShopError::NoSession);
        };
        let rotated = f(&session);
        let mut changed = is_active;
        if let Some(a) = file.get_mut(id) {
            if let Some(new) = &rotated.new_session {
                a.session = Some(new.clone());
                a.session_saved_at = Some(now());
                a.needs_relogin = false;
                changed = true;
            }
            if matches!(rotated.result, Err(ShopError::SessionRejected)) {
                a.needs_relogin = true;
                changed = true;
            }
        }
        if is_active {
            if let Some(new) = &rotated.new_session {
                // Riot's file must match the vault, or the next save-back would
                // copy the dead old session over the new one. If it can't be
                // written, forget which account is "in" Riot Client: the next
                // switch to this account writes the vault's session.
                if self.client.write_session(new).is_err() {
                    file.active_id = None;
                }
            }
        }
        if changed {
            self.store.save(&file)?;
        }
        rotated.result
    }

    pub fn mark_needs_relogin(&self, id: &str) -> anyhow::Result<()> {
        let mut f = self.load()?;
        f.get_mut(id).ok_or_else(|| anyhow!("Không tìm thấy acc"))?.needs_relogin = true;
        self.store.save(&f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::{AccountStore, AccountsFile};
    use crate::riot_client::Game;
    use crate::test_fakes::{FakeClient, XorVault};

    struct R {
        client: FakeClient,
        _dir: tempfile::TempDir,
        sw: Switcher<FakeClient, XorVault>,
        a: String,
        b: String,
    }

    /// A (session "A1", active, live "A2"), B (session "B1").
    fn rig() -> R {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("accounts.dat");
        let mut f = AccountsFile::default();
        let a = f.add("A", None, None).unwrap();
        let b = f.add("B", None, None).unwrap();
        f.get_mut(&a).unwrap().session = Some("A1".into());
        f.get_mut(&b).unwrap().session = Some("B1".into());
        f.active_id = Some(a.clone());
        AccountStore::new(path.clone(), XorVault).save(&f).unwrap();
        let client = FakeClient::default();
        client.0.borrow_mut().live = Some("A2".into());
        let sw = Switcher::new(client.clone(), AccountStore::new(path, XorVault));
        R { client, _dir: dir, sw, a, b }
    }

    fn file(r: &R) -> AccountsFile {
        r.sw.store().load().unwrap()
    }

    #[test]
    fn switch_saves_back_then_places_target() {
        let r = rig();
        r.sw.switch_to(&r.b, Some(Game::Valorant)).unwrap();
        let f = file(&r);
        assert_eq!(f.get(&r.a).unwrap().session.as_deref(), Some("A2"));
        assert_eq!(r.client.0.borrow().live.as_deref(), Some("B1"));
        assert_eq!(r.client.0.borrow().calls, vec!["stop", "write", "start:Some(Valorant)"]);
        assert_eq!(f.active_id.as_deref(), Some(r.b.as_str()));
    }

    #[test]
    fn switch_to_account_without_session_removes_file() {
        let r = rig();
        let mut f = file(&r);
        let c = f.add("C", None, None).unwrap();
        r.sw.store().save(&f).unwrap();
        r.sw.switch_to(&c, None).unwrap();
        assert_eq!(r.client.0.borrow().live, None);
        assert_eq!(r.client.0.borrow().calls, vec!["stop", "remove", "start:None"]);
    }

    #[test]
    fn game_running_blocks_without_stopping() {
        let r = rig();
        r.client.0.borrow_mut().game = Some(Game::Valorant);
        assert!(matches!(r.sw.switch_to(&r.b, None), Err(SwitchError::GameRunning(Game::Valorant))));
        assert!(r.client.0.borrow().calls.is_empty());
    }

    #[test]
    fn missing_install_json_fails_before_stopping() {
        let r = rig();
        r.client.0.borrow_mut().no_install = true;
        assert!(r.sw.switch_to(&r.b, None).is_err());
        assert!(r.client.0.borrow().calls.is_empty());
    }

    #[test]
    fn unknown_account_is_error() {
        let r = rig();
        assert!(r.sw.switch_to("nope", None).is_err());
        assert!(r.client.0.borrow().calls.is_empty());
    }

    #[test]
    fn save_back_without_live_session_marks_relogin() {
        let r = rig();
        r.client.0.borrow_mut().live = None;
        r.sw.switch_to(&r.b, None).unwrap();
        let f = file(&r);
        assert!(f.get(&r.a).unwrap().needs_relogin);
        assert_eq!(f.active_id.as_deref(), Some(r.b.as_str()));
    }

    #[test]
    fn logout_removes_session_and_clears_active() {
        let r = rig();
        r.sw.logout().unwrap();
        let f = file(&r);
        assert_eq!(f.active_id, None);
        assert_eq!(f.get(&r.a).unwrap().session.as_deref(), Some("A2"));
        assert_eq!(r.client.0.borrow().live, None);
        assert_eq!(r.client.0.borrow().calls, vec!["stop", "remove", "start:None"]);
    }

    #[test]
    fn import_current_saves_live_session() {
        let r = rig();
        r.sw.store().save(&AccountsFile::default()).unwrap();
        let id = r.sw.import_current("Nhat").unwrap().unwrap();
        let f = file(&r);
        assert_eq!(f.get(&id).unwrap().session.as_deref(), Some("A2"));
        assert_eq!(f.active_id.as_deref(), Some(id.as_str()));
    }

    #[test]
    fn import_current_none_without_session() {
        let r = rig();
        r.sw.store().save(&AccountsFile::default()).unwrap();
        r.client.0.borrow_mut().live = None;
        assert_eq!(r.sw.import_current("X").unwrap(), None);
    }

    #[test]
    fn capture_if_new_stores_first_session() {
        let r = rig();
        let mut f = file(&r);
        let c = f.add("C", None, None).unwrap();
        r.sw.store().save(&f).unwrap();
        r.sw.switch_to(&c, None).unwrap();
        assert!(!r.sw.capture_if_new().unwrap());
        r.client.0.borrow_mut().live = Some("C1".into());
        assert!(r.sw.capture_if_new().unwrap());
        assert!(!r.sw.capture_if_new().unwrap());
        assert_eq!(file(&r).get(&c).unwrap().session.as_deref(), Some("C1"));
    }

    #[test]
    fn begin_add_switches_to_new_empty_account() {
        let r = rig();
        let id = r.sw.begin_add("New", Some("u".into()), None).unwrap();
        let f = file(&r);
        assert_eq!(f.active_id.as_deref(), Some(id.as_str()));
        assert_eq!(r.client.0.borrow().live, None);
        assert_eq!(f.get(&r.a).unwrap().session.as_deref(), Some("A2"));
    }

    #[test]
    fn relogin_flag_survives_capture_of_same_stale_session() {
        let r = rig();
        r.sw.switch_to(&r.b, None).unwrap(); // live = "B1", active = B
        r.sw.mark_needs_relogin(&r.b).unwrap();
        assert!(!r.sw.capture_if_new().unwrap());
        assert!(file(&r).get(&r.b).unwrap().needs_relogin);
        r.client.0.borrow_mut().live = Some("B-fresh".into());
        assert!(r.sw.capture_if_new().unwrap());
        let f = file(&r);
        assert!(!f.get(&r.b).unwrap().needs_relogin);
        assert_eq!(f.get(&r.b).unwrap().session.as_deref(), Some("B-fresh"));
    }

    #[test]
    fn write_failure_keeps_saved_back_session_and_clears_active() {
        let r = rig();
        r.client.0.borrow_mut().fail_write = true;
        assert!(r.sw.switch_to(&r.b, None).is_err());
        let f = file(&r);
        assert_eq!(f.get(&r.a).unwrap().session.as_deref(), Some("A2"));
        assert_eq!(f.active_id, None);
        // A later switch must not file whatever is live under A.
        r.client.0.borrow_mut().fail_write = false;
        r.client.0.borrow_mut().live = Some("junk".into());
        r.sw.switch_to(&r.a, None).unwrap();
        assert_eq!(file(&r).get(&r.a).unwrap().session.as_deref(), Some("A2"));
    }

    #[test]
    fn begin_add_failure_leaves_no_account() {
        let r = rig();
        r.client.0.borrow_mut().no_install = true;
        assert!(r.sw.begin_add("New", None, None).is_err());
        assert_eq!(file(&r).accounts.len(), 2);
        r.client.0.borrow_mut().no_install = false;
        r.client.0.borrow_mut().fail_stop = true;
        assert!(r.sw.begin_add("New", None, None).is_err());
        assert_eq!(file(&r).accounts.len(), 2);
    }

    #[test]
    fn import_current_refuses_when_accounts_exist() {
        let r = rig();
        assert!(r.sw.import_current("Again").is_err());
        assert_eq!(file(&r).accounts.len(), 2);
    }

    #[test]
    fn mark_needs_relogin_sets_flag() {
        let r = rig();
        r.sw.mark_needs_relogin(&r.b).unwrap();
        assert!(file(&r).get(&r.b).unwrap().needs_relogin);
    }
}
