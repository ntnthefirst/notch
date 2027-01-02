//! Whether what is copied is kept. Never anything that was copied.

section! {
    /// The clipboard history.
    Clipboard, "clipboard";
    /// What is copied is remembered. Off is the same as the pause button of
    /// the page, which turns this switch.
    Keep => keep: bool = true;
}

#[cfg(test)]
mod tests {
    use crate::settings::Document;

    #[test]
    fn an_old_file_keeps_what_is_copied_and_a_pause_is_remembered() {
        let old = Document::parse(b"{}").unwrap();
        assert!(old.settings().clipboard.keep);
        let read = Document::parse(br#"{"clipboard": {"keep": false}}"#).unwrap();
        assert!(!read.settings().clipboard.keep);
        let again = Document::parse(read.to_text().as_bytes()).unwrap();
        assert!(!again.settings().clipboard.keep);
    }
}
