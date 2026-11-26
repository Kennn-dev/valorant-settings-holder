//! Is the Valorant game process running?
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};

pub const GAME_PROCESS: &str = "VALORANT-Win64-Shipping.exe";

pub trait GameProbe {
    fn game_running(&self) -> bool;
}

pub struct SysProbe;

impl GameProbe for SysProbe {
    fn game_running(&self) -> bool {
        let mut sys = System::new_with_specifics(RefreshKind::nothing());
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        sys.processes()
            .values()
            .any(|p| p.name().eq_ignore_ascii_case(GAME_PROCESS))
    }
}
