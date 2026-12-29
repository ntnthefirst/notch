//! Shortcuts that take a character away from the keyboard.
//!
//! Windows cannot tell AltGr from Ctrl+Alt: pressing AltGr sends both. A
//! shortcut on Ctrl+Alt+E therefore fires when someone on a Belgian
//! keyboard presses AltGr+E to type a euro sign, and the sign never
//! arrives. The tables below list what AltGr types on the two layouts the
//! app is built for, so the settings can warn before that happens.
//!
//! The tables hold letters and top-row digits only, the keys a shortcut can
//! use. They follow the layouts that ship with Windows: `KBDBE.DLL`,
//! Belgian (Period), and `KBDUSX.DLL`, United States-International.

use super::Shortcut;
use crate::strings::{Lang, Text};

/// Belgian (Period), AltGr held.
const BELGIAN: &[(char, char)] = &[
    ('1', '|'),
    ('2', '@'),
    ('3', '#'),
    ('4', '{'),
    ('5', '['),
    ('6', '^'),
    ('9', '{'),
    ('0', '}'),
    ('E', '€'),
];

/// Belgian (Period) types nothing on these keys with Shift and AltGr held.
const BELGIAN_SHIFT: &[(char, char)] = &[];

/// United States-International, AltGr held.
const US_INTERNATIONAL: &[(char, char)] = &[
    ('1', '¡'),
    ('2', '²'),
    ('3', '³'),
    ('4', '¤'),
    ('5', '€'),
    ('6', '¼'),
    ('7', '½'),
    ('8', '¾'),
    // The curved single quotes, opening and closing.
    ('9', '\u{2018}'),
    ('0', '\u{2019}'),
    ('A', 'á'),
    ('C', '©'),
    ('D', 'ð'),
    ('E', 'é'),
    ('I', 'í'),
    ('L', 'ø'),
    ('M', 'µ'),
    ('N', 'ñ'),
    ('O', 'ó'),
    ('P', 'ö'),
    ('Q', 'ä'),
    ('R', '®'),
    ('S', 'ß'),
    ('T', 'þ'),
    ('U', 'ú'),
    ('W', 'å'),
    ('Y', 'ü'),
    ('Z', 'æ'),
];

/// United States-International, Shift and AltGr held.
const US_INTERNATIONAL_SHIFT: &[(char, char)] = &[
    ('1', '¹'),
    ('4', '£'),
    ('A', 'Á'),
    ('C', '¢'),
    ('D', 'Ð'),
    ('E', 'É'),
    ('I', 'Í'),
    ('L', 'Ø'),
    ('N', 'Ñ'),
    ('O', 'Ó'),
    ('P', 'Ö'),
    ('Q', 'Ä'),
    ('S', '§'),
    ('T', 'Þ'),
    ('U', 'Ú'),
    ('W', 'Å'),
    ('Y', 'Ü'),
    ('Z', 'Æ'),
];

/// A keyboard layout on which AltGr types characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Belgian,
    UsInternational,
}

impl Layout {
    pub const ALL: [Self; 2] = [Self::Belgian, Self::UsInternational];

    /// What the layout is called in the settings.
    pub const fn name(self, lang: Lang) -> &'static str {
        match self {
            Self::Belgian => Text::LayoutBelgian.get(lang),
            Self::UsInternational => Text::LayoutUsInternational.get(lang),
        }
    }

    /// What AltGr types on each key, without or with Shift.
    const fn table(self, shift: bool) -> &'static [(char, char)] {
        match (self, shift) {
            (Self::Belgian, false) => BELGIAN,
            (Self::Belgian, true) => BELGIAN_SHIFT,
            (Self::UsInternational, false) => US_INTERNATIONAL,
            (Self::UsInternational, true) => US_INTERNATIONAL_SHIFT,
        }
    }
}

/// A character that can no longer be typed on a layout while a shortcut is
/// in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AltGrClash {
    pub layout: Layout,
    pub character: char,
}

/// The characters `shortcut` would take away, one per layout at most.
/// Nothing for shortcuts that are not Ctrl+Alt, alone or with Shift.
pub fn altgr_clashes(shortcut: &Shortcut) -> Vec<AltGrClash> {
    let held = shortcut.modifiers();
    let Some(key) = shortcut.key().character() else {
        return Vec::new();
    };
    // With the Windows key held as well it is no longer what AltGr sends.
    if !(held.ctrl && held.alt) || held.win {
        return Vec::new();
    }
    Layout::ALL
        .into_iter()
        .filter_map(|layout| {
            let typed = layout.table(held.shift).iter().find(|(on, _)| *on == key)?;
            Some(AltGrClash {
                layout,
                character: typed.1,
            })
        })
        .collect()
}

