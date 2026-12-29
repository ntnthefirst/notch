use super::*;

fn parsed(text: &str) -> Shortcut {
    match Shortcut::parse(text) {
        Ok(shortcut) => shortcut,
        Err(error) => panic!("{text:?} should be a shortcut, but: {error:?}"),
    }
}

/// Reads `text` and writes it back.
fn rewritten(text: &str) -> String {
    parsed(text).to_string()
}

#[test]
fn the_default_shortcuts_read_and_write_unchanged() {
    assert_eq!(rewritten("Ctrl+Alt+N"), "Ctrl+Alt+N");
    assert_eq!(rewritten("Ctrl+Alt+V"), "Ctrl+Alt+V");
    let toggle = parsed("Ctrl+Alt+N");
    let held = Modifiers {
        ctrl: true,
        alt: true,
        ..Modifiers::default()
    };
    assert_eq!(toggle.modifiers(), held);
    assert_eq!(toggle.key(), Key::from_name("N").unwrap());
}

#[test]
fn case_spaces_and_order_do_not_matter() {
    assert_eq!(rewritten("ctrl+alt+n"), "Ctrl+Alt+N");
    assert_eq!(rewritten("  CTRL +  ALT + n "), "Ctrl+Alt+N");
    assert_eq!(rewritten("N+Alt+Ctrl"), "Ctrl+Alt+N");
    assert_eq!(rewritten("win+shift+alt+ctrl+f5"), "Ctrl+Alt+Shift+Win+F5");
    assert_eq!(rewritten("Control+Windows+pageup"), "Ctrl+Win+PageUp");
    // Holding a modifier is holding it, however often it is named.
    assert_eq!(rewritten("Ctrl+Ctrl+Alt+N"), "Ctrl+Alt+N");
}

#[test]
fn every_kind_of_key_reads_and_writes() {
    for key in [
        "A", "Z", "0", "9", "F1", "F12", "F24", "Space", "Tab", "Enter", "Esc",
    ] {
        assert_eq!(rewritten(&format!("Ctrl+{key}")), format!("Ctrl+{key}"));
    }
    for key in [
        "Backspace",
        "Delete",
        "Insert",
        "Home",
        "End",
        "PageUp",
        "PageDown",
    ] {
        assert_eq!(rewritten(&format!("Alt+{key}")), format!("Alt+{key}"));
    }
    for key in ["Left", "Up", "Right", "Down"] {
        assert_eq!(rewritten(&format!("Win+{key}")), format!("Win+{key}"));
    }
}

#[test]
fn other_names_of_a_key_are_understood_and_written_one_way() {
    assert_eq!(rewritten("Ctrl+Escape"), "Ctrl+Esc");
    assert_eq!(rewritten("Ctrl+Return"), "Ctrl+Enter");
    assert_eq!(rewritten("Ctrl+Del"), "Ctrl+Delete");
}

#[test]
fn a_shortcut_without_ctrl_alt_or_win_is_refused() {
    for text in ["N", "F5", "Shift+N", "Shift+F5", "Space"] {
        assert_eq!(
            Shortcut::parse(text),
            Err(ShortcutError::NoModifier),
            "{text}"
        );
    }
    let shift_only = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let key = Key::from_name("N").unwrap();
    assert_eq!(
        Shortcut::new(shift_only, key),
        Err(ShortcutError::NoModifier)
    );
    assert_eq!(
        Shortcut::new(Modifiers::default(), key),
        Err(ShortcutError::NoModifier)
    );
}

#[test]
fn a_shortcut_without_a_key_is_refused() {
    for text in [
        "",
        "   ",
        "Ctrl",
        "Ctrl+Alt",
        "Ctrl+Alt+",
        "+",
        "Ctrl++N",
        "+N",
    ] {
        assert_eq!(Shortcut::parse(text), Err(ShortcutError::NoKey), "{text:?}");
    }
}

