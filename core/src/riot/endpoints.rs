//! Riot endpoints. PROVISIONAL — confirm with the Task 1 spike
//! (spike/README.md) before relying on them.

/// Local Riot Client API (host 127.0.0.1, port from lockfile, basic auth `riot:<password>`).
pub const LOCAL_TOKEN_PATH: &str = "/entitlements/v1/token";

/// Player-preferences service.
pub const PREF_HOST: &str = "https://player-preferences-usw2.pp.sgp.pvp.net";
pub const PREF_GET_PATH: &str = "/playerPref/v3/getPreference/Ares.PlayerSettings";
pub const PREF_PUT_PATH: &str = "/playerPref/v3/savePreference";
pub const PREF_TYPE: &str = "Ares.PlayerSettings";
/// Local: current Riot ID (`game_name`, `game_tag`).
pub const LOCAL_CHAT_SESSION_PATH: &str = "/chat/v1/session";
