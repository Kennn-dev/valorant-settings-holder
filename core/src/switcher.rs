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
        self.client.remove_session()?;
        f.active_id = None;
        self.store.save(&f)?;
        self.client.start_client(None)?;
        Ok(())
    }

    pub fn begin_add(&self, label: &str, username: Option<String>, password: Option<String>) -> Result<String, SwitchError> {
        let mut f = self.load()?;
        if let Some(g) = self.client.running_game() {
            return Err(SwitchError::GameRunning(g));
        }
        let id = f.add(label, username, password)?;
        self.store.save(&f)?;
        self.switch_to(&id, None)?;
        Ok(id)
    }

    /// First run: keep the account Riot Client is already signed in to.
    pub fn import_current(&self, label: &str) -> anyhow::Result<Option<String>> {
        let Some(live) = self.client.read_session()? else { return Ok(None) };
        let mut f = self.load()?;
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
        if let Some(a) = f.get_mut(&active) {
            a.session = Some(live);
            a.session_saved_at = Some(now());
            a.needs_relogin = false;
        }
        self.store.save(&f)?;
        Ok(true)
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
    fn mark_needs_relogin_sets_flag() {
        let r = rig();
        r.sw.mark_needs_relogin(&r.b).unwrap();
        assert!(file(&r).get(&r.b).unwrap().needs_relogin);
    }
}