#[test]
fn a_shortcut_with_two_keys_is_refused() {
    for text in ["Ctrl+A+B", "Ctrl+Alt+N+V", "Ctrl+F1+F2", "Ctrl+N+N"] {
        assert_eq!(
            Shortcut::parse(text),
            Err(ShortcutError::TooManyKeys),
            "{text}"
        );
    }
}

#[test]
fn unknown_keys_are_refused_by_name() {
    for key in [
        "F0",
        "F25",
        "F01",
        "F1.5",
        "Fn",
        "AltGr",
        "Plus",
        "Num1",
        ",",
        ";",
        "-",
        "\u{e9}",
        "Ctrl Alt",
        "NN",
        "10",
        "CapsLock",
        "PrintScreen",
    ] {
        let text = format!("Ctrl+Alt+{key}");
        let refused = ShortcutError::UnknownKey(key.to_owned());
        assert_eq!(Shortcut::parse(&text), Err(refused), "{text}");
    }
}

#[test]
fn a_function_key_is_written_the_plain_way_only() {
    for name in ["F+1", "F 1", "F-1", "F001", "F", "FF1"] {
        let key = Key::from_name(name);
        // A lone F is the letter.
        assert_eq!(key.and_then(Key::function_number), None, "{name}");
    }
}

#[test]
fn keys_know_their_windows_virtual_key_code() {
    let code = |name: &str| Key::from_name(name).map(Key::virtual_key);
    assert_eq!(code("A"), Some(0x41));
    assert_eq!(code("n"), Some(0x4E));
    assert_eq!(code("Z"), Some(0x5A));
    assert_eq!(code("0"), Some(0x30));
    assert_eq!(code("9"), Some(0x39));
    assert_eq!(code("F1"), Some(0x70));
    assert_eq!(code("F12"), Some(0x7B));
    assert_eq!(code("F24"), Some(0x87));
    assert_eq!(code("Space"), Some(0x20));
    assert_eq!(code("Enter"), Some(0x0D));
    assert_eq!(code("Esc"), Some(0x1B));
    assert_eq!(code("Left"), Some(0x25));
    assert_eq!(code("Down"), Some(0x28));
    assert_eq!(code("Delete"), Some(0x2E));
}

#[test]
fn a_virtual_key_code_gives_its_key_back() {
    for name in ["A", "Q", "7", "F1", "F24", "Space", "PageDown", "Insert"] {
        let key = Key::from_name(name).unwrap();
        assert_eq!(
            Key::from_virtual_key(key.virtual_key()),
            Some(key),
            "{name}"
        );
        assert_eq!(key.to_string(), name);
    }
}

#[test]
fn virtual_key_codes_a_shortcut_cannot_use_give_nothing() {
    // Shift, Ctrl, Alt, the Windows key, a numpad digit, a punctuation key,
    // the code after F24, and one that does not fit in a byte.
    for code in [0x10, 0x11, 0x12, 0x5B, 0x60, 0xBA, 0x88, 0x00, 0x141] {
        assert_eq!(Key::from_virtual_key(code), None, "{code:#x}");
    }
}

#[test]
fn only_letters_and_digits_have_a_character() {
    assert_eq!(Key::from_name("e").and_then(Key::character), Some('E'));
    assert_eq!(Key::from_name("4").and_then(Key::character), Some('4'));
    assert_eq!(Key::from_name("F4").and_then(Key::character), None);
    assert_eq!(Key::from_name("Space").and_then(Key::character), None);
}

#[test]
fn refusals_read_as_sentences_in_both_languages() {
    assert_eq!(
        ShortcutError::NoModifier.sentence(Lang::Nl),
        "Een sneltoets heeft Ctrl, Alt of de Windows-toets nodig."
    );
    assert_eq!(
        ShortcutError::NoKey.sentence(Lang::En),
        "A shortcut needs a regular key, like the N in Ctrl+Alt+N."
    );
    assert_eq!(
        ShortcutError::TooManyKeys.sentence(Lang::En),
        "A shortcut can have only one regular key."
    );
    assert_eq!(
        ShortcutError::UnknownKey("Plus".to_owned()).sentence(Lang::Nl),
        "Deze toets kan niet in een sneltoets: Plus"
    );
}
