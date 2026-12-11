//! One shop read = one session rotation, saved back under the Switcher.

use super::api::{ShopApi, ShopApiError};
pub use super::cache::Offer;
use super::session::{refresh_of, with_refresh};
use crate::riot_client::RiotClientControl;
use crate::switcher::Switcher;
use crate::vault::Vault;
use anyhow::anyhow;
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Debug, thiserror::Error)]
pub enum ShopError {
    #[error("account has no saved session")]
    NoSession,
    #[error("session rejected")]
    SessionRejected,
    /// Active account while Riot Client runs: it holds the session in memory,
    /// so reading would sign it out.
    #[error("riot client running")]
    ClientRunning,
    /// Active account while a game runs: never stopped for a shop read.
    #[error("game running")]
    GameRunning,
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// What `begin_rotation` hands out: the session to rotate.
pub struct Ticket {
    pub session: String,
    pub is_active: bool,
}

/// What one read did to the session: the new session (if Riot issued one)
/// is saved even when the read itself failed afterwards.
pub struct Rotated<T> {
    pub new_session: Option<String>,
    pub result: Result<T, ShopError>,
}

fn rotate<A: ShopApi>(api: &A, yaml: &str) -> Rotated<Vec<Offer>> {
    let Some(refresh) = refresh_of(yaml) else {
        return Rotated { new_session: None, result: Err(ShopError::Other(anyhow!("session has no refresh field"))) };
    };
    let swap = |r: &str| with_refresh(yaml, r).ok();
    match api.read(&refresh) {
        Ok(read) => Rotated { new_session: swap(&read.new_refresh), result: Ok(read.offers) },
        Err(ShopApiError::SessionRejected) => Rotated { new_session: None, result: Err(ShopError::SessionRejected) },
        Err(ShopApiError::Partial { new_refresh, error }) => {
            Rotated { new_session: swap(&new_refresh), result: Err(ShopError::Other(error)) }
        }
        Err(ShopApiError::Other(e)) => Rotated { new_session: None, result: Err(ShopError::Other(e)) },
    }
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Read today's store for account `id`, saving the rotated session back.
/// The switcher lock is held only around the vault/Riot-file steps, never
/// during the network calls. Callers must keep switching away from this
/// account until it returns (Tauri: `AppState.rotating`).
pub fn read_shop<C: RiotClientControl, V: Vault, A: ShopApi>(
    sw: &Mutex<Switcher<C, V>>,
    api: &A,
    id: &str,
    stop_client: bool,
) -> Result<Vec<Offer>, ShopError> {
    let ticket = locked(sw).begin_rotation(id, stop_client)?;
    let rotated = rotate(api, &ticket.session);
    locked(sw).finish_rotation(id, &ticket, rotated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::{AccountStore, AccountsFile};
    use crate::shop::session::refresh_of;
    use crate::switcher::Switcher;
    use crate::test_fakes::{FakeClient, FakeShopApi, ShopScript, XorVault};
    use std::sync::Mutex;

    fn y(r: &str) -> String {
        format!("riot-client:\n  refresh_token: \"{r}\"\n")
    }
    fn offers() -> Vec<Offer> {
        vec![Offer { skin_level_id: "s1".into(), cost_vp: 1775 }]
    }

    struct R {
        client: FakeClient,
        dir: tempfile::TempDir,
        sw: Mutex<Switcher<FakeClient, XorVault>>,
        a: String,
        b: String,
        c: String,
    }

    /// A active (saved R-A, live R-LIVE), B saved R-B, C never signed in.
    fn rig() -> R {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("accounts.dat");
        let mut f = AccountsFile::default();
        let a = f.add("A", None, None).unwrap();
        let b = f.add("B", None, None).unwrap();
        let c = f.add("C", None, None).unwrap();
        f.get_mut(&a).unwrap().session = Some(y("R-A"));
        f.get_mut(&b).unwrap().session = Some(y("R-B"));
        f.active_id = Some(a.clone());
        AccountStore::new(path.clone(), XorVault).save(&f).unwrap();
        let client = FakeClient::default();
        client.0.borrow_mut().live = Some(y("R-LIVE"));
        let sw = Mutex::new(Switcher::new(client.clone(), AccountStore::new(path, XorVault)));
        R { client, dir, sw, a, b, c }
    }

    fn saved(r: &R, id: &str) -> Option<String> {
        let f = r.sw.lock().unwrap().store().load().unwrap();
        f.get(id).unwrap().session.as_deref().and_then(refresh_of)
    }

    #[test]
    fn rotates_and_saves_new_session() {
        let r = rig();
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        assert_eq!(read_shop(&r.sw, &api, &r.b, false).unwrap(), offers());
        assert_eq!(*api.calls.borrow(), vec!["R-B"]);
        assert_eq!(saved(&r, &r.b).as_deref(), Some("R-NEW"));
        assert_eq!(r.client.0.borrow().live.as_deref(), Some(y("R-LIVE").as_str()), "inactive: Riot file untouched");
    }

    #[test]
    fn active_saves_back_live_session_first() {
        let r = rig();
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        read_shop(&r.sw, &api, &r.a, false).unwrap();
        assert_eq!(*api.calls.borrow(), vec!["R-LIVE"]);
    }

    #[test]
    fn active_account_writes_riot_file_too() {
        let r = rig();
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        read_shop(&r.sw, &api, &r.a, false).unwrap();
        assert_eq!(saved(&r, &r.a).as_deref(), Some("R-NEW"));
        assert_eq!(r.client.0.borrow().live.as_deref().and_then(refresh_of).as_deref(), Some("R-NEW"));
    }

    #[test]
    fn active_skipped_while_riot_client_runs() {
        let r = rig();
        r.client.0.borrow_mut().client_running = true;
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        assert!(matches!(read_shop(&r.sw, &api, &r.a, false), Err(ShopError::ClientRunning)));
        assert!(api.calls.borrow().is_empty());
        // other accounts still readable
        assert!(read_shop(&r.sw, &api, &r.b, false).is_ok());
    }

    #[test]
    fn stop_client_flag_stops_riot_then_reads() {
        let r = rig();
        r.client.0.borrow_mut().client_running = true;
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        assert_eq!(read_shop(&r.sw, &api, &r.a, true).unwrap(), offers());
        assert_eq!(*api.calls.borrow(), vec!["R-LIVE"], "reads the live session saved back after stopping");
        assert_eq!(r.client.0.borrow().calls.first().map(String::as_str), Some("stop"));
        assert_eq!(r.client.0.borrow().live.as_deref().and_then(refresh_of).as_deref(), Some("R-NEW"));
    }

    #[test]
    fn game_running_never_stopped() {
        let r = rig();
        r.client.0.borrow_mut().client_running = true;
        r.client.0.borrow_mut().game = Some(crate::riot_client::Game::Valorant);
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        assert!(matches!(read_shop(&r.sw, &api, &r.a, true), Err(ShopError::GameRunning)));
        assert!(r.client.0.borrow().calls.is_empty());
        assert!(api.calls.borrow().is_empty());
    }

    #[test]
    fn network_runs_without_holding_the_switcher_lock() {
        let r = rig();
        let api = LockProbe { sw: &r.sw };
        assert!(read_shop(&r.sw, &api, &r.b, false).is_ok());
    }

    /// Fails the read if the switcher is still locked while "on the network".
    struct LockProbe<'a> {
        sw: &'a Mutex<Switcher<FakeClient, XorVault>>,
    }
    impl crate::shop::api::ShopApi for LockProbe<'_> {
        fn read(&self, _refresh: &str) -> Result<crate::shop::api::ShopRead, crate::shop::api::ShopApiError> {
            assert!(self.sw.try_lock().is_ok(), "switcher lock held during network");
            Ok(crate::shop::api::ShopRead { offers: vec![], new_refresh: "R-NEW".into() })
        }
    }

    #[test]
    fn transient_vault_error_after_network_still_saves_new_session() {
        use crate::test_fakes::FlakyVault;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("accounts.dat");
        let mut f = AccountsFile::default();
        let b = f.add("B", None, None).unwrap();
        f.get_mut(&b).unwrap().session = Some(y("R-B"));
        AccountStore::new(path.clone(), XorVault).save(&f).unwrap();
        let flaky = FlakyVault::default();
        let sw = Mutex::new(Switcher::new(FakeClient::default(), AccountStore::new(path.clone(), flaky.clone())));
        // Lock appears while the request is on the network.
        let api = FlakeDuringRead { flaky: flaky.clone() };
        assert!(read_shop(&sw, &api, &b, false).is_ok());
        let f = AccountStore::new(path, XorVault).load().unwrap();
        assert_eq!(f.get(&b).unwrap().session.as_deref().and_then(refresh_of).as_deref(), Some("R-NEW"));
    }

    struct FlakeDuringRead {
        flaky: crate::test_fakes::FlakyVault,
    }
    impl crate::shop::api::ShopApi for FlakeDuringRead {
        fn read(&self, _r: &str) -> Result<crate::shop::api::ShopRead, crate::shop::api::ShopApiError> {
            self.flaky.0.set(2);
            Ok(crate::shop::api::ShopRead { offers: vec![], new_refresh: "R-NEW".into() })
        }
    }

    #[test]
    fn riot_opened_during_read_is_not_written_and_active_cleared() {
        let r = rig();
        let api = OpensRiot { client: r.client.clone() };
        assert!(read_shop(&r.sw, &api, &r.a, false).is_ok());
        assert_eq!(r.client.0.borrow().live.as_deref().and_then(refresh_of).as_deref(), Some("R-LIVE"), "Riot's file untouched");
        let f = r.sw.lock().unwrap().store().load().unwrap();
        assert_eq!(f.active_id, None);
        assert_eq!(f.get(&r.a).unwrap().session.as_deref().and_then(refresh_of).as_deref(), Some("R-NEW"));
    }

    struct OpensRiot {
        client: FakeClient,
    }
    impl crate::shop::api::ShopApi for OpensRiot {
        fn read(&self, _r: &str) -> Result<crate::shop::api::ShopRead, crate::shop::api::ShopApiError> {
            self.client.0.borrow_mut().client_running = true;
            Ok(crate::shop::api::ShopRead { offers: vec![], new_refresh: "R-NEW".into() })
        }
    }

    #[test]
    fn riot_file_write_failure_keeps_new_session_and_clears_active() {
        let r = rig();
        r.client.0.borrow_mut().fail_write = true;
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        assert!(read_shop(&r.sw, &api, &r.a, false).is_ok());
        let f = r.sw.lock().unwrap().store().load().unwrap();
        assert_eq!(f.get(&r.a).unwrap().session.as_deref().and_then(refresh_of).as_deref(), Some("R-NEW"));
        assert_eq!(f.active_id, None, "Riot's file is behind: no later save-back may overwrite R-NEW");
    }

    #[test]
    fn rejected_marks_needs_relogin() {
        let r = rig();
        let api = FakeShopApi::new(ShopScript::Rejected);
        assert!(matches!(read_shop(&r.sw, &api, &r.b, false), Err(ShopError::SessionRejected)));
        assert!(r.sw.lock().unwrap().store().load().unwrap().get(&r.b).unwrap().needs_relogin);
    }

    #[test]
    fn partial_failure_still_saves_new_session() {
        let r = rig();
        let api = FakeShopApi::new(ShopScript::Partial("R-NEW".into()));
        assert!(matches!(read_shop(&r.sw, &api, &r.b, false), Err(ShopError::Other(_))));
        assert_eq!(saved(&r, &r.b).as_deref(), Some("R-NEW"));
    }

    #[test]
    fn no_session_makes_no_call() {
        let r = rig();
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        assert!(matches!(read_shop(&r.sw, &api, &r.c, false), Err(ShopError::NoSession)));
        assert!(api.calls.borrow().is_empty());
    }

    #[test]
    fn other_error_changes_nothing() {
        let r = rig();
        let before = std::fs::read(r.dir.path().join("accounts.dat")).unwrap();
        let api = FakeShopApi::new(ShopScript::Fail);
        assert!(matches!(read_shop(&r.sw, &api, &r.b, false), Err(ShopError::Other(_))));
        assert_eq!(std::fs::read(r.dir.path().join("accounts.dat")).unwrap(), before);
    }

    #[test]
    fn unreadable_vault_never_saves() {
        let r = rig();
        let p = r.dir.path().join("accounts.dat");
        std::fs::write(&p, b"garbage").unwrap();
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        assert!(read_shop(&r.sw, &api, &r.b, false).is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"garbage");
        assert!(api.calls.borrow().is_empty());
    }
}
