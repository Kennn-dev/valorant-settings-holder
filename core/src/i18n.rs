//! English for the fixed Vietnamese messages the backend produces (errors,
//! tray, dialogs, notifications). The UI's own strings live in src/i18n.

use crate::accounts::MSG_LABEL_REQUIRED;
use crate::carrier::{MSG_NOTHING_TO_RESTORE, MSG_NOT_SAVED, MSG_NO_API, MSG_OWN_ACCOUNT, MSG_SAVE_ON_BORROWED};

/// Vietnamese phrase → English. Longer phrases first so a phrase that
/// contains another is replaced whole.
const PHRASES: &[(&str, &str)] = &[
    ("Không đọc được danh sách acc (file từ máy hoặc tài khoản Windows khác?)", "Can't read the account list (file from another PC or Windows user?)"),
    (MSG_SAVE_ON_BORROWED, "This account carries your settings — give them back first, then save on your own account"),
    ("Valorant chưa sẵn sàng sau 2 phút — bấm Áp settings bằng tay", "Valorant wasn't ready after 2 minutes — press Apply settings yourself"),
    ("Đã có acc trong danh sách — dùng + Thêm acc", "There are accounts already — use + Add account"),
    (MSG_NOTHING_TO_RESTORE, "This account has no settings to give back"),
    ("Không tìm thấy Riot Client trên máy", "Riot Client isn't installed on this PC"),
    ("không ghi được settings lên server", "couldn't write settings to the server"),
    ("Không tắt được Riot Client", "Couldn't close Riot Client"),
    ("Chưa trả được settings", "Couldn't give the settings back"),
    (MSG_NOT_SAVED, "Your settings aren't saved yet"),
    ("Chưa lưu thông tin này", "This isn't saved"),
    ("Không tìm thấy acc", "Account not found"),
    (MSG_OWN_ACCOUNT, "This is your account"),
    (MSG_NO_API, "Open Valorant to use this"),
    (MSG_LABEL_REQUIRED, "Enter a name"),
];

/// Backend message in the user's language (`en` = English).
pub fn localize(en: bool, text: &str) -> String {
    if !en {
        return text.to_string();
    }
    PHRASES.iter().fold(text.to_string(), |s, (vi, e)| s.replace(vi, e))
}

/// `vi` or `en` text.
pub fn pick(en: bool, vi: &'static str, en_text: &'static str) -> &'static str {
    if en {
        en_text
    } else {
        vi
    }
}

/// Notification after the game closed while an account still has your settings.
pub fn pending_reminder(en: bool, name: &str) -> String {
    if en {
        format!("Account \"{name}\" still has your settings. Open the app to give them back.")
    } else {
        format!("Acc \"{name}\" chưa được trả settings. Mở app để trả.")
    }
}

/// Quit dialog: these accounts still have your settings.
pub fn pending_quit(en: bool, names: &str) -> String {
    if en {
        format!("{names} still have your settings.")
    } else {
        format!("Acc {names} chưa được trả settings.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_error_in_english() {
        assert_eq!(localize(true, "Không tìm thấy Riot Client trên máy"), "Riot Client isn't installed on this PC");
    }

    #[test]
    fn phrase_inside_a_longer_message() {
        assert_eq!(
            localize(true, "apply: không ghi được settings lên server: timeout"),
            "apply: couldn't write settings to the server: timeout"
        );
    }

    #[test]
    fn vietnamese_untouched() {
        assert_eq!(localize(false, "Không tìm thấy acc"), "Không tìm thấy acc");
    }

    #[test]
    fn unknown_text_untouched() {
        assert_eq!(localize(true, "connection reset"), "connection reset");
    }

    #[test]
    fn exit_reminder_text() {
        assert_eq!(pending_reminder(true, "fr#VN2"), "Account \"fr#VN2\" still has your settings. Open the app to give them back.");
        assert_eq!(pending_reminder(false, "fr#VN2"), "Acc \"fr#VN2\" chưa được trả settings. Mở app để trả.");
    }
}
