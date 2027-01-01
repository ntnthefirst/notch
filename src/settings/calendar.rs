//! What the calendar does by itself.

section! {
    /// The calendar.
    Calendar, "calendar";
    /// A reminder shows on the small notch before an event.
    Reminders => reminders: bool = true;
}

#[cfg(test)]
mod tests {
    use crate::settings::Document;

    #[test]
    fn reminders_are_on_for_an_old_file_and_stay_off_once_switched_off() {
        let old = Document::parse(b"{}").unwrap();
        assert!(old.settings().calendar.reminders);
        let read = Document::parse(br#"{"calendar": {"reminders": false}}"#).unwrap();
        assert!(!read.settings().calendar.reminders);
        let again = Document::parse(read.to_text().as_bytes()).unwrap();
        assert!(!again.settings().calendar.reminders);
    }
}
