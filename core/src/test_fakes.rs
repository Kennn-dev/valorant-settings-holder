//! Shared fakes for unit tests.
use crate::ini::IniStore;
use crate::paths::AppPaths;
use crate::probe::GameProbe;
use crate::riot::{RiotApi, Session};
use crate::store::{MySettings, Snapshot, Store};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Default)]
pub struct RiotState {
    pub logged_in: Option<String>,
    pub session_error: bool,
    pub settings: HashMap<String, Value>,
    pub puts: Vec<(String, Value)>,
    pub fail_next_puts: usize,
}
#[derive(Clone, Default)]
pub struct FakeRiot(pub Rc<RefCell<RiotState>>);
impl RiotApi for FakeRiot {
    fn session(&self) -> anyhow::Result<Option<Session>> {
        let s = self.0.borrow();
        if s.session_error {
            anyhow::bail!("connection refused");
        }
        Ok(s.logged_in.clone().map(|p| Session {
            display_name: format!("{p}#VN2"),
            puuid: p,
            access_token: "t".into(),
            entitlement: "e".into(),
        }))
    }
    fn get_settings(&self, s: &Session) -> anyhow::Result<Value> {
        Ok(self.0.borrow().settings.get(&s.puuid).cloned().unwrap_or(json!({})))
    }
    fn put_settings(&self, s: &Session, v: &Value) -> anyhow::Result<()> {
        let mut st = self.0.borrow_mut();
        if st.fail_next_puts > 0 {
            st.fail_next_puts -= 1;
            anyhow::bail!("network blip");
        }
        st.puts.push((s.puuid.clone(), v.clone()));
        st.settings.insert(s.puuid.clone(), v.clone());
        Ok(())
    }
}

#[derive(Clone, Default)]
pub struct FakeProbe(pub Rc<RefCell<bool>>);
impl GameProbe for FakeProbe {
    fn game_running(&self) -> bool {
        *self.0.borrow()
    }
}

#[derive(Default)]
pub struct IniState {
    pub files: HashMap<String, String>,
    pub writes: Vec<(String, String)>,
}
#[derive(Clone, Default)]
pub struct FakeIni(pub Rc<RefCell<IniState>>);
impl IniStore for FakeIni {
    fn read(&self, puuid: &str) -> anyhow::Result<Option<String>> {
        Ok(self.0.borrow().files.get(puuid).cloned())
    }
    fn write(&self, puuid: &str, content: &str) -> anyhow::Result<bool> {
        let mut st = self.0.borrow_mut();
        st.writes.push((puuid.into(), content.into()));
        st.files.insert(puuid.into(), content.into());
        Ok(true)
    }
}

pub fn mine_server() -> Value { json!({"sens": 0.3}) }
pub fn owner_server() -> Value { json!({"sens": 0.8}) }

/// I saved my settings ("me"); friend "fr" is logged in with owner settings + owner ini.
pub struct Rig {
    pub riot: FakeRiot,
    pub probe: FakeProbe,
    pub ini: FakeIni,
    pub _dir: tempfile::TempDir,
    pub paths: AppPaths,
}
impl Rig {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::under(dir.path());
        Store::new(paths.clone())
            .save_mine(&MySettings {
                puuid: "me".into(),
                snapshot: Snapshot { server: mine_server(), ini: Some("my-ini".into()) },
                saved_at: "2026-11-25T21:40:00+07:00".into(),
            })
            .unwrap();
        let riot = FakeRiot::default();
        {
            let mut s = riot.0.borrow_mut();
            s.logged_in = Some("fr".into());
            s.settings.insert("fr".into(), owner_server());
        }
        let ini = FakeIni::default();
        ini.0.borrow_mut().files.insert("fr".into(), "owner-ini".into());
        Rig { riot, probe: FakeProbe::default(), ini, _dir: dir, paths }
    }
    pub fn store(&self) -> Store { Store::new(self.paths.clone()) }
    pub fn login(&self, puuid: &str) { self.riot.0.borrow_mut().logged_in = Some(puuid.into()); }
}

/// Test-only vault: XOR with a fixed key (not secure, just not plain text).
#[derive(Clone, Default)]
pub struct XorVault;
impl crate::vault::Vault for XorVault {
    fn seal(&self, plain: &[u8]) -> anyhow::Result<Vec<u8>> {
        let mut out = b"XV1".to_vec();
        out.extend(plain.iter().map(|b| b ^ 0x5a));
        Ok(out)
    }
    fn open(&self, sealed: &[u8]) -> anyhow::Result<Vec<u8>> {
        let body = sealed.strip_prefix(b"XV1").ok_or_else(|| anyhow::anyhow!("bad seal"))?;
        Ok(body.iter().map(|b| b ^ 0x5a).collect())
    }
}

