use super::*;
use crate::strings::Lang;

/// Some day in the 2020s, in milliseconds since the Unix epoch.
const START: u64 = 20_000 * DAY_MS;
const HALF_LIFE: u64 = tuning::COUNTER_HALF_LIFE_DAYS as u64;

pub(super) fn day(number: u64) -> u64 {
    START + number * DAY_MS
}

fn used(name: &str, uses: u32) -> Used {
    Used {
        name: name.to_owned(),
        uses,
    }
}

/// Counts `times` uses on one day.
pub(super) fn count(
    counters: &mut Counters,
    usage: Usage,
    app: &str,
    name: &str,
    times: u32,
    on: u64,
) {
    for _ in 0..times {
        counters.record(usage, app, name, day(on));
    }
}

#[test]
fn uses_are_counted_per_app_and_per_kind() {
    let mut counters = Counters::default();
    assert!(counters.is_empty());
    count(&mut counters, Usage::Page, "explorer.exe", "tray", 4, 0);
    count(&mut counters, Usage::Page, "explorer.exe", "convert", 1, 0);
    count(&mut counters, Usage::Format, "explorer.exe", "jpg", 2, 0);
    count(&mut counters, Usage::Format, "winword.exe", "pdf", 3, 0);
    assert_eq!(
        counters.summary(),
        [
            AppUsage {
                app: "explorer".to_owned(),
                pages: vec![used("tray", 4), used("convert", 1)],
                formats: vec![used("jpg", 2)],
            },
            AppUsage {
                app: "winword".to_owned(),
                pages: Vec::new(),
                formats: vec![used("pdf", 3)],
            },
        ]
    );
}

#[test]
fn names_ignore_case_folder_and_extension() {
    let mut counters = Counters::default();
    counters.record(Usage::Page, "Explorer.EXE", "Tray", day(0));
    counters.record(Usage::Page, r"C:\Windows\explorer.exe", " tray ", day(0));
    counters.record(Usage::Page, "explorer", "TRAY", day(0));
    assert_eq!(
        counters.weight("explorer", Usage::Page, "tray"),
        3 * ONE_USE
    );
    assert_eq!(
        counters.favourite(Usage::Page, "EXPLORER.exe"),
        Some("tray")
    );
}

#[test]
fn names_that_cannot_be_remembered_are_not_counted() {
    let mut counters = Counters::default();
    let too_long = "x".repeat(tuning::NAME_MAX_CHARS + 1);
    counters.record(Usage::Page, "", "tray", day(0));
    counters.record(Usage::Page, "explorer.exe", "", day(0));
    counters.record(Usage::Page, "explorer.exe", "two\tfields", day(0));
    counters.record(Usage::Format, "explorer.exe", "two\nlines", day(0));
    counters.record(Usage::Format, &too_long, "pdf", day(0));
    assert!(counters.is_empty());
    assert_eq!(counters.favourite(Usage::Page, ""), None);
}

#[test]
fn a_favourite_needs_enough_uses_and_a_clear_lead() {
    let mut counters = Counters::default();
    let favourite = |counters: &Counters| {
        counters
            .favourite(Usage::Page, "code.exe")
            .map(str::to_owned)
    };
    assert_eq!(favourite(&counters), None);
    count(&mut counters, Usage::Page, "code.exe", "notes", 2, 0);
    assert_eq!(favourite(&counters), None, "twice is not a habit yet");
    count(&mut counters, Usage::Page, "code.exe", "notes", 1, 0);
    assert_eq!(favourite(&counters).as_deref(), Some("notes"));

    count(&mut counters, Usage::Page, "code.exe", "calendar", 3, 0);
    assert_eq!(favourite(&counters), None, "three against three is a tie");
    count(&mut counters, Usage::Page, "code.exe", "calendar", 1, 0);
    assert_eq!(
        favourite(&counters),
        None,
        "four against three is no clear lead"
    );
    count(&mut counters, Usage::Page, "code.exe", "calendar", 1, 0);
    assert_eq!(favourite(&counters).as_deref(), Some("calendar"));

    // Other apps and the other kind of use have their own favourites.
    assert_eq!(counters.favourite(Usage::Page, "chrome.exe"), None);
    assert_eq!(counters.favourite(Usage::Format, "code.exe"), None);
}

