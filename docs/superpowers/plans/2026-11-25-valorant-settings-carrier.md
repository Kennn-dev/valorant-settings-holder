# Valorant Settings Carrier Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Windows tray app that saves the user's Valorant settings and, on the user's click, applies them to the borrowed account logged in on this PC and later restores the owner's settings — never losing the owner's original, even after a crash.

> **Revision 2 (2026-11-26):** spec v2 switched to manual apply/restore after the spike. Tasks 1–4 stand as done. Old Tasks 5–6 (auto `decide` + polling `Engine`) are **superseded** by new Tasks 5–6 below; old Tasks 7–8 replaced too.

**Architecture:** Tauri 2 app. All logic lives in the `core/` crate (carrier-core): codec, file store, Riot API client, local INI, process check, and a `Carrier` with three user actions (`save_mine`, `apply`, `restore`) plus a read-only `status()`. Side effects sit behind traits (`RiotApi`, `GameProbe`, `IniStore`) so `Carrier` is tested with fakes on any OS. The Tauri shell polls `status()` every 2 s for the UI and for the "game exited with pending restore" notification. React only displays status and calls commands.

**Tech Stack:** Tauri 2, Rust (reqwest with rustls, serde_json, base64, flate2, sysinfo, chrono, tempfile for tests), tauri-plugin-notification, tauri-plugin-dialog, React 18 + TypeScript + Vite, Vitest + Testing Library.

**Spec:** `docs/superpowers/specs/2026-11-25-valorant-settings-carrier-design.md`

## Global Constraints

- Windows only. Pure modules (codec, store, decide, engine, lockfile parsing) must also build and test on Linux (`cargo test` with no Windows APIs in those files).
- Never read or write game memory and never inject anything. The only access is HTTP to the Riot Client local API / Riot preference service, plus file reads/writes.
- No network calls except Riot endpoints. No telemetry.
- Data dir: `%AppData%\valorant-settings-carrier\` → `my-settings.json`, `backups\<puuid>.json`, `backups\<puuid>.json.prev`, `config.json`.
- Apply/restore happen **only on user click**, never automatically. Buttons are usable whenever the Riot local API answers (`session()` is `Some`).
- Apply: always back up the owner first; **skip overwriting** the backup only when the existing backup is `pending` AND the account's current settings equal mine.
- Before overwriting any backup file, copy the old one to `<puuid>.json.prev`.
- No autostart. Close (X) = hide to tray. Tray menu `Mở` / `Thoát`. Quit with any `pending` backup → dialog `Acc "<tên>" chưa được trả settings.` with `Trả ngay rồi thoát` (only if that account is logged in and the API answers) / `Vẫn thoát` / `Hủy`.
- Windows notification only when the window is hidden and the game process goes running → not running while the logged-in account has a `pending` backup: `Acc "<tên>" chưa được trả settings. Mở app để trả.`
- UI text is Vietnamese, using the strings in spec §5.3–5.5 verbatim.
- Game process name: `VALORANT-Win64-Shipping.exe`. Lockfile: `%LocalAppData%\Riot Games\Riot Client\Config\lockfile`. INI: `%LocalAppData%\VALORANT\Saved\Config\<puuid>-<region>\Windows\GameUserSettings.ini`.

## Review Focus

1. **"Áp" clicked twice (or after a crash) on the same account**: the second click must keep the original owner backup, not replace it with my settings. → Task 5 test `apply_twice_keeps_original_backup`.
2. **Riot Client closed / lockfile stale / never launched the game**: status shows unavailable, buttons disabled, nothing written. → Task 5 test `status_when_api_down_is_unavailable`.
3. **First login of that account on this PC (no INI folder)**: apply the server part only; restore must not create an INI folder. → Task 4 test `missing_account_dir_is_none_and_write_is_skipped`, Task 5 test `restore_without_ini_backup_skips_ini`.
4. **Restore fails (network blip)**: backup stays `pending`, error shown, a second click works. → Task 5 test `failed_restore_stays_pending`.
5. **"Trả lại" while a different account is logged in**: refused with a clear message; no write to the wrong account. → Task 5 test `restore_refused_for_other_account`.

---

### Task 1: Spike: confirm Riot endpoints and apply/restore timing (throwaway, manual, Windows)

**Files:**
- Create: `spike/README.md` (findings only; spike code is not kept)

**Interfaces:**
- Produces: confirmed values that later tasks use in `src-tauri/src/riot/endpoints.rs` (Task 3):
  - the local token endpoint (expected `GET https://127.0.0.1:{port}/entitlements/v1/token`, basic auth `riot:{password}` → `accessToken`, `token` (entitlement), `subject` (puuid))
  - the preference GET/PUT URLs (expected `GET https://player-preferences-usw2.pp.sgp.pvp.net/playerPref/v3/getPreference/Ares.PlayerSettings` and `PUT …/playerPref/v3/savePreference` with body `{"type":"Ares.PlayerSettings","data":"<b64>"}`), required headers, and whether the host varies by region
  - the encoding of `data` (expected base64 of raw-deflate JSON)
  - the list `IGNORED_KEYS` of JSON keys that change on every save (timestamps/versions), for equality checks
  - **timing answer**: does the game overwrite server settings on exit? Does it pick up a PUT while running?

