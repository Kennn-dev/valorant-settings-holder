//! Account switching by swapping Riot's "Stay signed in" session file
//! (spec v2 §5.1b–5.2, steps 1 and 3–6; settings restore lives in the app layer).
use crate::accounts::{AccountStore, AccountsFile};
use crate::riot_client::{Game, RiotClientControl};
use crate::vault::Vault;
use crate::shop::reader::{Rotated, ShopError, Ticket};
use crate::shop::session::{is_session, owner_of};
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
    /// A file that is not a session counts as none; a session that belongs
    /// to another Riot account is never stored, and the active mark is
    /// dropped because Riot Client no longer holds this account.
    fn save_back(&self, f: &mut AccountsFile) -> anyhow::Result<()> {
        let Some(active) = f.active_id.clone() else { return Ok(()) };
        let live = self.client.read_session()?.filter(|s| is_session(s));
        let Some(a) = f.get_mut(&active) else { return Ok(()) };
        match live {
            Some(s) => {
                if !store_live(a, s) {
                    f.active_id = None;
                }
            }
            None if a.session.is_some() => a.needs_relogin = true,
            None => {}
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
        let Some(live) = self.client.read_session()?.filter(|s| is_session(s)) else { return Ok(None) };
        let id = f.add(label, None, None)?;
        if let Some(a) = f.get_mut(&id) {
            store_live(a, live);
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
        let Some(live) = self.client.read_session()?.filter(|s| is_session(s)) else { return Ok(false) };
        // Same file as the one we saved: Riot hasn't written a new session yet
        // (e.g. the user just reported the saved one as expired).
        if a.session.as_deref() == Some(live.as_str()) {
            return Ok(false);
        }
        let stored = match f.get_mut(&active) {
            Some(a) => store_live(a, live),
            None => return Ok(false),
        };
        if !stored {
            // Riot is signed into a different account than this one.
            f.active_id = None;
        }
        self.store.save(&f)?;
        Ok(stored)
    }

    /// Shop read, step 1 (under the switcher lock): checks, optionally stops
    /// Riot Client (never a running game), saves the active account's live
    /// session back, and hands out the session to rotate. Nothing is saved
    /// when the vault can't be opened.
    pub fn begin_rotation(&self, id: &str, stop_client: bool) -> Result<Ticket, ShopError> {
        let mut file = self.load()?;
        let mut is_active = file.active_id.as_deref() == Some(id);
        if is_active {
            if self.client.running_game().is_some() {
                return Err(ShopError::GameRunning);
            }
            if self.client.client_running() {
                if !stop_client {
                    return Err(ShopError::ClientRunning);
                }
                self.client.stop_client()?;
            }
            self.save_back(&mut file)?;
            is_active = file.active_id.as_deref() == Some(id);
            self.store.save(&file)?;
        }
        let acc = file.get(id).ok_or_else(|| anyhow!("Không tìm thấy acc"))?;
        let session = acc.session.clone().filter(|_| !acc.needs_relogin).ok_or(ShopError::NoSession)?;
        Ok(Ticket { session, is_active })
    }

    /// Shop read, step 3 (under the switcher lock): store the rotated session
    /// (even when the read itself failed) and, for the active account, put it
    /// in Riot's file so the next save-back can't restore the dead one.
    pub fn finish_rotation<T>(&self, id: &str, ticket: &Ticket, rotated: Rotated<T>) -> Result<T, ShopError> {
        let rejected = matches!(rotated.result, Err(ShopError::SessionRejected));
        if rotated.new_session.is_none() && !rejected {
            return rotated.result;
        }
        // The old session is already spent: a brief file lock (antivirus)
        // must not cost the new one, so retry a few times.
        let mut file = retry(|| self.load().map_err(anyhow::Error::from))?;
        if let Some(a) = file.get_mut(id) {
            if let Some(new) = &rotated.new_session {
                if a.riot_sub.is_none() {
                    a.riot_sub = owner_of(new);
                }
                a.session = Some(new.clone());
                a.session_saved_at = Some(now());
                a.needs_relogin = false;
            }
            if rejected {
                a.needs_relogin = true;
            }
        }
        let still_active = ticket.is_active && file.active_id.as_deref() == Some(id);
        if still_active {
            if let Some(new) = &rotated.new_session {
                // Riot Client opened meanwhile (it holds the old session) or its
                // file can't be written: forget which account is "in" Riot
                // Client, so no save-back files a dead session; the next
                // switch to this account writes the vault's new one.
                if self.client.client_running() || self.client.write_session(new).is_err() {
                    file.active_id = None;
                }
            }
        }
        retry(|| self.store.save(&file))?;
        rotated.result
    }

    /// "Sign in again": the next login decides which Riot account this slot
    /// is (it may have been signed into the wrong one before).
    pub fn mark_needs_relogin(&self, id: &str) -> anyhow::Result<()> {
        let mut f = self.load()?;
        let a = f.get_mut(id).ok_or_else(|| anyhow!("Không tìm thấy acc"))?;
        a.needs_relogin = true;
        a.riot_sub = None;
        self.store.save(&f)
    }
}

/// `op` with up to 3 retries, 300 ms apart.
fn retry<T>(mut op: impl FnMut() -> anyhow::Result<T>) -> anyhow::Result<T> {
    let mut last = None;
    for attempt in 0..4 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        match op() {
            Ok(v) => return Ok(v),
            Err(e) => last = Some(e),
        }
    }
    Err(last.expect("at least one attempt"))
}