#[test]
fn formats_are_ranked_by_use_and_the_rest_keeps_its_order() {
    let mut counters = Counters::default();
    let offered = ["jpg", "png", "webp", "pdf"];
    let ranked = |counters: &Counters, app: &str| counters.ranked(Usage::Format, app, &offered);
    assert_eq!(ranked(&counters, "explorer.exe"), offered);

    count(&mut counters, Usage::Format, "explorer.exe", "webp", 1, 0);
    assert_eq!(
        ranked(&counters, "explorer.exe"),
        ["webp", "jpg", "png", "pdf"]
    );
    count(&mut counters, Usage::Format, "explorer.exe", "PDF", 2, 0);
    assert_eq!(
        ranked(&counters, "explorer.exe"),
        ["pdf", "webp", "jpg", "png"]
    );

    // What one app converts to says nothing about another app.
    assert_eq!(ranked(&counters, "chrome.exe"), offered);
    assert_eq!(ranked(&counters, ""), offered);
    let none: [&str; 0] = [];
    assert!(
        counters
            .ranked(Usage::Format, "explorer.exe", &none)
            .is_empty()
    );
}

#[test]
fn a_habit_halves_with_every_half_life() {
    let mut counters = Counters::default();
    count(&mut counters, Usage::Page, "explorer.exe", "tray", 8, 0);
    let weight = |counters: &Counters| counters.weight("explorer", Usage::Page, "tray");
    assert_eq!(weight(&counters), 8 * ONE_USE);
    counters.decay(day(HALF_LIFE));
    assert_eq!(weight(&counters), 4 * ONE_USE);
    counters.decay(day(2 * HALF_LIFE));
    assert_eq!(weight(&counters), 2 * ONE_USE);
    assert_eq!(counters.summary()[0].pages, [used("tray", 2)]);
}

#[test]
fn an_unused_habit_fades_day_by_day_and_is_forgotten() {
    let mut counters = Counters::default();
    count(&mut counters, Usage::Format, "explorer.exe", "jpg", 1, 0);
    let mut previous = ONE_USE;
    let mut forgotten_on = None;
    for number in 1..=365 {
        counters.decay(day(number));
        let now = counters.weight("explorer", Usage::Format, "jpg");
        assert!(
            now < previous || now == 0,
            "day {number}: {now} after {previous}"
        );
        if now == 0 && forgotten_on.is_none() {
            forgotten_on = Some(number);
            assert!(counters.is_empty());
        }
        previous = now;
    }
    let forgotten_on = forgotten_on.expect("one use is forgotten within a year");
    assert!(forgotten_on > HALF_LIFE, "forgotten on day {forgotten_on}");
}

#[test]
fn fading_in_daily_steps_matches_one_long_step() {
    let mut daily = Counters::default();
    count(&mut daily, Usage::Page, "explorer.exe", "tray", 10, 0);
    let mut at_once = daily.clone();
    for number in 1..=90 {
        daily.decay(day(number));
    }
    at_once.decay(day(90));
    let weight = |counters: &Counters| counters.weight("explorer", Usage::Page, "tray");
    assert_eq!(weight(&at_once), 1_250);
    // Each step rounds to a thousandth of a use; that never adds up to much.
    assert!(weight(&daily).abs_diff(weight(&at_once)) <= 20);
    assert_eq!(daily.decayed_to_ms, at_once.decayed_to_ms);
}

#[test]
fn part_of_a_day_is_not_lost_between_steps() {
    let mut counters = Counters::default();
    count(&mut counters, Usage::Page, "explorer.exe", "tray", 8, 0);
    // Sixty half days are thirty whole days, however they are cut up.
    for half_day in 1..=2 * HALF_LIFE {
        counters.decay(START + half_day * DAY_MS / 2);
    }
    let weight = counters.weight("explorer", Usage::Page, "tray");
    assert!(weight.abs_diff(4 * ONE_USE) <= 20, "{weight}");
}

#[test]
fn a_clock_that_is_set_back_fades_nothing() {
    let mut counters = Counters::default();
    count(&mut counters, Usage::Page, "explorer.exe", "tray", 5, 10);
    let before = counters.clone();
    counters.decay(day(3));
    counters.decay(0);
    assert_eq!(counters, before);
    counters.record(Usage::Page, "explorer.exe", "tray", day(3));
    assert_eq!(
        counters.weight("explorer", Usage::Page, "tray"),
        6 * ONE_USE
    );
}