/// The warning to show for these clashes, or nothing when there are none.
pub fn clash_sentence(clashes: &[AltGrClash], lang: Lang) -> Option<String> {
    if clashes.is_empty() {
        return None;
    }
    let lost = clashes
        .iter()
        .map(|clash| format!("{} ({})", clash.character, clash.layout.name(lang)))
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!("{}: {lost}", Text::ShortcutSwallows.get(lang)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lost(shortcut: &str) -> Vec<(Layout, char)> {
        altgr_clashes(&Shortcut::parse(shortcut).unwrap())
            .into_iter()
            .map(|clash| (clash.layout, clash.character))
            .collect()
    }

    #[test]
    fn belgian_altgr_characters_are_found() {
        assert_eq!(
            lost("Ctrl+Alt+2"),
            [(Layout::Belgian, '@'), (Layout::UsInternational, '²')]
        );
        assert_eq!(
            lost("Ctrl+Alt+E"),
            [(Layout::Belgian, '€'), (Layout::UsInternational, 'é')]
        );
        assert_eq!(lost("Ctrl+Alt+3")[0], (Layout::Belgian, '#'));
        assert_eq!(lost("Ctrl+Alt+9")[0], (Layout::Belgian, '{'));
        assert_eq!(lost("Ctrl+Alt+0")[0], (Layout::Belgian, '}'));
        assert_eq!(lost("Ctrl+Alt+1")[0], (Layout::Belgian, '|'));
    }

    #[test]
    fn us_international_altgr_characters_are_found() {
        assert_eq!(lost("Ctrl+Alt+N"), [(Layout::UsInternational, 'ñ')]);
        assert_eq!(
            lost("Ctrl+Alt+5"),
            [(Layout::Belgian, '['), (Layout::UsInternational, '€')]
        );
        assert_eq!(lost("Ctrl+Alt+S"), [(Layout::UsInternational, 'ß')]);
        assert_eq!(lost("Ctrl+Alt+7"), [(Layout::UsInternational, '½')]);
    }

    #[test]
    fn shift_looks_at_the_shifted_characters() {
        assert_eq!(lost("Ctrl+Alt+Shift+N"), [(Layout::UsInternational, 'Ñ')]);
        assert_eq!(lost("Ctrl+Alt+Shift+S"), [(Layout::UsInternational, '§')]);
        assert_eq!(lost("Ctrl+Alt+Shift+4"), [(Layout::UsInternational, '£')]);
        // Belgian has no shifted AltGr characters, so the euro sign is safe.
        assert_eq!(lost("Ctrl+Alt+Shift+E"), [(Layout::UsInternational, 'É')]);
        assert!(lost("Ctrl+Alt+Shift+2").is_empty());
        assert!(lost("Ctrl+Alt+Shift+M").is_empty());
    }

    #[test]
    fn keys_without_an_altgr_character_are_free() {
        for key in ["V", "B", "F", "G", "H", "J", "K", "X"] {
            assert!(lost(&format!("Ctrl+Alt+{key}")).is_empty(), "{key}");
        }
        for key in ["F5", "Space", "Home", "Left", "Delete"] {
            assert!(lost(&format!("Ctrl+Alt+{key}")).is_empty(), "{key}");
        }
    }

    #[test]
    fn only_ctrl_and_alt_together_are_altgr() {
        for shortcut in [
            "Ctrl+E",
            "Alt+E",
            "Ctrl+Shift+E",
            "Alt+Shift+E",
            "Win+E",
            "Ctrl+Win+E",
            "Ctrl+Alt+Win+E",
        ] {
            assert!(lost(shortcut).is_empty(), "{shortcut}");
        }
    }

    #[test]
    fn every_table_lists_each_key_once_and_only_keys_a_shortcut_can_use() {
        for layout in Layout::ALL {
            for shift in [false, true] {
                let table = layout.table(shift);
                for (index, (key, typed)) in table.iter().enumerate() {
                    assert!(key.is_ascii_uppercase() || key.is_ascii_digit(), "{key}");
                    assert!(!typed.is_ascii_alphanumeric(), "{key} types {typed}");
                    let repeated = table[..index].iter().any(|(earlier, _)| earlier == key);
                    assert!(!repeated, "{layout:?} lists {key} twice");
                }
            }
        }
    }

    #[test]
    fn a_shifted_character_belongs_to_a_key_that_has_a_plain_one() {
        for layout in Layout::ALL {
            for (key, _) in layout.table(true) {
                let plain = layout.table(false).iter().any(|(on, _)| on == key);
                assert!(plain, "{layout:?} {key}");
            }
        }
    }

    #[test]
    fn the_tables_have_the_size_of_the_windows_layouts() {
        assert_eq!(Layout::Belgian.table(false).len(), 9);
        assert_eq!(Layout::Belgian.table(true).len(), 0);
        assert_eq!(Layout::UsInternational.table(false).len(), 28);
        assert_eq!(Layout::UsInternational.table(true).len(), 18);
    }

    #[test]
    fn the_warning_names_each_character_and_its_layout() {
        let clashes = altgr_clashes(&Shortcut::parse("Ctrl+Alt+E").unwrap());
        assert_eq!(
            clash_sentence(&clashes, Lang::Nl).as_deref(),
            Some(
                "Ctrl+Alt is hetzelfde als AltGr. Met deze sneltoets kun je dit niet meer \
                 typen: € (Belgisch AZERTY), é (VS internationaal)"
            )
        );
        let clashes = altgr_clashes(&Shortcut::parse("Ctrl+Alt+N").unwrap());
        assert_eq!(
            clash_sentence(&clashes, Lang::En).as_deref(),
            Some(
                "Ctrl+Alt is the same as AltGr. With this shortcut you can no longer type: \
                 ñ (US International)"
            )
        );
    }

    #[test]
    fn a_shortcut_that_costs_nothing_has_no_warning() {
        let clashes = altgr_clashes(&Shortcut::parse("Ctrl+Alt+V").unwrap());
        assert_eq!(clash_sentence(&clashes, Lang::Nl), None);
        assert_eq!(clash_sentence(&[], Lang::En), None);
    }
}
