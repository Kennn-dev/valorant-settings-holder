//! Wires the real implementations into one shared `Carrier`.
use carrier_core::carrier::Carrier;
use carrier_core::ini::FsIniStore;
use carrier_core::paths::AppPaths;
use carrier_core::probe::SysProbe;
use carrier_core::riot::client::HttpRiotApi;
use carrier_core::store::Store;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub type RealCarrier = Carrier<HttpRiotApi, SysProbe, FsIniStore>;
pub type Shared = Arc<Mutex<RealCarrier>>;

fn env_dir(var: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

pub fn build() -> Shared {
    let appdata = env_dir("APPDATA");
    let local = env_dir("LOCALAPPDATA");
    let paths = AppPaths::under(&appdata.join("valorant-settings-carrier"));
    let carrier = Carrier::new(
        HttpRiotApi::new(local.join("Riot Games").join("Riot Client").join("Config").join("lockfile")),
        SysProbe,
        FsIniStore::new(local.join("VALORANT").join("Saved").join("Config")),
        Store::new(paths),
    );
    Arc::new(Mutex::new(carrier))
}
