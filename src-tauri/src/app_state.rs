//! Wires the real implementations: v1 `Carrier` (Valorant settings) and the
//! v2 `Switcher` (accounts), plus config and the log.
use carrier_core::accounts::AccountStore;
use carrier_core::applog::RotatingLog;
use carrier_core::carrier::Carrier;
use carrier_core::config::{load_config, AppConfig};
use carrier_core::ini::FsIniStore;
use carrier_core::migrate::migrate_v1;
use carrier_core::paths::{AppPaths, DATA_DIR_NAME, V1_DATA_DIR_NAME};
use carrier_core::probe::SysProbe;
use carrier_core::riot::client::HttpRiotApi;
use carrier_core::riot_client::WindowsRiotClient;
use carrier_core::shop::api::HttpShopApi;
use carrier_core::store::Store;
use carrier_core::switcher::Switcher;
use carrier_core::vault::DpapiVault;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub type RealCarrier = Carrier<HttpRiotApi, SysProbe, FsIniStore>;
pub type RealSwitcher = Switcher<WindowsRiotClient, DpapiVault>;

pub struct AppState {
    pub carrier: Mutex<RealCarrier>,
    pub switcher: Mutex<RealSwitcher>,
    pub config: Mutex<AppConfig>,
    pub paths: AppPaths,
    pub log: RotatingLog,
    pub shop_api: HttpShopApi,
    /// Serializes `shop-cache.json` read-modify-write.
    pub shop_cache: Mutex<()>,
    /// Skin catalogue download attempts this run, per language.
    pub catalog_gate: Mutex<std::collections::HashMap<String, carrier_core::shop::catalog::FetchGate>>,
    /// Shop reads (session mid-rotation) and switch/add/sign-out exclude
    /// each other; quitting and updating wait until it is idle.
    pub busy: Mutex<carrier_core::busy::Gate>,
}

impl AppState {
    /// Waits (≤ 30 s) until no shop read or account switch is in flight, so
    /// quitting or updating never drops a session Riot just rotated.
    pub fn wait_idle(&self) {
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(30) {
            if self.busy.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_idle() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }

    /// The user picked English in the app.
    pub fn is_en(&self) -> bool {
        self.config.lock().unwrap_or_else(std::sync::PoisonError::into_inner).lang == carrier_core::config::Lang::En
    }
}

pub type Shared = Arc<AppState>;

fn env_dir(var: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

pub fn build() -> Shared {
    let appdata = env_dir("APPDATA");
    let local = env_dir("LOCALAPPDATA");
    let program_data = env_dir("ProgramData");
    let root = appdata.join(DATA_DIR_NAME);
    // First v2 run: copy (never move) v1 settings and backups.
    let _ = migrate_v1(&appdata.join(V1_DATA_DIR_NAME), &root);
    let paths = AppPaths::under(&root);
    let riot_dir = local.join("Riot Games").join("Riot Client");
    let carrier = Carrier::new(
        HttpRiotApi::new(riot_dir.join("Config").join("lockfile")),
        SysProbe,
        FsIniStore::new(local.join("VALORANT").join("Saved").join("Config")),
        Store::new(paths.clone()),
    );
    let switcher = Switcher::new(
        WindowsRiotClient {
            install_json: program_data.join("Riot Games").join("RiotClientInstalls.json"),
            data_dir: riot_dir.join("Data"),
        },
        AccountStore::new(paths.accounts.clone(), DpapiVault),
    );
    Arc::new(AppState {
        carrier: Mutex::new(carrier),
        switcher: Mutex::new(switcher),
        config: Mutex::new(load_config(&paths.config)),
        log: RotatingLog::new(paths.logs_dir.clone()),
        shop_api: HttpShopApi,
        shop_cache: Mutex::new(()),
        catalog_gate: Mutex::new(Default::default()),
        busy: Mutex::new(Default::default()),
        paths,
    })
}
