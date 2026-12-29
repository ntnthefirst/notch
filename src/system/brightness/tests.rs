use super::*;
use crate::strings::Lang;

fn range(min: u32, max: u32) -> Range {
    Range::new(min, max).unwrap()
}

#[test]
fn a_percentage_never_exceeds_a_hundred() {
    assert_eq!(Percent::new(0), Percent::MIN);
    assert_eq!(Percent::new(100), Percent::MAX);
    assert_eq!(Percent::new(101), Percent::MAX);
    assert_eq!(Percent::new(u32::MAX), Percent::MAX);
    assert_eq!(Percent::new(37).get(), 37);
}

#[test]
fn a_range_without_room_is_no_range() {
    assert_eq!(Range::new(0, 0), None);
    assert_eq!(Range::new(50, 50), None);
    assert_eq!(Range::new(100, 0), None);
    assert!(Range::new(0, 1).is_some());
}

#[test]
fn the_usual_range_of_a_monitor_maps_one_to_one() {
    let usual = range(0, 100);
    for value in 0..=100 {
        assert_eq!(usual.percent(value).get() as u32, value);
        assert_eq!(usual.raw(Percent::new(value)), value);
    }
}

#[test]
fn other_ranges_are_scaled_and_rounded() {
    let wide = range(0, 255);
    assert_eq!(wide.raw(Percent::MIN), 0);
    assert_eq!(wide.raw(Percent::new(50)), 128);
    assert_eq!(wide.raw(Percent::MAX), 255);
    assert_eq!(wide.percent(128).get(), 50);
    assert_eq!(wide.percent(255).get(), 100);

    let shifted = range(20, 120);
    assert_eq!(shifted.raw(Percent::MIN), 20);
    assert_eq!(shifted.raw(Percent::new(25)), 45);
    assert_eq!(shifted.percent(45).get(), 25);

    let coarse = range(0, 10);
    assert_eq!(coarse.raw(Percent::new(44)), 4);
    assert_eq!(coarse.raw(Percent::new(45)), 5);
    assert_eq!(coarse.percent(4).get(), 40);
}

#[test]
fn a_value_outside_the_range_counts_as_its_nearest_end() {
    let shifted = range(20, 120);
    assert_eq!(shifted.percent(0), Percent::MIN);
    assert_eq!(shifted.percent(19), Percent::MIN);
    assert_eq!(shifted.percent(121), Percent::MAX);
    assert_eq!(shifted.percent(u32::MAX), Percent::MAX);
}

#[test]
fn the_slider_ends_reach_the_ends_of_any_range() {
    for (min, max) in [
        (0, 1),
        (0, 7),
        (3, 1000),
        (0, u32::MAX),
        (u32::MAX - 1, u32::MAX),
    ] {
        let range = range(min, max);
        assert_eq!(range.raw(Percent::MIN), min);
        assert_eq!(range.raw(Percent::MAX), max);
        assert_eq!(range.percent(min), Percent::MIN);
        assert_eq!(range.percent(max), Percent::MAX);
    }
}

#[test]
fn a_place_on_the_slider_comes_back_the_same_from_a_fine_range() {
    for (min, max) in [(0, 100), (0, 255), (10, 1010), (0, u32::MAX)] {
        let range = range(min, max);
        for value in 0..=100 {
            let percent = Percent::new(value);
            assert_eq!(range.percent(range.raw(percent)), percent, "{min}..{max}");
        }
    }
}

#[test]
fn levels_are_sorted_and_cleaned() {
    let levels = Levels::new(&[50, 0, 100, 50, 25, 200]).unwrap();
    assert_eq!(levels, Levels(vec![0, 25, 50, 100]));
    assert_eq!(Levels::new(&[]), None);
    assert_eq!(Levels::new(&[101, 255]), None);
}

#[test]
fn the_nearest_level_is_chosen_and_a_tie_goes_up() {
    let levels = Levels::new(&[0, 10, 20, 50, 100]).unwrap();
    let nearest = |wanted| levels.nearest(Percent::new(wanted)).get();
    assert_eq!(nearest(0), 0);
    assert_eq!(nearest(4), 0);
    assert_eq!(nearest(5), 10);
    assert_eq!(nearest(14), 10);
    assert_eq!(nearest(34), 20);
    assert_eq!(nearest(35), 50);
    assert_eq!(nearest(76), 100);
    assert_eq!(nearest(100), 100);

    // A panel that cannot go fully dark or fully bright.
    let narrow = Levels::new(&[30, 60]).unwrap();
    assert_eq!(narrow.nearest(Percent::MIN).get(), 30);
    assert_eq!(narrow.nearest(Percent::MAX).get(), 60);
    let single = Levels::new(&[40]).unwrap();
    assert_eq!(single.nearest(Percent::new(90)).get(), 40);
}

#[test]
fn every_whole_percent_is_itself_when_the_panel_supports_them_all() {
    let all: Vec<u8> = (0..=100).collect();
    let levels = Levels::new(&all).unwrap();
    for value in 0..=100 {
        assert_eq!(levels.nearest(Percent::new(value)).get() as u32, value);
    }
}

#[test]
fn the_panel_level_follows_the_power_source_it_names() {
    assert_eq!(panel_level(PanelPolicy::Mains, 80, 40, false), 80);
    assert_eq!(panel_level(PanelPolicy::Battery, 80, 40, true), 40);
    assert_eq!(panel_level(PanelPolicy::Unclear, 80, 40, true), 80);
    assert_eq!(panel_level(PanelPolicy::Unclear, 80, 40, false), 40);
}

