//! Which code points never stand alone: the tables behind [`super::cluster`].
//!
//! The full Unicode tables are not in the standard library, and they are
//! large. These cover what people here type and paste: Latin with loose
//! accents, Greek, Cyrillic, Hebrew, Arabic, the Indic scripts of India,
//! Thai, Lao, Korean and every emoji sequence. A script outside the tables
//! is walked one code point at a time, which can separate a mark from its
//! letter but never cuts a code point.

/// Glues the pictographs around it into one, as in a family or a
/// profession.
pub(super) const JOINER: char = '\u{200d}';

/// Whether `c` belongs to the character before it: a combining mark, a
/// variation selector, a joiner, a skin tone, the keycap mark or a tag.
pub(super) fn extends(c: char) -> bool {
    // Everything people type most sits below the first combining mark.
    if c < '\u{300}' {
        return false;
    }
    matches!(c,
        // Loose accents for Latin, Greek and Cyrillic.
        '\u{300}'..='\u{36f}' | '\u{483}'..='\u{489}'
        | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}' | '\u{fe20}'..='\u{fe2f}'
        // Hebrew points.
        | '\u{591}'..='\u{5bd}' | '\u{5bf}' | '\u{5c1}'..='\u{5c2}'
        | '\u{5c4}'..='\u{5c5}' | '\u{5c7}'
        // Arabic vowel signs.
        | '\u{610}'..='\u{61a}' | '\u{64b}'..='\u{65f}' | '\u{670}'
        | '\u{6d6}'..='\u{6dc}' | '\u{6df}'..='\u{6e4}' | '\u{6e7}'..='\u{6e8}'
        | '\u{6ea}'..='\u{6ed}'
        // Thai and Lao vowels and tone marks that sit on a consonant.
        | '\u{e31}' | '\u{e33}'..='\u{e3a}' | '\u{e47}'..='\u{e4e}'
        | '\u{eb1}' | '\u{eb3}'..='\u{ebc}' | '\u{ec8}'..='\u{ece}'
        // The joiner and its opposite.
        | '\u{200c}' | JOINER
        // Marks on symbols, among them the keycap around a digit.
        | '\u{20d0}'..='\u{20f0}'
        // Tone marks of Chinese and the voicing marks of Japanese.
        | '\u{302a}'..='\u{302f}' | '\u{3099}'..='\u{309a}'
        // Variation selectors: text or emoji presentation.
        | '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}'
        // Skin tones.
        | '\u{1f3fb}'..='\u{1f3ff}'
        // Tags, as in the flags of England, Scotland and Wales.
        | '\u{e0020}'..='\u{e007f}'
    ) || extends_indic(c)
}

/// The nine scripts from Devanagari to Malayalam share one layout: each
/// has a block of 128 code points with its signs at the same places.
fn extends_indic(c: char) -> bool {
    if !('\u{900}'..='\u{d7f}').contains(&c) {
        return false;
    }
    match c {
        // Letters that sit where the other scripts have a sign.
        '\u{b83}' | '\u{d54}'..='\u{d56}' => return false,
        // Signs that only Devanagari and Gurmukhi have.
        '\u{900}' | '\u{93a}'..='\u{93b}' | '\u{94e}'..='\u{94f}' => return true,
        '\u{a70}'..='\u{a71}' | '\u{a75}' => return true,
        _ => {}
    }
    matches!(
        c as u32 & 0x7f,
        // Nasal signs, the dot below, vowel signs with the vowel killer,
        // length marks, and the vowel signs for vocalic l.
        0x01..=0x03 | 0x3c | 0x3e..=0x4d | 0x51..=0x57 | 0x62..=0x63
    )
}

/// Whether `c` is a pictograph that a joiner can glue to another one.
///
/// The ranges are wider than Unicode's own list. That is harmless: this
/// only decides whether a joiner between two symbols holds them together,
/// and nobody puts a joiner there for another reason.
pub(super) fn is_pictograph(c: char) -> bool {
    matches!(c,
        '\u{a9}' | '\u{ae}' | '\u{203c}' | '\u{2049}' | '\u{2122}' | '\u{2139}'
        | '\u{2194}'..='\u{21aa}' | '\u{231a}'..='\u{23ff}' | '\u{24c2}'
        | '\u{25a0}'..='\u{27bf}' | '\u{2934}'..='\u{2935}' | '\u{2b00}'..='\u{2bff}'
        | '\u{3030}' | '\u{303d}' | '\u{3297}' | '\u{3299}'
        // Everything in the emoji planes except the regional indicators
        // and the skin tones, which have rules of their own.
        | '\u{1f000}'..='\u{1f1e5}' | '\u{1f200}'..='\u{1f3fa}'
        | '\u{1f400}'..='\u{1faff}' | '\u{1fc00}'..='\u{1fffd}'
    )
}

