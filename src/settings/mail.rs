//! Mail. The accounts are not settings: they have a file of their own,
//! with their passwords sealed.

section! {
    /// Reading mail.
    Mail, "mail";
    /// Whether the accounts stay connected while nobody looks.
    Background => background: bool = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn nothing_connects_in_the_background_until_the_user_says_so() {
        assert!(!Mail::default().background);
        assert!(!Settings::default().mail.background);
    }
}