- [ ] **Step 1:** Cross-check expected endpoints against MAOS source (`github.com/ngluky/MAOS`) and `techchrism/valorant-api-docs`.
- [ ] **Step 2:** On Windows with a test account: read the lockfile, fetch the token, GET the preferences, decode, and save the JSON.
- [ ] **Step 3:** With the game closed, PUT a change (e.g. sensitivity) → launch the game → confirm the change shows. Then, with the game open, PUT another change → check whether it appears live, and whether it survives quitting the game.
- [ ] **Step 4:** GET twice without changes and diff → list the keys that differ (`IGNORED_KEYS`).
- [ ] **Step 5:** Write all answers in `spike/README.md`. **If the timing answer contradicts the spec's assumption, stop and report to the user before Task 5.**

### Task 2: Scaffold Tauri + React app with tray, close-to-tray

**Files:**
- Create: project via `npm create tauri-app@latest` (React + TS, npm) at repo root; `src-tauri/src/lib.rs`, `src-tauri/src/main.rs`
- Create: `src-tauri/src/paths.rs`
- Test: `src-tauri/src/paths.rs` (inline `#[cfg(test)]`)

**Interfaces:**
- Produces: `pub struct AppPaths { pub root: PathBuf, pub my_settings: PathBuf, pub backups_dir: PathBuf, pub config: PathBuf }`, `impl AppPaths { pub fn under(root: &Path) -> Self; pub fn backup(&self, puuid: &str) -> PathBuf; pub fn backup_prev(&self, puuid: &str) -> PathBuf }`

- [ ] **Step 1:** `git init`, scaffold, commit `chore: scaffold tauri app`.
- [ ] **Step 2: Failing test** `paths_layout`: `AppPaths::under("/x")` → `my_settings == /x/my-settings.json`, `backup("abc") == /x/backups/abc.json`, `backup_prev("abc") == /x/backups/abc.json.prev`, `config == /x/config.json`.
- [ ] **Step 3:** Run `cargo test -p valorant-settings-carrier paths` → FAIL.
- [ ] **Step 4:** Implement `AppPaths`. In `lib.rs`: create a tray icon with menu items `Mở` / `Thoát`; window `CloseRequested` → `prevent_close()` + `hide()`. (Quit confirmation comes in Task 8.)
- [ ] **Step 5:** `cargo test` → PASS; `npm run tauri dev` → closing the window hides it, tray `Mở` shows it.
- [ ] **Step 6:** Commit `feat: app paths and tray shell`.

### Task 3: Codec, lockfile parsing, Riot API client

**Files:**
- Create: `src-tauri/src/codec.rs`, `src-tauri/src/riot/mod.rs`, `src-tauri/src/riot/lockfile.rs`, `src-tauri/src/riot/endpoints.rs`, `src-tauri/src/riot/client.rs`
- Test: inline tests in `codec.rs`, `lockfile.rs`

