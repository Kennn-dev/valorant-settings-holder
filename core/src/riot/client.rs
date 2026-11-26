//! HTTP implementation of [`RiotApi`]: local Riot Client API for the token,
//! player-preferences service for settings. Never touches game memory.
use super::{endpoints as ep, lockfile, RiotApi, Session};
use crate::codec;
use anyhow::{bail, Context};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;

pub struct HttpRiotApi {
    lockfile_path: PathBuf,
    /// Only ever used for https://127.0.0.1 — the Riot Client's self-signed cert.
    local: reqwest::blocking::Client,
    remote: reqwest::blocking::Client,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TokenResponse {
    access_token: String,
    token: String,
    subject: String,
}

#[derive(Deserialize)]
struct PrefResponse {
    data: String,
}

impl HttpRiotApi {
    pub fn new(lockfile_path: PathBuf) -> Self {
        let local = reqwest::blocking::Client::builder()
            .danger_accept_invalid_certs(true)
            .timeout(Duration::from_secs(3))
            .build()
            .expect("local http client");
        let remote = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .expect("remote http client");
        Self { lockfile_path, local, remote }
    }
}

#[derive(Deserialize)]
struct ChatSession {
    game_name: String,
    game_tag: String,
}

impl HttpRiotApi {
    /// Best effort `GameName#Tag` from the local chat session.
    fn riot_id(&self, port: u16, password: &str) -> Option<String> {
        let url = format!("https://127.0.0.1:{port}{}", ep::LOCAL_CHAT_SESSION_PATH);
        let c: ChatSession = self
            .local
            .get(url)
            .basic_auth("riot", Some(password))
            .send()
            .ok()?
            .json()
            .ok()?;
        (!c.game_name.is_empty()).then(|| format!("{}#{}", c.game_name, c.game_tag))
    }
}

impl RiotApi for HttpRiotApi {
    fn session(&self) -> anyhow::Result<Option<Session>> {
        let Ok(raw) = std::fs::read_to_string(&self.lockfile_path) else {
            return Ok(None);
        };
        let Some(lf) = lockfile::parse(&raw) else {
            return Ok(None);
        };
        let url = format!("https://127.0.0.1:{}{}", lf.port, ep::LOCAL_TOKEN_PATH);
        let resp = self
            .local
            .get(url)
            .basic_auth("riot", Some(&lf.password))
            .send()
            .context("riot client not reachable")?;
        if !resp.status().is_success() {
            // Client running but not logged in (or stale lockfile).
            return Ok(None);
        }
        let t: TokenResponse = resp.json().context("unexpected token response")?;
        let display_name = self
            .riot_id(lf.port, &lf.password)
            .unwrap_or_else(|| t.subject.chars().take(8).collect());
        Ok(Some(Session {
            display_name,
            puuid: t.subject,
            access_token: t.access_token,
            entitlement: t.token,
        }))
    }

    fn get_settings(&self, s: &Session) -> anyhow::Result<Value> {
        let resp = self
            .remote
            .get(format!("{}{}", ep::PREF_HOST, ep::PREF_GET_PATH))
            .bearer_auth(&s.access_token)
            .header("X-Riot-Entitlements-JWT", &s.entitlement)
            .send()?;
        if !resp.status().is_success() {
            bail!("get settings failed: HTTP {}", resp.status());
        }
        let p: PrefResponse = resp.json()?;
        codec::decode(&p.data)
    }

    fn put_settings(&self, s: &Session, v: &Value) -> anyhow::Result<()> {
        let body = json!({ "type": ep::PREF_TYPE, "data": codec::encode(v)? });
        let resp = self
            .remote
            .put(format!("{}{}", ep::PREF_HOST, ep::PREF_PUT_PATH))
            .bearer_auth(&s.access_token)
            .header("X-Riot-Entitlements-JWT", &s.entitlement)
            .json(&body)
            .send()?;
        if !resp.status().is_success() {
            bail!("save settings failed: HTTP {}", resp.status());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::riot::RiotApi;

    #[test]
    fn session_none_without_lockfile() {
        let api = HttpRiotApi::new("/definitely/not/here/lockfile".into());
        assert!(api.session().unwrap().is_none());
    }
}
