//! What must hold for every sample: it builds in both languages, its
//! text is made up, and its pictures are small and the same on every run.

use std::collections::HashSet;

use super::*;
use crate::theme::sample::PIXEL_BUDGET_BYTES;

/// How many digits make a phone number.
const PHONE_DIGITS: usize = 9;
/// The only place an address may point to, and the only links allowed.
const MAIL_HOST: &str = "@example.com";
const LINK_START: &str = "https://example.";

fn every(lang: Lang) -> Vec<(String, Sample)> {
    Samples::all()
        .map(|entry| {
            let name = format!("{} in {}", entry.name(), lang.code());
            let sample = entry.build(lang);
            (
                name.clone(),
                sample.unwrap_or_else(|| panic!("{name} was not built")),
            )
        })
        .collect()
}

/// Whether a text holds something that could be taken for a phone number:
/// a run of digits that opens with a plus or a zero, with spaces, dots,
/// dashes or brackets in between.
fn looks_like_a_phone_number(text: &str) -> bool {
    let letters: Vec<char> = text.chars().collect();
    (0..letters.len()).any(|at| {
        let after_digit = at > 0 && letters[at - 1].is_ascii_digit();
        let opens = matches!(letters[at], '+' | '0') && !after_digit;
        let run = letters[at..]
            .iter()
            .take_while(|letter| matches!(letter, '0'..='9' | ' ' | '.' | '-' | '(' | ')' | '+'));
        opens && run.filter(|letter| letter.is_ascii_digit()).count() >= PHONE_DIGITS
    })
}

fn every_mark_is_followed_by(text: &str, mark: &str, wanted: &str) -> bool {
    text.match_indices(mark)
        .all(|(at, _)| text[at..].starts_with(wanted))
}

#[test]
fn the_catalogue_lists_every_feature_once_per_state() {
    let names: Vec<String> = Samples::all().map(Entry::name).collect();
    let unique: HashSet<&String> = names.iter().collect();
    assert_eq!(unique.len(), names.len());
    for feature in Feature::ALL {
        let states: Vec<State> = Samples::of(*feature).map(|entry| entry.state).collect();
        assert_eq!(states, feature.states());
        assert!(states.contains(&State::Full), "{}", feature.name());
        assert!(states.contains(&State::Empty), "{}", feature.name());
        let missing = State::ALL.iter().find(|state| !states.contains(state));
        if let Some(missing) = missing {
            assert!(Sample::build(*feature, *missing, Lang::Nl).is_none());
        }
    }
}

#[test]
fn every_sample_builds_in_both_languages() {
    for lang in Lang::ALL {
        let built = every(lang);
        assert_eq!(built.len(), Samples::all().count());
    }
}

#[test]
fn every_feature_speaks_both_languages_somewhere() {
    for feature in Feature::ALL {
        let texts = |entry: Entry, lang: Lang| entry.build(lang).unwrap().texts();
        let differs = |entry: Entry| texts(entry, Lang::Nl) != texts(entry, Lang::En);
        assert!(Samples::of(*feature).any(differs), "{}", feature.name());
    }
}

#[test]
fn no_text_points_at_anything_real() {
    for lang in Lang::ALL {
        for (name, sample) in every(lang) {
            for text in sample.texts() {
                assert!(
                    every_mark_is_followed_by(&text, "@", MAIL_HOST),
                    "{name}: an address outside example.com"
                );
                assert!(
                    every_mark_is_followed_by(&text, "http", LINK_START),
                    "{name}: a link that is not {LINK_START}"
                );
                assert!(
                    !looks_like_a_phone_number(&text),
                    "{name}: something that looks like a phone number"
                );
            }
        }
    }
}

#[test]
fn the_checks_on_text_catch_what_they_are_for() {
    assert!(looks_like_a_phone_number("bel 06 12 34 56 78"));
    assert!(looks_like_a_phone_number("+31 (0)20-555 01 23"));
    assert!(!looks_like_a_phone_number(
        "12 notes, 40 items, 2026-11-10 10:56"
    ));
    assert!(!looks_like_a_phone_number("#1e90ff and 1920x1080"));
    assert!(!looks_like_a_phone_number("09:00 - 10:30, 05-11-2026"));
    assert!(every_mark_is_followed_by(
        "sanne@example.com",
        "@",
        MAIL_HOST
    ));
    assert!(!every_mark_is_followed_by(
        "sanne@example.org",
        "@",
        MAIL_HOST
    ));
    assert!(every_mark_is_followed_by(
        "https://example.zoom.us/my/x",
        "http",
        LINK_START
    ));
    assert!(!every_mark_is_followed_by(
        "http://example.com",
        "http",
        LINK_START
    ));
    assert!(!every_mark_is_followed_by(
        "https://zoom.us/j/1",
        "http",
        LINK_START
    ));
}

#[test]
fn pictures_are_the_same_on_every_run_and_show_something() {
    let (first, second) = (every(Lang::Nl), every(Lang::Nl));
    for ((name, one), (_, other)) in first.iter().zip(&second) {
        assert_eq!(one.pictures(), other.pictures(), "{name}");
        for picture in one.pictures() {
            let shades: HashSet<&[u8]> = picture.bytes().chunks_exact(4).collect();
            assert!(shades.len() > 16, "{name} has a flat picture");
        }
    }
}

#[test]
fn all_pictures_together_stay_small() {
    for lang in Lang::ALL {
        let bytes: usize = every(lang)
            .iter()
            .flat_map(|(_, sample)| sample.pictures())
            .map(|picture| picture.bytes().len())
            .sum();
        assert!(bytes <= PIXEL_BUDGET_BYTES, "{bytes} bytes");
    }
}
