//! One shop read = one session rotation, saved back under the Switcher.

use super::api::{ShopApi, ShopApiError};
pub use super::cache::Offer;
use super::session::{refresh_of, with_refresh};
use crate::riot_client::RiotClientControl;
use crate::switcher::Switcher;
use crate::vault::Vault;
use anyhow::anyhow;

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
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// What one read did to the session: the new session (if Riot issued one)
/// is saved even when the read itself failed afterwards.
pub struct Rotated<T> {
    pub new_session: Option<String>,
    pub result: Result<T, ShopError>,
}

/// Read today's store for account `id`, saving the rotated session back.
pub fn read_shop<C: RiotClientControl, V: Vault, A: ShopApi>(
    sw: &Switcher<C, V>,
    api: &A,
    id: &str,
) -> Result<Vec<Offer>, ShopError> {
    sw.rotate_session(id, |yaml| {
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
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::{AccountStore, AccountsFile};
    use crate::shop::session::refresh_of;
    use crate::switcher::Switcher;
    use crate::test_fakes::{FakeClient, FakeShopApi, ShopScript, XorVault};

    fn y(r: &str) -> String {
        format!("riot-client:\n  refresh_token: \"{r}\"\n")
    }
    fn offers() -> Vec<Offer> {
        vec![Offer { skin_level_id: "s1".into(), cost_vp: 1775 }]
    }

    struct R {
        client: FakeClient,
        dir: tempfile::TempDir,
        sw: Switcher<FakeClient, XorVault>,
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
        let sw = Switcher::new(client.clone(), AccountStore::new(path, XorVault));
        R { client, dir, sw, a, b, c }
    }

    fn saved(r: &R, id: &str) -> Option<String> {
        let f = r.sw.store().load().unwrap();
        f.get(id).unwrap().session.as_deref().and_then(refresh_of)
    }

    #[test]
    fn rotates_and_saves_new_session() {
        let r = rig();
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        assert_eq!(read_shop(&r.sw, &api, &r.b).unwrap(), offers());
        assert_eq!(*api.calls.borrow(), vec!["R-B"]);
        assert_eq!(saved(&r, &r.b).as_deref(), Some("R-NEW"));
        assert_eq!(r.client.0.borrow().live.as_deref(), Some(y("R-LIVE").as_str()), "inactive: Riot file untouched");
    }

    #[test]
    fn active_saves_back_live_session_first() {
        let r = rig();
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        read_shop(&r.sw, &api, &r.a).unwrap();
        assert_eq!(*api.calls.borrow(), vec!["R-LIVE"]);
    }

    #[test]
    fn active_account_writes_riot_file_too() {
        let r = rig();
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        read_shop(&r.sw, &api, &r.a).unwrap();
        assert_eq!(saved(&r, &r.a).as_deref(), Some("R-NEW"));
        assert_eq!(r.client.0.borrow().live.as_deref().and_then(refresh_of).as_deref(), Some("R-NEW"));
    }

    #[test]
    fn active_skipped_while_riot_client_runs() {
        let r = rig();
        r.client.0.borrow_mut().client_running = true;
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        assert!(matches!(read_shop(&r.sw, &api, &r.a), Err(ShopError::ClientRunning)));
        assert!(api.calls.borrow().is_empty());
        // other accounts still readable
        assert!(read_shop(&r.sw, &api, &r.b).is_ok());
    }

    #[test]
    fn riot_file_write_failure_keeps_new_session_and_clears_active() {
        let r = rig();
        r.client.0.borrow_mut().fail_write = true;
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        assert!(read_shop(&r.sw, &api, &r.a).is_ok());
        let f = r.sw.store().load().unwrap();
        assert_eq!(f.get(&r.a).unwrap().session.as_deref().and_then(refresh_of).as_deref(), Some("R-NEW"));
        assert_eq!(f.active_id, None, "Riot's file is behind: no later save-back may overwrite R-NEW");
    }

    #[test]
    fn rejected_marks_needs_relogin() {
        let r = rig();
        let api = FakeShopApi::new(ShopScript::Rejected);
        assert!(matches!(read_shop(&r.sw, &api, &r.b), Err(ShopError::SessionRejected)));
        assert!(r.sw.store().load().unwrap().get(&r.b).unwrap().needs_relogin);
    }

    #[test]
    fn partial_failure_still_saves_new_session() {
        let r = rig();
        let api = FakeShopApi::new(ShopScript::Partial("R-NEW".into()));
        assert!(matches!(read_shop(&r.sw, &api, &r.b), Err(ShopError::Other(_))));
        assert_eq!(saved(&r, &r.b).as_deref(), Some("R-NEW"));
    }

    #[test]
    fn no_session_makes_no_call() {
        let r = rig();
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        assert!(matches!(read_shop(&r.sw, &api, &r.c), Err(ShopError::NoSession)));
        assert!(api.calls.borrow().is_empty());
    }

    #[test]
    fn other_error_changes_nothing() {
        let r = rig();
        let before = std::fs::read(r.dir.path().join("accounts.dat")).unwrap();
        let api = FakeShopApi::new(ShopScript::Fail);
        assert!(matches!(read_shop(&r.sw, &api, &r.b), Err(ShopError::Other(_))));
        assert_eq!(std::fs::read(r.dir.path().join("accounts.dat")).unwrap(), before);
    }

    #[test]
    fn unreadable_vault_never_saves() {
        let r = rig();
        let p = r.dir.path().join("accounts.dat");
        std::fs::write(&p, b"garbage").unwrap();
        let api = FakeShopApi::new(ShopScript::Ok(offers(), "R-NEW".into()));
        assert!(read_shop(&r.sw, &api, &r.b).is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"garbage");
        assert!(api.calls.borrow().is_empty());
    }
}