/// One half of a flag: two of these make a country.
pub(super) fn is_regional(c: char) -> bool {
    matches!(c, '\u{1f1e6}'..='\u{1f1ff}')
}

/// Characters that are never part of a larger one: line breaks, tabs and
/// the invisible formatting characters.
pub(super) fn is_control(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}' | '\u{feff}'
        )
}

/// The part a Korean letter plays in a syllable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Jamo {
    Lead,
    Vowel,
    Tail,
    /// A syllable written as one code point, without a tail.
    Open,
    /// The same, with a tail.
    Closed,
}

pub(super) fn jamo(c: char) -> Option<Jamo> {
    Some(match c {
        '\u{1100}'..='\u{115f}' | '\u{a960}'..='\u{a97c}' => Jamo::Lead,
        '\u{1160}'..='\u{11a7}' | '\u{d7b0}'..='\u{d7c6}' => Jamo::Vowel,
        '\u{11a8}'..='\u{11ff}' | '\u{d7cb}'..='\u{d7fb}' => Jamo::Tail,
        // Syllables are laid out as 28 per lead and vowel: the first has
        // no tail, the other 27 have one.
        '\u{ac00}'..='\u{d7a3}' if (c as u32 - 0xac00) % 28 == 0 => Jamo::Open,
        '\u{ac00}'..='\u{d7a3}' => Jamo::Closed,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_letters_and_digits_stand_alone() {
        for c in "aZ09 .,-_\u{e9}\u{eb}\u{133}\u{df}\u{20ac}".chars() {
            assert!(!extends(c), "{c:?}");
            assert!(!is_pictograph(c), "{c:?}");
        }
    }

    #[test]
    fn marks_of_the_covered_scripts_extend() {
        let marks = [
            '\u{301}',   // acute accent
            '\u{308}',   // diaeresis, as on a loose e
            '\u{483}',   // Cyrillic titlo
            '\u{5b4}',   // Hebrew hiriq
            '\u{64e}',   // Arabic fatha
            '\u{93e}',   // Devanagari vowel sign aa
            '\u{94d}',   // Devanagari virama
            '\u{9bc}',   // Bengali nukta
            '\u{bcd}',   // Tamil virama
            '\u{d57}',   // Malayalam au length mark
            '\u{e34}',   // Thai sara i
            '\u{eb1}',   // Lao mai kan
            '\u{20e3}',  // keycap
            '\u{fe0f}',  // emoji presentation
            '\u{1f3fd}', // medium skin tone
            '\u{e0067}', // tag g
            JOINER,
        ];
        for c in marks {
            assert!(extends(c), "{:x}", c as u32);
        }
    }

    #[test]
    fn letters_inside_the_indic_blocks_do_not_extend() {
        let letters = [
            '\u{905}', // Devanagari a
            '\u{915}', // Devanagari ka
            '\u{93d}', // Devanagari avagraha
            '\u{950}', // Devanagari om
            '\u{966}', // Devanagari digit zero
            '\u{9ce}', // Bengali khanda ta
            '\u{b83}', // Tamil aytham
            '\u{b95}', // Tamil ka
            '\u{d54}', // Malayalam chillu m
        ];
        for c in letters {
            assert!(!extends(c), "{:x}", c as u32);
        }
    }

    #[test]
    fn pictographs_exclude_flag_halves_and_skin_tones() {
        assert!(is_pictograph('\u{1f600}'));
        assert!(is_pictograph('\u{1f468}'));
        assert!(is_pictograph('\u{2764}'));
        assert!(!is_pictograph('\u{1f1e7}'));
        assert!(!is_pictograph('\u{1f3fb}'));
        assert!(is_regional('\u{1f1e7}'));
        assert!(!is_regional('\u{1f600}'));
    }

    #[test]
    fn korean_syllables_know_whether_they_have_a_tail() {
        assert_eq!(jamo('\u{1100}'), Some(Jamo::Lead));
        assert_eq!(jamo('\u{1161}'), Some(Jamo::Vowel));
        assert_eq!(jamo('\u{11a8}'), Some(Jamo::Tail));
        assert_eq!(jamo('\u{ac00}'), Some(Jamo::Open)); // ga
        assert_eq!(jamo('\u{ac01}'), Some(Jamo::Closed)); // gag
        assert_eq!(jamo('\u{d7a3}'), Some(Jamo::Closed));
        assert_eq!(jamo('a'), None);
    }

    #[test]
    fn invisible_formatting_counts_as_control() {
        for c in ['\n', '\r', '\t', '\u{200b}', '\u{2028}', '\u{feff}'] {
            assert!(is_control(c), "{:x}", c as u32);
        }
        assert!(!is_control(' '));
        assert!(!is_control(JOINER));
    }
}
