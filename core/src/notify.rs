//! "You forgot to give the settings back" reminder (spec §5.4).
use crate::carrier::Status;

/// Returns the notification text when the game just exited (`prev_game` →
/// not running), the window is hidden, and the logged-in account still has
/// a pending backup.
pub fn exit_reminder(prev_game: bool, now: &Status, window_visible: bool, en: bool) -> Option<String> {
    if !prev_game || now.game_running || window_visible {
        return None;
    }
    let puuid = now.account_puuid.as_ref()?;
    let item = now.pending.iter().find(|p| &p.puuid == puuid)?;
    Some(crate::i18n::pending_reminder(en, &item.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::carrier::{PendingItem, Status};

    fn status(game_running: bool, pending_current: bool) -> Status {
        Status {
            api_available: true,
            account: Some("fr#VN2".into()),
            account_puuid: Some("fr".into()),
            is_my_account: false,
            game_running,
            my_saved_at: None,
            pending: if pending_current {
                vec![PendingItem { puuid: "fr".into(), name: "fr#VN2".into() }]
            } else {
                vec![PendingItem { puuid: "other".into(), name: "other#VN2".into() }]
            },
            can_save: true,
            can_apply: true,
            can_restore: pending_current,
            can_reload: false,
        }
    }

    #[test]
    fn reminds_when_game_exits_with_pending_and_hidden() {
        assert_eq!(
            exit_reminder(true, &status(false, true), false, false).as_deref(),
            Some("Acc \"fr#VN2\" chưa được trả settings. Mở app để trả.")
        );
    }

    #[test]
    fn no_reminder_when_window_visible() {
        assert_eq!(exit_reminder(true, &status(false, true), true, false), None);
    }

    #[test]
    fn no_reminder_without_exit_transition() {
        assert_eq!(exit_reminder(false, &status(false, true), false, false), None);
        assert_eq!(exit_reminder(true, &status(true, true), false, false), None);
    }

    #[test]
    fn no_reminder_when_current_account_not_pending() {
        assert_eq!(exit_reminder(true, &status(false, false), false, false), None);
    }
}
