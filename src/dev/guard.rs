//! Keeps a test profile away from the desktop the user is looking at.
//!
//! A test profile is for the harness, which runs it on a hidden desktop.
//! Started anywhere else, by a slip in a script or a test, the panel would
//! appear in front of the user. So it refuses, unless told that showing
//! itself is the point.

use super::desktop;

/// Exit code of a test profile that refused to run where it could be seen.
pub const EXIT_REFUSED: u8 = 3;

/// What a refused test profile says before it exits.
pub const REFUSAL: &str = "A test profile only runs on a hidden test desktop. \
     Start it through the test harness, or add --allow-visible to show it on purpose.";

/// A test profile was started where the user could see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused;

/// Whether a test profile may run on the desktop with this name. `None`
/// means the name could not be found out, which is no reason to trust it.
pub fn permits(desktop_name: Option<&str>, allow_visible: bool) -> bool {
    allow_visible || desktop_name.is_some_and(desktop::is_harness_name)
}

/// Checks the desktop of the calling thread.
pub fn check(allow_visible: bool) -> Result<(), Refused> {
    let name = desktop::current_thread_desktop_name().ok();
    if permits(name.as_deref(), allow_visible) {
        Ok(())
    } else {
        Err(Refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_harness_desktop_is_accepted() {
        assert!(permits(Some("NotchTest-41-0-1f"), false));
    }

    #[test]
    fn the_desktop_of_the_user_is_refused() {
        assert!(!permits(Some("Default"), false));
    }

    #[test]
    fn other_hidden_desktops_are_refused_too() {
        assert!(!permits(Some("NotchPlain-41-0-1f"), false));
        assert!(!permits(Some("Winlogon"), false));
    }

    #[test]
    fn an_unknown_desktop_is_refused() {
        assert!(!permits(None, false));
    }

    #[test]
    fn allowing_it_explicitly_always_works() {
        assert!(permits(Some("Default"), true));
        assert!(permits(None, true));
    }

    #[test]
    fn tests_themselves_do_not_run_on_a_harness_desktop() {
        assert_eq!(check(false), Err(Refused));
        assert_eq!(check(true), Ok(()));
    }

    #[test]
    fn the_refusal_is_one_plain_line() {
        assert!(!REFUSAL.contains('\n'));
        assert!(!REFUSAL.contains("  "));
        assert!(REFUSAL.contains("--allow-visible"));
    }
}
