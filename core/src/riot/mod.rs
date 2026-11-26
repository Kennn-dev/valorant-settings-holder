pub mod client;
pub mod endpoints;
pub mod lockfile;

use serde_json::Value;

/// A logged-in Riot Client session.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub puuid: String,
    /// `GameName#Tag`, or the first 8 chars of the puuid when unknown.
    pub display_name: String,
    pub access_token: String,
    pub entitlement: String,
}

/// Everything the app needs from Riot. `session()` returns `Ok(None)` when
/// no Riot Client is running / logged in.
pub trait RiotApi {
    fn session(&self) -> anyhow::Result<Option<Session>>;
    fn get_settings(&self, s: &Session) -> anyhow::Result<Value>;
    fn put_settings(&self, s: &Session, v: &Value) -> anyhow::Result<()>;
}