**Interfaces:**
- Produces:
  - `codec::decode(b64: &str) -> anyhow::Result<serde_json::Value>`; `codec::encode(v: &serde_json::Value) -> anyhow::Result<String>`
  - `codec::settings_equal(a: &Value, b: &Value) -> bool`: compares after recursively removing `IGNORED_KEYS` (const in `codec.rs`, from Task 1)
  - `lockfile::Lockfile { pub port: u16, pub password: String }`; `lockfile::parse(s: &str) -> Option<Lockfile>` (format `name:pid:port:password:protocol`)
  - `pub struct Session { pub puuid: String, pub access_token: String, pub entitlement: String }`
  - `pub trait RiotApi { fn session(&self) -> anyhow::Result<Option<Session>>; fn get_settings(&self, s: &Session) -> anyhow::Result<Value>; fn put_settings(&self, s: &Session, v: &Value) -> anyhow::Result<()>; }`
  - `client::HttpRiotApi::new(lockfile_path: PathBuf) -> Self` implements `RiotApi` (`session()` → `Ok(None)` when the lockfile is missing; accepts the self-signed cert **only** for `127.0.0.1`)

- [ ] **Step 1: Failing tests:** `roundtrip` (encode→decode returns an equal Value for `{"a":1,"b":[true]}`); `decode_rejects_garbage` (`decode("!!")` is Err); `equal_ignores_ignored_keys` (two Values differing only in one `IGNORED_KEYS` key → true; differing in another key → false); `parse_lockfile` (`"Riot Client:1234:56789:pw:https"` → port 56789, password `pw`); `parse_lockfile_bad` (`"x:y"` → None).
- [ ] **Step 2:** `cargo test codec lockfile` → FAIL.
- [ ] **Step 3:** Implement with base64 standard + `flate2` raw Deflate (or whatever encoding Task 1 found); endpoints as consts in `endpoints.rs`; HTTP via blocking `reqwest`.
- [ ] **Step 4:** `cargo test` → PASS. Manual on Windows: a debug command prints the puuid and settings key count.
- [ ] **Step 5:** Commit `feat: codec and riot api client`.

### Task 4: Settings store and local INI

**Files:**
- Create: `src-tauri/src/store.rs`, `src-tauri/src/ini.rs`
- Test: inline tests using `tempfile::tempdir()`

**Interfaces:**
- Consumes: `AppPaths` (Task 2)
- Produces:
  - `#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] pub struct Snapshot { pub server: Value, pub ini: Option<String> }`
  - `pub struct MySettings { pub puuid: String, pub snapshot: Snapshot, pub saved_at: String /* RFC3339 */ }`
  - `#[serde(rename_all = "lowercase")] pub enum BackupStatus { Pending, Restored }`
  - `pub struct Backup { pub puuid: String, pub display_name: String, pub snapshot: Snapshot, pub status: BackupStatus, pub taken_at: String }`
  - `pub struct Store { paths: AppPaths }` with `load_mine() -> Result<Option<MySettings>>`, `save_mine(&MySettings) -> Result<()>`, `load_backup(puuid) -> Result<Option<Backup>>`, `write_backup(&Backup) -> Result<()>` (copies the existing file to `.prev` first), `mark_restored(puuid) -> Result<()>`, `pending() -> Result<Vec<Backup>>`
  - `pub trait IniStore { fn read(&self, puuid: &str) -> Result<Option<String>>; fn write(&self, puuid: &str, content: &str) -> Result<bool /* false = dir missing, skipped */>; }`; `ini::FsIniStore::new(config_root: PathBuf)` finds the dir whose name starts with `"{puuid}-"`
- [ ] **Step 1: Failing tests:** `mine_roundtrip`; `write_backup_keeps_prev` (write A then B → `.prev` holds A, main holds B); `pending_lists_only_pending`; `mark_restored_sets_status`; `ini_reads_account_dir` (dir `abc-ap/Windows/GameUserSettings.ini` → Some(content)); `missing_account_dir_is_none_and_write_is_skipped` (read → None, write → Ok(false), no dir created).
- [ ] **Step 2:** `cargo test store ini` → FAIL.
- [ ] **Step 3:** Implement. Write JSON atomically (write `.tmp`, then rename).
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit `feat: settings store and ini access`.

### Task 5: Carrier — manual save / apply / restore + status (replaces old Tasks 5–6)