#[test]
fn a_new_habit_takes_over_from_an_old_one() {
    let mut counters = Counters::default();
    for number in 0..=10 {
        count(
            &mut counters,
            Usage::Page,
            "code.exe",
            "calendar",
            2,
            number,
        );
    }
    assert_eq!(
        counters.favourite(Usage::Page, "code.exe"),
        Some("calendar")
    );

    // From day 40 on the user opens notes instead, once a day.
    let mut took_over_on = None;
    for number in 40..=160 {
        counters.record(Usage::Page, "code.exe", "notes", day(number));
        let favourite = counters.favourite(Usage::Page, "code.exe");
        match took_over_on {
            None if favourite == Some("notes") => took_over_on = Some(number),
            None => {}
            Some(_) => assert_eq!(favourite, Some("notes"), "day {number}"),
        }
    }
    let took_over_on = took_over_on.expect("the new habit takes over");
    assert!((45..=80).contains(&took_over_on), "day {took_over_on}");
    // The old habit is gone from the summary as well in the end.
    counters.decay(day(600));
    counters.record(Usage::Page, "code.exe", "notes", day(600));
    assert_eq!(counters.summary()[0].pages, [used("notes", 1)]);
}

#[test]
fn the_summary_rounds_to_whole_uses_and_never_shows_zero() {
    assert_eq!(whole_uses(1), 1);
    assert_eq!(whole_uses(499), 1);
    assert_eq!(whole_uses(1_499), 1);
    assert_eq!(whole_uses(1_500), 2);
    assert_eq!(whole_uses(12_400), 12);
    for lang in Lang::ALL {
        assert!(!Counters::EMPTY.get(lang).is_empty());
        assert_ne!(
            Usage::Page.title().get(lang),
            Usage::Format.title().get(lang)
        );
    }
}

#[test]
fn a_reset_forgets_everything() {
    let mut counters = Counters::default();
    count(&mut counters, Usage::Page, "explorer.exe", "tray", 4, 0);
    count(&mut counters, Usage::Format, "winword.exe", "pdf", 3, 0);
    counters.reset();
    assert!(counters.is_empty());
    assert_eq!(counters, Counters::default());
    assert!(counters.summary().is_empty());
    assert_eq!(counters.favourite(Usage::Page, "explorer.exe"), None);
}

#[test]
fn a_habit_cannot_grow_without_end() {
    let text = format!(
        "notch-counters\t1\nformat\texplorer\tjpg\t{}\n",
        MAX_WEIGHT - 1
    );
    let mut counters = Counters::import(&text).unwrap();
    counters.record(Usage::Format, "explorer.exe", "jpg", 0);
    counters.record(Usage::Format, "explorer.exe", "jpg", 0);
    assert_eq!(
        counters.weight("explorer", Usage::Format, "jpg"),
        MAX_WEIGHT
    );
}

#[test]
fn the_weakest_habit_makes_room_for_a_new_one() {
    let mut counters = Counters::default();
    count(&mut counters, Usage::Page, "explorer.exe", "tray", 5, 0);
    let extra = 40;
    for index in 0..tuning::COUNTER_MAX_ENTRIES + extra {
        counters.record(Usage::Format, &format!("app{index}.exe"), "pdf", day(0));
    }
    assert_eq!(counters.weights.len(), tuning::COUNTER_MAX_ENTRIES);
    assert_eq!(
        counters.weight("explorer", Usage::Page, "tray"),
        5 * ONE_USE
    );
    let newest = format!("app{}", tuning::COUNTER_MAX_ENTRIES + extra - 1);
    assert_eq!(counters.weight(&newest, Usage::Format, "pdf"), ONE_USE);

    // A stored file with too much in it is cut down the same way.
    let mut text = counters.export();
    for index in 0..extra {
        text.push_str(&format!("page\textra{index}\ttray\t10\n"));
    }
    let read = Counters::import(&text).unwrap();
    assert_eq!(read.weights.len(), tuning::COUNTER_MAX_ENTRIES);
    assert_eq!(read.weight("extra0", Usage::Page, "tray"), 0);
}