/// Store `live` as `a`'s session unless it belongs to another Riot account.
/// Returns false (and changes nothing) on an owner mismatch.
fn store_live(a: &mut crate::accounts::Account, live: String) -> bool {
    let owner = owner_of(&live);
    if let (Some(known), Some(o)) = (&a.riot_sub, &owner) {
        if known != o {
            return false;
        }
    }
    if owner.is_some() {
        a.riot_sub = owner;
    }
    a.session = Some(live);
    a.session_saved_at = Some(now());
    a.needs_relogin = false;
    true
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
        f.get_mut(&a).unwrap().session = s("A1");
        f.get_mut(&b).unwrap().session = s("B1");
        f.active_id = Some(a.clone());
        AccountStore::new(path.clone(), XorVault).save(&f).unwrap();
        let client = FakeClient::default();
        client.0.borrow_mut().live = s("A2");
        let sw = Switcher::new(client.clone(), AccountStore::new(path, XorVault));
        R { client, _dir: dir, sw, a, b }
    }

    /// A session file whose refresh value is `tag` (owner unknown).
    fn s(tag: &str) -> Option<String> {
        Some(format!("riot-client:\n  refresh_token: \"{tag}\"\n"))
    }

    /// A session file owned by Riot account `sub`.
    fn owned(tag: &str, sub: &str) -> Option<String> {
        use base64::Engine;
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(format!("{{\"sub\":\"{sub}\"}}"));
        Some(format!("riot-client:\n  id_token: \"e30.{payload}.x\"\n  refresh_token: \"{tag}\"\n"))
    }

    #[test]
    fn capture_ignores_file_without_refresh() {
        let r = rig();
        let mut f = file(&r);
        let c = f.add("C", None, None).unwrap();
        r.sw.store().save(&f).unwrap();
        r.sw.switch_to(&c, None).unwrap();
        r.client.0.borrow_mut().live = Some("not-signed-in: true\n".into());
        assert!(!r.sw.capture_if_new().unwrap());
        assert_eq!(file(&r).get(&c).unwrap().session, None);
    }

    #[test]
    fn capture_records_owner() {
        let r = rig();
        let mut f = file(&r);
        let c = f.add("C", None, None).unwrap();
        r.sw.store().save(&f).unwrap();
        r.sw.switch_to(&c, None).unwrap();
        r.client.0.borrow_mut().live = owned("C1", "P-C");
        assert!(r.sw.capture_if_new().unwrap());
        assert_eq!(file(&r).get(&c).unwrap().riot_sub.as_deref(), Some("P-C"));
    }

    #[test]
    fn save_back_refuses_other_accounts_session() {
        let r = rig();
        let mut f = file(&r);
        f.get_mut(&r.a).unwrap().riot_sub = Some("P-A".into());
        r.sw.store().save(&f).unwrap();
        // User signed into B inside Riot while the app thinks A is active.
        r.client.0.borrow_mut().live = owned("B-LIVE", "P-B");
        r.sw.switch_to(&r.b, None).unwrap();
        let f = file(&r);
        assert_eq!(f.get(&r.a).unwrap().session, s("A1"), "A keeps its own session");
    }

    #[test]
    fn relogin_request_lets_a_different_riot_account_replace_the_slot() {
        let r = rig();
        let mut f = file(&r);
        let c = f.add("C", None, None).unwrap();
        r.sw.store().save(&f).unwrap();
        r.sw.switch_to(&c, None).unwrap();
        r.client.0.borrow_mut().live = owned("WRONG", "P-A"); // signed into the wrong account first
        assert!(r.sw.capture_if_new().unwrap());
        r.sw.switch_to(&c, None).unwrap();
        r.sw.mark_needs_relogin(&c).unwrap(); // user: "sign in again"
        r.client.0.borrow_mut().live = owned("RIGHT", "P-C");
        assert!(r.sw.capture_if_new().unwrap());
        let f = file(&r);
        assert_eq!(f.get(&c).unwrap().riot_sub.as_deref(), Some("P-C"));
        assert_eq!(f.get(&c).unwrap().session, owned("RIGHT", "P-C"));
    }

    #[test]
    fn import_ignores_file_without_refresh() {
        let dir = tempfile::tempdir().unwrap();
        let client = FakeClient::default();
        client.0.borrow_mut().live = Some("not-signed-in: true\n".into());
        let sw = Switcher::new(client, AccountStore::new(dir.path().join("accounts.dat"), XorVault));
        assert_eq!(sw.import_current("Me").unwrap(), None);
    }

    fn file(r: &R) -> AccountsFile {
        r.sw.store().load().unwrap()
    }

    #[test]
    fn switch_saves_back_then_places_target() {
        let r = rig();
        r.sw.switch_to(&r.b, Some(Game::Valorant)).unwrap();
        let f = file(&r);
        assert_eq!(f.get(&r.a).unwrap().session.as_deref(), Some(s("A2").unwrap().as_str()));
        assert_eq!(r.client.0.borrow().live.as_deref(), Some(s("B1").unwrap().as_str()));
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
        assert_eq!(f.get(&r.a).unwrap().session.as_deref(), Some(s("A2").unwrap().as_str()));
        assert_eq!(r.client.0.borrow().live, None);
        assert_eq!(r.client.0.borrow().calls, vec!["stop", "remove", "start:None"]);
    }

    #[test]
    fn import_current_saves_live_session() {
        let r = rig();
        r.sw.store().save(&AccountsFile::default()).unwrap();
        let id = r.sw.import_current("Nhat").unwrap().unwrap();
        let f = file(&r);
        assert_eq!(f.get(&id).unwrap().session.as_deref(), Some(s("A2").unwrap().as_str()));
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
        r.client.0.borrow_mut().live = s("C1");
        assert!(r.sw.capture_if_new().unwrap());
        assert!(!r.sw.capture_if_new().unwrap());
        assert_eq!(file(&r).get(&c).unwrap().session.as_deref(), Some(s("C1").unwrap().as_str()));
    }

    #[test]
    fn begin_add_switches_to_new_empty_account() {
        let r = rig();
        let id = r.sw.begin_add("New", Some("u".into()), None).unwrap();
        let f = file(&r);
        assert_eq!(f.active_id.as_deref(), Some(id.as_str()));
        assert_eq!(r.client.0.borrow().live, None);
        assert_eq!(f.get(&r.a).unwrap().session.as_deref(), Some(s("A2").unwrap().as_str()));
    }

    #[test]
    fn relogin_flag_survives_capture_of_same_stale_session() {
        let r = rig();
        r.sw.switch_to(&r.b, None).unwrap(); // live = "B1", active = B
        r.sw.mark_needs_relogin(&r.b).unwrap();
        assert!(!r.sw.capture_if_new().unwrap());
        assert!(file(&r).get(&r.b).unwrap().needs_relogin);
        r.client.0.borrow_mut().live = s("B-fresh");
        assert!(r.sw.capture_if_new().unwrap());
        let f = file(&r);
        assert!(!f.get(&r.b).unwrap().needs_relogin);
        assert_eq!(f.get(&r.b).unwrap().session.as_deref(), Some(s("B-fresh").unwrap().as_str()));
    }

    #[test]
    fn write_failure_keeps_saved_back_session_and_clears_active() {
        let r = rig();
        r.client.0.borrow_mut().fail_write = true;
        assert!(r.sw.switch_to(&r.b, None).is_err());
        let f = file(&r);
        assert_eq!(f.get(&r.a).unwrap().session.as_deref(), Some(s("A2").unwrap().as_str()));
        assert_eq!(f.active_id, None);
        // A later switch must not file whatever is live under A.
        r.client.0.borrow_mut().fail_write = false;
        r.client.0.borrow_mut().live = s("junk");
        r.sw.switch_to(&r.a, None).unwrap();
        assert_eq!(file(&r).get(&r.a).unwrap().session.as_deref(), Some(s("A2").unwrap().as_str()));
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
