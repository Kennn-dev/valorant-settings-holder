//! Riot Client on this PC: which game is running, stop/start the client,
//! and the "Stay signed in" session file. Never touches game memory and
//! never clicks Riot's Sign out.
use anyhow::{anyhow, Context};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};

pub const MSG_NO_RIOT: &str = "Không tìm thấy Riot Client trên máy";
pub const MSG_STOP_FAILED: &str = "Không tắt được Riot Client";
pub const SESSION_FILE: &str = "RiotGamesPrivateSettings.yaml";
const RIOT_PROCESSES: [&str; 5] =
    ["Riot Client", "RiotClientServices", "RiotClientUx", "RiotClientUxRender", "RiotClientCrashHandler"];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    Valorant,
    League,
}

impl Game {
    pub fn launch_args(self) -> [&'static str; 2] {
        match self {
            Game::Valorant => ["--launch-product=valorant", "--launch-patchline=live"],
            Game::League => ["--launch-product=league_of_legends", "--launch-patchline=live"],
        }
    }
}

pub trait RiotClientControl {
    fn running_game(&self) -> Option<Game>;
    /// Any Riot Client process is running.
    fn client_running(&self) -> bool;
    fn client_path(&self) -> anyhow::Result<PathBuf>;
    fn stop_client(&self) -> anyhow::Result<()>;
    fn start_client(&self, launch: Option<Game>) -> anyhow::Result<()>;
    fn read_session(&self) -> anyhow::Result<Option<String>>;
    fn write_session(&self, yaml: &str) -> anyhow::Result<()>;
    fn remove_session(&self) -> anyhow::Result<()>;
}

pub struct WindowsRiotClient {
    /// `C:\ProgramData\Riot Games\RiotClientInstalls.json`
    pub install_json: PathBuf,
    /// `%LocalAppData%\Riot Games\Riot Client\Data`
    pub data_dir: PathBuf,
}

#[derive(Deserialize)]
struct Installs {
    rc_default: String,
}

fn process_names() -> Vec<String> {
    let mut sys = System::new_with_specifics(RefreshKind::nothing());
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    sys.processes().values().map(|p| p.name().to_string_lossy().into_owned()).collect()
}

/// Riot Client counts as running when a process that holds the session or
/// its window is alive. The crash handler often lingers after Riot exits and
/// holds no session, so it alone doesn't count (it is still stopped).
pub fn client_is_running(process_names: &[String]) -> bool {
    process_names.iter().any(|n| {
        let n = stem(n);
        n != "RiotClientCrashHandler" && RIOT_PROCESSES.contains(&n)
    })
}

fn stem(name: &str) -> &str {
    name.strip_suffix(".exe").or_else(|| name.strip_suffix(".EXE")).unwrap_or(name)
}

impl WindowsRiotClient {
    fn session_path(&self) -> PathBuf {
        self.data_dir.join(SESSION_FILE)
    }
}

impl RiotClientControl for WindowsRiotClient {
    fn client_running(&self) -> bool {
        client_is_running(&process_names())
    }

    fn running_game(&self) -> Option<Game> {
        process_names().iter().find_map(|n| {
            let n = stem(n);
            if n.starts_with("VALORANT") {
                Some(Game::Valorant)
            } else if n.starts_with("League") {
                Some(Game::League)
            } else {
                None
            }
        })
    }

    fn client_path(&self) -> anyhow::Result<PathBuf> {
        let raw = std::fs::read_to_string(&self.install_json).map_err(|_| anyhow!(MSG_NO_RIOT))?;
        let i: Installs = serde_json::from_str(&raw).map_err(|_| anyhow!(MSG_NO_RIOT))?;
        if i.rc_default.trim().is_empty() {
            return Err(anyhow!(MSG_NO_RIOT));
        }
        Ok(PathBuf::from(i.rc_default))
    }

    fn stop_client(&self) -> anyhow::Result<()> {
        let mut sys = System::new_with_specifics(RefreshKind::nothing());
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        for p in sys.processes().values() {
            if RIOT_PROCESSES.contains(&stem(&p.name().to_string_lossy())) {
                p.kill();
            }
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            if !client_is_running(&process_names()) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        Err(anyhow!(MSG_STOP_FAILED))
    }

    fn start_client(&self, launch: Option<Game>) -> anyhow::Result<()> {
        let path = self.client_path()?;
        let mut cmd = std::process::Command::new(&path);
        match launch {
            Some(g) => cmd.args(g.launch_args()),
            None => cmd.arg("--launch-product=riot_client"),
        };
        cmd.spawn().with_context(|| format!("start {}", path.display()))?;
        Ok(())
    }

    fn read_session(&self) -> anyhow::Result<Option<String>> {
        match std::fs::read_to_string(self.session_path()) {
            Ok(s) => Ok(Some(s)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn write_session(&self, yaml: &str) -> anyhow::Result<()> {
        std::fs::create_dir_all(&self.data_dir)?;
        // Write then rename, so a failure never leaves a half-written session file.
        let tmp = self.data_dir.join(format!("{SESSION_FILE}.tmp"));
        std::fs::write(&tmp, yaml)?;
        std::fs::rename(&tmp, self.session_path())?;
        Ok(())
    }

    fn remove_session(&self) -> anyhow::Result<()> {
        match std::fs::remove_file(self.session_path()) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_handler_alone_is_not_a_running_client() {
        assert!(!client_is_running(&["RiotClientCrashHandler.exe".into(), "explorer.exe".into()]));
        assert!(client_is_running(&["RiotClientServices.exe".into()]));
        assert!(client_is_running(&["Riot Client.exe".into()]));
    }

    #[test]
    fn launch_args_per_game() {
        assert_eq!(Game::Valorant.launch_args(), ["--launch-product=valorant", "--launch-patchline=live"]);
        assert_eq!(Game::League.launch_args(), ["--launch-product=league_of_legends", "--launch-patchline=live"]);
    }

    #[test]
    fn client_path_from_install_json() {
        let dir = tempfile::tempdir().unwrap();
        let j = dir.path().join("RiotClientInstalls.json");
        std::fs::write(&j, r#"{"rc_default":"D:/Riot Games/Riot Client/RiotClientServices.exe"}"#).unwrap();
        let c = WindowsRiotClient { install_json: j, data_dir: dir.path().into() };
        assert_eq!(c.client_path().unwrap(), std::path::PathBuf::from("D:/Riot Games/Riot Client/RiotClientServices.exe"));
    }

    #[test]
    fn missing_install_json_is_clear_error() {
        let dir = tempfile::tempdir().unwrap();
        let c = WindowsRiotClient { install_json: dir.path().join("nope.json"), data_dir: dir.path().into() };
        assert_eq!(c.client_path().unwrap_err().to_string(), MSG_NO_RIOT);
    }

    #[test]
    fn session_file_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let c = WindowsRiotClient { install_json: dir.path().join("x"), data_dir: dir.path().join("Data") };
        assert_eq!(c.read_session().unwrap(), None);
        c.write_session("abc").unwrap();
        assert_eq!(c.read_session().unwrap().as_deref(), Some("abc"));
        c.remove_session().unwrap();
        assert_eq!(c.read_session().unwrap(), None);
        c.remove_session().unwrap();
    }
}
