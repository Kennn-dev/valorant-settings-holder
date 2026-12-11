//! Saved Riot accounts (`accounts.dat`): labels, optional credentials for
//! copying, and each account's saved "Stay signed in" session. The whole file
//! is sealed with a [`Vault`]; secrets never leave through [`AccountView`].
use crate::vault::Vault;
use anyhow::{anyhow, Context};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MSG_LABEL_REQUIRED: &str = "Nhập tên gợi nhớ";

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Account {
    pub id: String,
    pub label: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub is_main: bool,
    /// Content of `RiotGamesPrivateSettings.yaml` for this account.
    pub session: Option<String>,
    pub session_saved_at: Option<String>,
    pub needs_relogin: bool,
    /// Riot account id (`sub`) the saved session belongs to, once known.
    /// Guards against filing another account's session under this one.
    #[serde(default)]
    pub riot_sub: Option<String>,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum SessionState {
    Ready,
    Never,
    NeedsRelogin,
}

impl Account {
    pub fn session_state(&self) -> SessionState {
        if self.needs_relogin {
            SessionState::NeedsRelogin
        } else if self.session.is_some() {
            SessionState::Ready
        } else {
            SessionState::Never
        }
    }
}

/// What the UI may see about an account: no password, no session.
#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: String,
    pub label: String,
    pub username: Option<String>,
    pub has_password: bool,
    pub is_main: bool,
    pub is_active: bool,
    pub session: SessionState,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct AccountsFile {
    pub accounts: Vec<Account>,
    /// Account whose session currently sits in Riot Client.
    pub active_id: Option<String>,
}

fn clean(v: Option<String>) -> Option<String> {
    v.filter(|s| !s.is_empty())
}

fn label_of(label: &str) -> anyhow::Result<String> {
    let l = label.trim();
    if l.is_empty() {
        return Err(anyhow!(MSG_LABEL_REQUIRED));
    }
    Ok(l.to_string())
}

impl AccountsFile {
    pub fn add(&mut self, label: &str, username: Option<String>, password: Option<String>) -> anyhow::Result<String> {
        let id = uuid::Uuid::new_v4().to_string();
        self.accounts.push(Account {
            id: id.clone(),
            label: label_of(label)?,
            username: clean(username),
            password: clean(password),
            is_main: false,
            session: None,
            session_saved_at: None,
            needs_relogin: false,
            riot_sub: None,
        });
        Ok(id)
    }

    /// `password: None` (or empty) keeps the saved password.
    pub fn update(&mut self, id: &str, label: &str, username: Option<String>, password: Option<String>) -> anyhow::Result<()> {
        let label = label_of(label)?;
        let a = self.get_mut(id).ok_or_else(|| anyhow!("Không tìm thấy acc"))?;
        a.label = label;
        a.username = clean(username);
        // Edit form leaves the password box empty to keep the saved one.
        if let Some(p) = clean(password) {
            a.password = Some(p);
        }
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> anyhow::Result<()> {
        let before = self.accounts.len();
        self.accounts.retain(|a| a.id != id);
        if self.accounts.len() == before {
            return Err(anyhow!("Không tìm thấy acc"));
        }
        if self.active_id.as_deref() == Some(id) {
            self.active_id = None;
        }
        Ok(())
    }

    pub fn set_main(&mut self, id: &str, main: bool) -> anyhow::Result<()> {
        if self.get(id).is_none() {
            return Err(anyhow!("Không tìm thấy acc"));
        }
        for a in &mut self.accounts {
            if a.id == id {
                a.is_main = main;
            } else if main {
                a.is_main = false;
            }
        }
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Account> {
        self.accounts.iter_mut().find(|a| a.id == id)
    }

    pub fn views(&self) -> Vec<AccountView> {
        self.accounts
            .iter()
            .map(|a| AccountView {
                id: a.id.clone(),
                label: a.label.clone(),
                username: a.username.clone(),
                has_password: a.password.is_some(),
                is_main: a.is_main,
                is_active: self.active_id.as_deref() == Some(a.id.as_str()),
                session: a.session_state(),
            })
            .collect()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// The file exists but cannot be opened (other PC / other Windows user / damaged).
    #[error("Không đọc được danh sách acc (file từ máy hoặc tài khoản Windows khác?)")]
    Unreadable(#[source] anyhow::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub struct AccountStore<V: Vault> {
    path: PathBuf,
    vault: V,
}

impl<V: Vault> AccountStore<V> {
    pub fn new(path: PathBuf, vault: V) -> Self {
        Self { path, vault }
    }

    pub fn load(&self) -> Result<AccountsFile, StoreError> {
        let sealed = match std::fs::read(&self.path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(AccountsFile::default()),
            Err(e) => return Err(e.into()),
        };
        let plain = self.vault.open(&sealed).map_err(StoreError::Unreadable)?;
        serde_json::from_slice(&plain).map_err(|e| StoreError::Unreadable(e.into()))
    }

    /// Atomic write. Refuses whenever the existing file cannot be read back
    /// (other PC, damaged, or locked by antivirus), so it is never replaced
    /// by data that did not come from it.
    pub fn save(&self, f: &AccountsFile) -> anyhow::Result<()> {
        if self.path.exists() {
            if let Err(e) = self.load() {
                return Err(anyhow::Error::new(e).context("accounts.dat can't be read; refusing to overwrite"));
            }
        }
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let sealed = self.vault.seal(&serde_json::to_vec(f)?)?;
        let tmp = self.path.with_extension("tmp");
        std::fs::write(&tmp, sealed).context("write accounts.tmp")?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fakes::XorVault;

    fn store(dir: &tempfile::TempDir) -> AccountStore<XorVault> {
        AccountStore::new(dir.path().join("accounts.dat"), XorVault)
    }

    #[test]
    fn save_refuses_when_existing_file_cannot_be_read() {
        // A directory at the path makes the read fail with an I/O error
        // (stands in for a sharing violation from antivirus on Windows).
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("accounts.dat")).unwrap();
        let s = store(&dir);
        assert!(matches!(s.load(), Err(StoreError::Io(_))));
        assert!(s.save(&AccountsFile::default()).is_err());
        assert!(dir.path().join("accounts.dat").is_dir(), "left untouched");
    }

    #[test]
    fn roundtrip_through_vault() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        let mut f = AccountsFile::default();
        let id = f.add("Nhat", Some("nhat_main".into()), Some("pw-123".into())).unwrap();
        f.get_mut(&id).unwrap().session = Some("session-yaml".into());
        s.save(&f).unwrap();
        let raw = std::fs::read(dir.path().join("accounts.dat")).unwrap();
        let raw_text = String::from_utf8_lossy(&raw);
        assert!(!raw_text.contains("pw-123") && !raw_text.contains("nhat_main"));
        assert_eq!(s.load().unwrap(), f);
    }

    #[test]
    fn missing_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(store(&dir).load().unwrap(), AccountsFile::default());
    }

    #[test]
    fn unreadable_file_is_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("accounts.dat");
        std::fs::write(&path, b"from another pc").unwrap();
        let s = store(&dir);
        assert!(matches!(s.load(), Err(StoreError::Unreadable(_))));
        assert!(s.save(&AccountsFile::default()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"from another pc");
    }

    #[test]
    fn add_trims_and_requires_label() {
        let mut f = AccountsFile::default();
        assert_eq!(f.add("   ", None, None).unwrap_err().to_string(), "Nhập tên gợi nhớ");
        let id = f.add("  Bạn A ", Some("".into()), Some("".into())).unwrap();
        let a = f.get(&id).unwrap();
        assert_eq!(a.label, "Bạn A");
        assert_eq!(a.username, None);
        assert_eq!(a.password, None);
    }

    #[test]
    fn set_main_is_exclusive() {
        let mut f = AccountsFile::default();
        let a = f.add("A", None, None).unwrap();
        let b = f.add("B", None, None).unwrap();
        f.set_main(&a, true).unwrap();
        f.set_main(&b, true).unwrap();
        assert!(!f.get(&a).unwrap().is_main);
        assert!(f.get(&b).unwrap().is_main);
        f.set_main(&b, false).unwrap();
        assert!(!f.get(&b).unwrap().is_main);
    }

    #[test]
    fn remove_active_clears_active_id() {
        let mut f = AccountsFile::default();
        let a = f.add("A", None, None).unwrap();
        f.active_id = Some(a.clone());
        f.remove(&a).unwrap();
        assert_eq!(f.active_id, None);
        assert!(f.accounts.is_empty());
        assert!(f.remove("nope").is_err());
    }

    #[test]
    fn session_state_mapping() {
        let mut f = AccountsFile::default();
        let a = f.add("A", None, None).unwrap();
        assert_eq!(f.get(&a).unwrap().session_state(), SessionState::Never);
        f.get_mut(&a).unwrap().session = Some("s".into());
        assert_eq!(f.get(&a).unwrap().session_state(), SessionState::Ready);
        f.get_mut(&a).unwrap().needs_relogin = true;
        assert_eq!(f.get(&a).unwrap().session_state(), SessionState::NeedsRelogin);
    }

    #[test]
    fn account_view_has_no_secrets() {
        let mut f = AccountsFile::default();
        let a = f.add("A", Some("user_a".into()), Some("s3cret-pw".into())).unwrap();
        f.get_mut(&a).unwrap().session = Some("SESSION-COOKIE-XYZ".into());
        f.active_id = Some(a.clone());
        let views = f.views();
        let json = serde_json::to_string(&views).unwrap();
        assert!(!json.contains("s3cret-pw") && !json.contains("SESSION-COOKIE-XYZ"), "{json}");
        assert!(views[0].has_password && views[0].is_active);
        assert_eq!(views[0].username.as_deref(), Some("user_a"));
        assert!(json.contains("\"session\":\"ready\""), "{json}");
    }

    #[test]
    fn update_without_password_keeps_existing() {
        let mut f = AccountsFile::default();
        let a = f.add("A", None, Some("keep-me".into())).unwrap();
        f.update(&a, "A", None, None).unwrap();
        assert_eq!(f.get(&a).unwrap().password.as_deref(), Some("keep-me"));
    }

    #[test]
    fn update_changes_fields() {
        let mut f = AccountsFile::default();
        let a = f.add("A", None, None).unwrap();
        f.update(&a, "A2", Some("u".into()), Some("p".into())).unwrap();
        let acc = f.get(&a).unwrap();
        assert_eq!((acc.label.as_str(), acc.username.as_deref(), acc.password.as_deref()), ("A2", Some("u"), Some("p")));
        assert!(f.update(&a, " ", None, None).is_err());
    }
}
