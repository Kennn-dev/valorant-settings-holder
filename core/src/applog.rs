//! Small rotating log (`logs/app.log`, 1 MiB × 3) and the "Sao chép chi tiết
//! lỗi" text. Callers must pass secrets through [`redact`] before logging.
use serde::Serialize;
use std::io::Write;
use std::path::PathBuf;

pub struct RotatingLog {
    pub dir: PathBuf,
    pub max_bytes: u64,
    pub keep: usize,
}

impl RotatingLog {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, max_bytes: 1_048_576, keep: 3 }
    }

    fn path(&self, n: usize) -> PathBuf {
        if n == 0 { self.dir.join("app.log") } else { self.dir.join(format!("app.log.{n}")) }
    }

    fn rotate(&self) {
        let _ = std::fs::remove_file(self.path(self.keep - 1));
        for n in (0..self.keep - 1).rev() {
            let _ = std::fs::rename(self.path(n), self.path(n + 1));
        }
    }

    /// Best effort: logging never fails the caller.
    pub fn line(&self, level: &str, step: &str, msg: &str) {
        let _ = std::fs::create_dir_all(&self.dir);
        let entry = format!("{} {level} [{step}] {msg}\n", chrono::Local::now().to_rfc3339());
        let size = std::fs::metadata(self.path(0)).map(|m| m.len()).unwrap_or(0);
        if size > 0 && size + entry.len() as u64 > self.max_bytes {
            self.rotate();
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.path(0)) {
            let _ = f.write_all(entry.as_bytes());
        }
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ErrorDetails {
    pub app_version: String,
    pub windows: String,
    pub step: String,
    pub message: String,
    pub time: String,
}

impl ErrorDetails {
    pub fn to_text(&self) -> String {
        format!(
            "Bình Dân Manager {}\nWindows: {}\nBước: {}\nLỗi: {}\nThời gian: {}",
            self.app_version, self.windows, self.step, self.message, self.time
        )
    }
}

/// Replaces every non-empty secret with `***`.
pub fn redact(msg: &str, secrets: &[&str]) -> String {
    secrets
        .iter()
        .filter(|s| !s.is_empty())
        .fold(msg.to_string(), |acc, s| acc.replace(s, "***"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_at_limit_and_keeps_three() {
        let dir = tempfile::tempdir().unwrap();
        let log = RotatingLog { dir: dir.path().to_path_buf(), max_bytes: 100, keep: 3 };
        for i in 0..40 {
            log.line("INFO", "test", &format!("message number {i:03}"));
        }
        let mut names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, vec!["app.log", "app.log.1", "app.log.2"]);
        for n in &names {
            assert!(std::fs::metadata(dir.path().join(n)).unwrap().len() <= 200, "{n}");
        }
        assert!(std::fs::read_to_string(dir.path().join("app.log")).unwrap().contains("message number 039"));
    }

    #[test]
    fn error_details_text_has_all_fields() {
        let d = ErrorDetails {
            app_version: "0.2.0".into(),
            windows: "Windows 11".into(),
            step: "switch_account".into(),
            message: "Không tắt được Riot Client".into(),
            time: "2026-12-08T21:00:00+07:00".into(),
        };
        let t = d.to_text();
        for part in ["0.2.0", "Windows 11", "switch_account", "Không tắt được Riot Client", "2026-12-08T21:00:00+07:00"] {
            assert!(t.contains(part), "{t}");
        }
    }

    #[test]
    fn error_details_never_contain_secrets() {
        let raw = "write failed for pass=hunter2-xyz session=COOKIE-ABC-123";
        let d = ErrorDetails {
            app_version: "0.2.0".into(),
            windows: "Windows 11".into(),
            step: "x".into(),
            message: redact(raw, &["hunter2-xyz", "COOKIE-ABC-123", ""]),
            time: "t".into(),
        };
        let t = d.to_text();
        assert!(!t.contains("hunter2-xyz") && !t.contains("COOKIE-ABC-123"), "{t}");
        assert!(t.contains("***"));
    }
}