**Files:**
- Delete: `core/src/decide.rs`, `core/src/engine.rs` (old auto logic; `probe.rs` stays)
- Create: `core/src/carrier.rs`, `core/src/notify.rs`
- Test: inline in both, reusing the fake `RiotApi` / `GameProbe` / `IniStore` pattern from the old engine tests

**Interfaces:**
- Consumes: `RiotApi`, `Session` (incl. `display_name`), `codec::settings_equal` (Task 3); `Store`, `Snapshot`, `Backup`, `BackupStatus`, `MySettings`, `IniStore` (Task 4); `GameProbe` (probe.rs)
- Produces:
```rust
#[derive(Serialize, Clone, PartialEq, Debug)] #[serde(rename_all = "camelCase")]
pub struct PendingItem { pub puuid: String, pub name: String }
#[derive(Serialize, Clone, PartialEq, Debug)] #[serde(rename_all = "camelCase")]
pub struct Status {
    pub api_available: bool,
    pub account: Option<String>,        // display name of logged-in account
    pub account_puuid: Option<String>,
    pub is_my_account: bool,
    pub game_running: bool,
    pub my_saved_at: Option<String>,
    pub pending: Vec<PendingItem>,
    pub can_save: bool,                 // api_available
    pub can_apply: bool,                // api && saved && !is_my_account
    pub can_restore: bool,              // api && logged-in puuid has a pending backup
}
pub struct Carrier<R: RiotApi, G: GameProbe, I: IniStore>;
impl Carrier { pub fn new(riot: R, probe: G, ini: I, store: Store) -> Self;
  pub fn status(&self) -> Status;                         // read-only, never writes
  pub fn save_mine(&self) -> anyhow::Result<String>;      // returns saved_at
  pub fn apply(&self) -> anyhow::Result<String>;          // returns account name
  pub fn restore(&self) -> anyhow::Result<String>; }      // returns account name
// notify.rs
pub fn exit_reminder(prev_game: bool, now: &Status, window_visible: bool) -> Option<String>
```
- Error messages (Vietnamese, shown in UI): no API → `Mở Valorant để dùng`; apply on own account → `Đây là acc của bạn`; no saved settings → `Chưa lưu settings của bạn`; restore with no pending backup for the logged-in account → `Acc này không có settings nào cần trả`.

- [ ] **Step 1: Failing tests (carrier.rs):** `apply_backs_up_owner_and_applies_mine` (backup Pending with owner server+ini; PUT mine; INI mine); `apply_twice_keeps_original_backup`; `apply_refused_on_own_account`; `apply_refused_without_saved_settings`; `status_when_api_down_is_unavailable` (session Err → `api_available=false`, all `can_*` false, no files written); `restore_puts_owner_back_and_marks_restored`; `failed_restore_stays_pending` (PUT fails once → Err, still Pending; second call Ok → Restored); `restore_refused_for_other_account` (pending for "fr", logged in "x" → Err, no PUT); `restore_without_ini_backup_skips_ini`; `save_mine_captures_server_and_ini`; `status_flags` (foreign+saved → can_apply; with pending → can_restore + pending list has name).
- [ ] **Step 2: Failing tests (notify.rs):** `reminds_when_game_exits_with_pending_and_hidden` → `Some("Acc \"fr#VN2\" chưa được trả settings. Mở app để trả.")`; `no_reminder_when_window_visible`; `no_reminder_without_exit_transition`; `no_reminder_when_current_account_not_pending`.
- [ ] **Step 3:** `cargo test --manifest-path core/Cargo.toml --lib` → FAIL (types missing).
- [ ] **Step 4:** Implement; delete `decide.rs`/`engine.rs` and their `mod` lines.
- [ ] **Step 5:** `cargo test --manifest-path core/Cargo.toml --lib` → PASS; `cd src-tauri && cargo check` → Finished.
- [ ] **Step 6:** Commit `feat: manual carrier actions and exit reminder`.

### Task 6: Tauri wiring — commands, polling, notification, safe quit

**Files:**
- Create: `src-tauri/src/commands.rs`, `src-tauri/src/app_state.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml`, `src-tauri/capabilities/default.json`

