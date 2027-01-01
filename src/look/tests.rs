use super::*;
use crate::theme::Color;
use crate::theme::glass::{GLASS, GLASS_LIGHT};
use crate::theme::palette::LIGHT;

/// Everything that speaks against glass, one thing at a time.
fn unfit() -> [Facts; 8] {
    [
        Facts {
            transparency: Some(false),
            ..Facts::IDEAL
        },
        Facts {
            transparency: None,
            ..Facts::IDEAL
        },
        Facts {
            battery_saver: Some(true),
            ..Facts::IDEAL
        },
        Facts {
            battery_saver: None,
            ..Facts::IDEAL
        },
        Facts {
            high_contrast: true,
            ..Facts::IDEAL
        },
        Facts {
            remote: true,
            ..Facts::IDEAL
        },
        Facts {
            build: Some(LEAST_BUILD - 1),
            ..Facts::IDEAL
        },
        Facts {
            build: None,
            ..Facts::IDEAL
        },
    ]
}

#[test]
fn glass_needs_every_fact_on_its_side() {
    for setting in [Surface::Automatic, Surface::Glass] {
        assert_eq!(choose(setting, &Facts::IDEAL, false), Look::Glass);
        for facts in unfit() {
            assert_eq!(choose(setting, &facts, false), Look::Solid, "{facts:?}");
        }
        assert_eq!(choose(setting, &Facts::UNKNOWN, false), Look::Solid);
    }
}

#[test]
fn solid_is_solid_whatever_the_pc_can_do() {
    assert_eq!(choose(Surface::Solid, &Facts::IDEAL, false), Look::Solid);
}

#[test]
fn glass_that_failed_is_not_chosen() {
    assert_eq!(choose(Surface::Glass, &Facts::IDEAL, true), Look::Solid);
}

#[test]
fn a_failure_lasts_until_something_changes() {
    let chooser = Chooser::new(Surface::Automatic, Facts::IDEAL);
    assert_eq!(chooser.look(), Look::Glass);
    chooser.glass_failed();
    assert_eq!(chooser.look(), Look::Solid);

    // The same facts and the same setting once more are not a change.
    assert!(!chooser.set_facts(Facts::IDEAL));
    assert!(!chooser.set_setting(Surface::Automatic));
    assert_eq!(chooser.look(), Look::Solid);

    // Another setting is, also one with the same meaning.
    assert!(chooser.set_setting(Surface::Glass));
    assert_eq!(chooser.look(), Look::Glass);
}

#[test]
fn a_change_of_the_look_is_told_once() {
    let chooser = Chooser::new(Surface::Automatic, Facts::IDEAL);
    let saving = Facts {
        battery_saver: Some(true),
        ..Facts::IDEAL
    };
    assert!(chooser.set_facts(saving));
    assert!(!chooser.set_facts(saving));
    // Another fact changes, but the look stays as it is.
    assert!(!chooser.set_facts(Facts {
        remote: true,
        ..saving
    }));
    assert!(chooser.set_facts(Facts::IDEAL));
}

#[test]
fn a_contrast_theme_decides_the_colours() {
    let colour = Color::rgb(1, 2, 3);
    let theme = SystemColors {
        window: colour,
        window_text: colour,
        hotlight: colour,
        gray_text: colour,
        highlight: colour,
        highlight_text: colour,
        button_face: colour,
        button_text: colour,
    };
    let chooser = Chooser::new(Surface::Automatic, Facts::IDEAL);
    assert_eq!(chooser.palette(), GLASS);
    chooser.set_colours(Colours::Light);
    assert!(chooser.set_windows_colours(true, Some(theme)));
    assert_eq!(chooser.palette().text, colour);
    assert!(chooser.set_windows_colours(true, None));
    chooser.set_colours(Colours::Dark);
    chooser.set_setting(Surface::Solid);
    assert_eq!(chooser.palette(), DARK);
}

#[test]
fn light_or_dark_follows_windows_until_the_user_chooses() {
    let chooser = Chooser::new(Surface::Automatic, Facts::IDEAL);
    assert_eq!(chooser.palette(), GLASS);
    assert!(chooser.set_windows_colours(true, None));
    assert!(!chooser.set_windows_colours(true, None));
    assert_eq!(chooser.palette(), GLASS_LIGHT);
    // Glass that fails leaves a panel just as light.
    chooser.glass_failed();
    assert_eq!(chooser.palette(), LIGHT);

    chooser.set_colours(Colours::Dark);
    assert_eq!(chooser.palette(), DARK);
    assert!(!chooser.set_windows_colours(false, None));
    chooser.set_colours(Colours::Light);
    assert_eq!(chooser.palette(), LIGHT);
}

#[test]
fn the_reason_for_no_glass_is_the_one_that_holds() {
    assert_eq!(obstacle(&Facts::IDEAL, false), None);
    assert_eq!(obstacle(&Facts::IDEAL, true), Some(Obstacle::Failed));
    assert_eq!(obstacle(&Facts::UNKNOWN, false), Some(Obstacle::Unknown));
    let saving = Facts {
        battery_saver: Some(true),
        ..Facts::IDEAL
    };
    assert_eq!(obstacle(&saving, false), Some(Obstacle::BatterySaver));
    let old = Facts {
        build: Some(LEAST_BUILD - 1),
        ..Facts::IDEAL
    };
    assert_eq!(obstacle(&old, false), Some(Obstacle::OldWindows));
}