#[test]
fn a_screen_is_called_by_its_name_or_by_what_it_is() {
    let screen = |kind, name: &str| Screen {
        kind,
        name: name.to_owned(),
        brightness: Ok(Percent::new(50)),
    };
    assert_eq!(
        screen(Kind::External, " DELL U2720Q ").title(),
        Title::Name("DELL U2720Q")
    );
    assert_eq!(
        screen(Kind::External, "  ").title(),
        Title::Text(Text::ScreenExternal)
    );
    assert_eq!(
        screen(Kind::BuiltIn, "LGD05E5").title(),
        Title::Text(Text::ScreenBuiltIn)
    );
}

#[test]
fn every_refusal_has_a_sentence_of_its_own() {
    for lang in Lang::ALL {
        let not_supported = Refusal::NotSupported.text().get(lang);
        let failed = Refusal::Failed.text().get(lang);
        assert!(not_supported.ends_with('.'));
        assert!(failed.ends_with('.'));
        assert_ne!(not_supported, failed);
    }
}

#[test]
fn a_line_of_the_page_leads_to_its_screen() {
    // A laptop with two monitors.
    assert_eq!(slot(true, 2, 0), Some(Slot::BuiltIn));
    assert_eq!(slot(true, 2, 1), Some(Slot::External(0)));
    assert_eq!(slot(true, 2, 2), Some(Slot::External(1)));
    assert_eq!(slot(true, 2, 3), None);
    // A desktop PC with two monitors.
    assert_eq!(slot(false, 2, 0), Some(Slot::External(0)));
    assert_eq!(slot(false, 2, 1), Some(Slot::External(1)));
    assert_eq!(slot(false, 2, 2), None);
    // A laptop by itself, and no screen at all.
    assert_eq!(slot(true, 0, 0), Some(Slot::BuiltIn));
    assert_eq!(slot(true, 0, 1), None);
    assert_eq!(slot(false, 0, 0), None);
    assert_eq!(slot(true, 2, usize::MAX), None);
}

fn output(source: &str, name: &str, built_in: bool) -> Output {
    Output {
        source: source.to_owned(),
        name: name.to_owned(),
        built_in,
    }
}

fn found(source: &str, answers: bool) -> Found {
    Found {
        source: source.to_owned(),
        answers,
    }
}

fn external(name: &str) -> Role {
    Role::External(name.to_owned())
}

#[test]
fn a_laptop_with_a_monitor_beside_it() {
    let outputs = [
        output(r"\\.\DISPLAY1", "", true),
        output(r"\\.\DISPLAY2", "DELL U2720Q", false),
    ];
    let monitors = [found(r"\\.\DISPLAY1", false), found(r"\\.\DISPLAY2", true)];
    assert_eq!(
        roles(&outputs, &monitors),
        [Role::BuiltIn, external("DELL U2720Q")]
    );
}

#[test]
fn a_plugged_in_monitor_that_stays_silent_is_still_external() {
    let outputs = [
        output(r"\\.\DISPLAY1", "", true),
        output(r"\\.\DISPLAY2", "Beamer", false),
    ];
    let monitors = [found(r"\\.\DISPLAY1", false), found(r"\\.\DISPLAY2", false)];
    assert_eq!(
        roles(&outputs, &monitors),
        [Role::BuiltIn, external("Beamer")]
    );
}

#[test]
fn a_desktop_pc_has_only_external_monitors() {
    let outputs = [
        output(r"\\.\DISPLAY1", "Left", false),
        output(r"\\.\DISPLAY2", "Right", false),
    ];
    let monitors = [found(r"\\.\DISPLAY2", true), found(r"\\.\DISPLAY1", false)];
    assert_eq!(
        roles(&outputs, &monitors),
        [external("Right"), external("Left")]
    );
}

#[test]
fn a_laptop_that_shows_the_same_on_its_panel_and_a_monitor() {
    // Both outputs share one desktop area. The silent one is the panel,
    // wherever it stands in the list.
    let outputs = [
        output(r"\\.\DISPLAY1", "TV", false),
        output(r"\\.\DISPLAY1", "", true),
    ];
    let answering_first = [found(r"\\.\DISPLAY1", true), found(r"\\.\DISPLAY1", false)];
    assert_eq!(
        roles(&outputs, &answering_first),
        [external("TV"), Role::BuiltIn]
    );
    let silent_first = [found(r"\\.\DISPLAY1", false), found(r"\\.\DISPLAY1", true)];
    assert_eq!(
        roles(&outputs, &silent_first),
        [Role::BuiltIn, external("TV")]
    );
    // Neither answers: one of them is the panel, the other keeps its name.
    let both_silent = [found(r"\\.\DISPLAY1", false), found(r"\\.\DISPLAY1", false)];
    assert_eq!(
        roles(&outputs, &both_silent),
        [Role::BuiltIn, external("TV")]
    );
}

#[test]
fn a_monitor_the_configuration_does_not_list_is_external_without_a_name() {
    let monitors = [found(r"\\.\DISPLAY1", false), found(r"\\.\DISPLAY3", true)];
    assert_eq!(roles(&[], &monitors), [external(""), external("")]);
    let outputs = [output(r"\\.\DISPLAY1", "Only", false)];
    assert_eq!(roles(&outputs, &monitors), [external("Only"), external("")]);
    assert_eq!(roles(&outputs, &[]), []);
}

#[test]
fn names_are_handed_out_once_and_in_order() {
    let outputs = [
        output(r"\\.\DISPLAY1", " A ", false),
        output(r"\\.\DISPLAY1", "B", false),
    ];
    let monitors = [
        found(r"\\.\DISPLAY1", true),
        found(r"\\.\DISPLAY1", true),
        found(r"\\.\DISPLAY1", true),
    ];
    assert_eq!(
        roles(&outputs, &monitors),
        [external("A"), external("B"), external("")]
    );
}