**Interfaces:**
- Consumes: `Carrier`, `Status`, `exit_reminder` (Task 5); `HttpRiotApi`, `FsIniStore`, `SysProbe`, `Store`, `AppPaths`
- Produces: commands `get_status() -> Status`, `save_mine() -> Result<String, String>`, `apply() -> Result<String, String>`, `restore() -> Result<String, String>`; event `"status"` (payload `Status`) emitted every 2 s from a background thread.
- Paths: data root `%AppData%\valorant-settings-carrier` (`app.path().app_data_dir()` is not used — spec fixes the folder name; use `dirs`-free `std::env::var("APPDATA")`), lockfile `%LOCALAPPDATA%\Riot Games\Riot Client\Config\lockfile`, INI root `%LOCALAPPDATA%\VALORANT\Saved\Config`.

- [ ] **Step 1:** Add `tauri-plugin-notification`, `tauri-plugin-dialog`; capabilities `notification:default`, `dialog:default`.
- [ ] **Step 2:** `Carrier` inside `Mutex` in managed state; commands map `anyhow::Error` → `String` (`format!("{e:#}")`).
- [ ] **Step 3:** Poll thread: every 2 s `status()`, emit `"status"`, call `exit_reminder(prev_game, &status, window.is_visible())` → send notification when `Some`.
- [ ] **Step 4:** Tray `Thoát`: if `status().pending` non-empty → blocking dialog with the spec's buttons; `Trả ngay rồi thoát` calls `restore()` then exits, on error shows the error and stays open.
- [ ] **Step 5:** `cd src-tauri && cargo check` → Finished, no warnings; `cargo test --manifest-path core/Cargo.toml --lib` → PASS.
- [ ] **Step 6:** Commit `feat: tauri commands, polling and safe quit`.

### Task 7: React window (taste-skill)

**Files:**
- Replace: `src/App.tsx`, `src/App.css`; Create: `src/api.ts`, `src/App.test.tsx`; Modify: `package.json` (vitest, @testing-library/react, jsdom), `vite.config.ts` (test env jsdom)

**Interfaces:**
- Consumes: commands + `"status"` event (Task 6)
- Produces: `src/api.ts` — `getStatus()`, `saveMine()`, `applySettings()`, `restoreSettings()`, `onStatus(cb)`; TS type `Status` mirroring Task 5 (camelCase).

- [ ] **Step 1:** Load the `design-taste-frontend` skill (`.agents/skills/design-taste-frontend`); apply only what fits one small window (one system, plain copy, quiet micro-interactions, equal edges); skip website-only parts.
- [ ] **Step 2: Failing tests** (api mocked): `shows_saved_time` (`mySavedAt` "2026-11-25T21:40:00+07:00" → `đã lưu 25/11 21:40`); `buttons_disabled_when_api_unavailable` (text `Mở Valorant để dùng`, 3 buttons disabled); `apply_click_shows_hint` (after `applySettings` resolves "fr#VN2" → `Đã áp settings của bạn cho fr#VN2. Nếu chưa thấy đổi, đóng rồi mở lại menu Settings trong game.`); `pending_banner` (`⚠ Acc "fr#VN2" chưa được trả settings`); `error_message_shown` (rejected promise text appears).
- [ ] **Step 3:** `npx vitest run` → FAIL.
- [ ] **Step 4:** Implement the layout from spec §5.5.
- [ ] **Step 5:** `npx vitest run` → PASS; `npx tsc --noEmit` → no errors.
- [ ] **Step 6:** Commit `feat: main window`.

### Task 8: End-to-end manual verification on Windows + release build

**Files:**
- Create: `docs/TESTING.md` (checklist and results)

- [ ] **Step 1:** Full flow with your account + one borrowed account: save mine → borrowed account in game → `Áp` → sens changes in game → `Trả lại` → owner settings intact (compare with a spike dump taken before).
- [ ] **Step 2:** Crash case: `Áp`, kill the app in Task Manager, reopen → pending banner → `Trả lại` → owner settings intact.
- [ ] **Step 3:** Hide window to tray, quit the game with a pending backup → Windows notification appears. Run Review Focus 1–5 manually; record results.
- [ ] **Step 4:** `npm run tauri build`; installer < 15MB; idle RAM < 60MB while the game runs.
- [ ] **Step 5:** Commit `docs: e2e verification results`.