/// XorVault whose `open` fails the next `fails` times (antivirus lock, etc.).
#[derive(Clone, Default)]
pub struct FlakyVault(pub std::rc::Rc<std::cell::Cell<u32>>);
impl crate::vault::Vault for FlakyVault {
    fn seal(&self, plain: &[u8]) -> anyhow::Result<Vec<u8>> {
        XorVault.seal(plain)
    }
    fn open(&self, sealed: &[u8]) -> anyhow::Result<Vec<u8>> {
        let left = self.0.get();
        if left > 0 {
            self.0.set(left - 1);
            anyhow::bail!("file locked");
        }
        XorVault.open(sealed)
    }
}

/// Fake Riot Client: records calls, holds the live session file and a running game.
#[derive(Default)]
pub struct ClientState {
    pub live: Option<String>,
    pub game: Option<crate::riot_client::Game>,
    pub calls: Vec<String>,
    pub no_install: bool,
    pub fail_write: bool,
    pub fail_stop: bool,
    pub client_running: bool,
}
#[derive(Clone, Default)]
pub struct FakeClient(pub Rc<RefCell<ClientState>>);
impl crate::riot_client::RiotClientControl for FakeClient {
    fn running_game(&self) -> Option<crate::riot_client::Game> {
        self.0.borrow().game
    }
    fn client_path(&self) -> anyhow::Result<std::path::PathBuf> {
        if self.0.borrow().no_install {
            anyhow::bail!("Không tìm thấy Riot Client");
        }
        Ok("C:/Riot/RiotClientServices.exe".into())
    }
    fn client_running(&self) -> bool {
        self.0.borrow().client_running
    }
    fn stop_client(&self) -> anyhow::Result<()> {
        if self.0.borrow().fail_stop {
            anyhow::bail!("Không tắt được Riot Client");
        }
        let mut st = self.0.borrow_mut();
        st.calls.push("stop".into());
        st.client_running = false;
        Ok(())
    }
    fn start_client(&self, launch: Option<crate::riot_client::Game>) -> anyhow::Result<()> {
        self.0.borrow_mut().calls.push(format!("start:{launch:?}"));
        Ok(())
    }
    fn read_session(&self) -> anyhow::Result<Option<String>> {
        Ok(self.0.borrow().live.clone())
    }
    fn write_session(&self, yaml: &str) -> anyhow::Result<()> {
        if self.0.borrow().fail_write {
            anyhow::bail!("disk full");
        }
        let mut s = self.0.borrow_mut();
        s.calls.push("write".into());
        s.live = Some(yaml.to_string());
        Ok(())
    }
    fn remove_session(&self) -> anyhow::Result<()> {
        let mut s = self.0.borrow_mut();
        s.calls.push("remove".into());
        s.live = None;
        Ok(())
    }
}

/// Fake shop API: returns a scripted result and records the refresh values it got.
pub enum ShopScript {
    Ok(Vec<crate::shop::cache::Offer>, String),
    Rejected,
    Partial(String),
    Fail,
}
pub struct FakeShopApi {
    pub script: RefCell<ShopScript>,
    pub calls: RefCell<Vec<String>>,
}
impl FakeShopApi {
    pub fn new(script: ShopScript) -> Self {
        Self { script: RefCell::new(script), calls: RefCell::new(vec![]) }
    }
}
impl crate::shop::api::ShopApi for FakeShopApi {
    fn read(&self, refresh: &str) -> Result<crate::shop::api::ShopRead, crate::shop::api::ShopApiError> {
        use crate::shop::api::{ShopApiError, ShopRead};
        self.calls.borrow_mut().push(refresh.to_string());
        match &*self.script.borrow() {
            ShopScript::Ok(o, r) => Ok(ShopRead { offers: o.clone(), new_refresh: r.clone() }),
            ShopScript::Rejected => Err(ShopApiError::SessionRejected),
            ShopScript::Partial(r) => Err(ShopApiError::Partial { new_refresh: r.clone(), error: anyhow::anyhow!("store") }),
            ShopScript::Fail => Err(ShopApiError::Other(anyhow::anyhow!("network"))),
        }
    }
}
