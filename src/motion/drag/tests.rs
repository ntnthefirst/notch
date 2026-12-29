use super::*;
use crate::motion::{Animated, Pace};
use crate::theme::motion::{FLICK_VELOCITY, PAGE, RUBBER_BAND};

const WIDTH: f32 = 720.0;
const FIVE: Pages = Pages {
    width: WIDTH,
    count: 5,
};

/// A drag that starts with `page` at rest in view.
fn from_page(page: usize) -> PageDrag {
    PageDrag::begin(FIVE, FIVE.position(page))
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-2
}

#[test]
fn pages_rest_one_width_apart() {
    assert_eq!(FIVE.position(0), 0.0);
    assert_eq!(FIVE.position(3), 3.0 * WIDTH);
    assert_eq!(FIVE.position(99), 4.0 * WIDTH);
}

#[test]
fn between_the_pages_the_strip_follows_the_finger_one_to_one() {
    let drag = from_page(2);
    for step in -140..=140 {
        let translation = step as f32 * 10.0;
        assert_eq!(drag.position(translation), 2.0 * WIDTH - translation);
    }
}

#[test]
fn past_the_first_page_it_follows_less_and_less() {
    let drag = from_page(0);
    let mut before = 0.0;
    let mut last_step = f32::MAX;
    for pulled in 1..=400 {
        let pull = pulled as f32 * 5.0;
        let shown = -drag.position(pull);
        assert!(shown > before, "stopped following at {pull}");
        assert!(
            shown <= RUBBER_BAND * pull,
            "followed too eagerly at {pull}"
        );
        let step = shown - before;
        assert!(step < last_step, "resistance does not grow at {pull}");
        (before, last_step) = (shown, step);
    }
}

#[test]
fn past_the_last_page_it_resists_the_same_way() {
    let (first, last) = (from_page(0), from_page(4));
    for pull in [1.0, 30.0, 250.0, 2000.0] {
        let beyond = last.position(-pull) - FIVE.position(4);
        assert!(close(beyond, -first.position(pull)), "uneven at {pull}");
        assert!(beyond > 0.0);
    }
}

#[test]
fn the_rubber_band_never_stretches_further_than_a_page() {
    let drag = from_page(0);
    for pull in [1.0e4, 1.0e9, f32::MAX] {
        let shown = -drag.position(pull);
        assert!(shown.is_finite() && shown <= WIDTH, "{shown} at {pull}");
    }
}

#[test]
fn there_is_no_jump_where_the_resistance_begins() {
    let drag = from_page(1);
    let at_start = drag.position(WIDTH);
    assert!(close(drag.position(WIDTH - 0.004), at_start));
    assert!(close(drag.position(WIDTH + 0.004), at_start));
    let at_end = drag.position(-3.0 * WIDTH);
    assert!(close(drag.position(-3.0 * WIDTH + 0.004), at_end));
    assert!(close(drag.position(-3.0 * WIDTH - 0.004), at_end));
}

#[test]
fn a_strip_caught_anywhere_stays_where_it_is() {
    // Between pages, in mid-flight, and stretched past either end.
    for position in [
        0.0, 333.0, 1440.0, 2880.0, -0.5, -45.0, -300.0, 2900.0, 3300.0,
    ] {
        let drag = PageDrag::begin(FIVE, position);
        assert!(close(drag.position(0.0), position), "moved from {position}");
        // And it follows the finger from there, in the right direction.
        assert!(drag.position(10.0) < drag.position(0.0));
        assert!(drag.position(-10.0) > drag.position(0.0));
    }
}

#[test]
fn a_strip_further_out_than_the_band_stretches_is_caught_at_full_stretch() {
    let end = FIVE.position(4);
    let beyond = PageDrag::begin(FIVE, end + 5000.0).position(0.0);
    assert!(
        beyond > end + 0.9 * WIDTH && beyond <= end + WIDTH,
        "{beyond}"
    );
    let before = PageDrag::begin(FIVE, -5000.0).position(0.0);
    assert!((-WIDTH..-0.9 * WIDTH).contains(&before), "{before}");
}

#[test]
fn a_slow_release_settles_on_the_nearest_page() {
    let drag = from_page(2);
    let slow = FLICK_VELOCITY - 1.0;
    for (translation, page) in [
        (0.0, 2),
        (-300.0, 2),
        (-359.0, 2),
        (-361.0, 3),
        (-700.0, 3),
        (300.0, 2),
        (400.0, 1),
        (-1000.0, 3),
        (-1100.0, 4),
    ] {
        assert_eq!(drag.release(translation, 0.0).page, page, "{translation}");
        assert_eq!(drag.release(translation, slow).page, page, "{translation}");
        assert_eq!(drag.release(translation, -slow).page, page, "{translation}");
    }
}

#[test]
fn a_flick_goes_on_to_the_next_page_however_short() {
    let drag = from_page(2);
    let flick = FLICK_VELOCITY;
    // To the left brings the next page in; to the right the one before.
    assert_eq!(drag.release(-20.0, -flick).page, 3);
    assert_eq!(drag.release(20.0, flick).page, 1);
    // A flick back against the drag returns to where it started.
    assert_eq!(drag.release(-300.0, flick).page, 2);
    assert_eq!(drag.release(300.0, -flick).page, 2);
    // After a long drag it lands on the neighbour in the flick's direction.
    assert_eq!(drag.release(-1000.0, -flick).page, 4);
    assert_eq!(drag.release(-1000.0, flick).page, 3);
}

#[test]
fn a_release_never_leaves_the_pages() {
    let (first, last) = (from_page(0), from_page(4));
    // Pulled past an end, it comes back to that end however it is flicked.
    for velocity in [0.0, 5000.0, -5000.0] {
        assert_eq!(first.release(900.0, velocity).page, 0);
        assert_eq!(last.release(-900.0, velocity).page, 4);
    }
    // A flick outwards from a page at rest goes nowhere either.
    assert_eq!(first.release(0.0, 5000.0).page, 0);
    assert_eq!(last.release(0.0, -5000.0).page, 4);
    assert_eq!(first.release(1.0e9, 1.0e9).page, 0);
    assert_eq!(last.release(-1.0e9, -1.0e9).page, 4);
}

#[test]
fn the_strip_is_released_where_it_is_and_at_the_speed_it_has() {
    let drag = from_page(2);
    let release = drag.release(-250.0, -640.0);
    assert_eq!(release.position, drag.position(-250.0));
    assert_eq!(release.velocity, 640.0);

    // Held back by the rubber band, it also moves slower than the finger.
    let stretched = from_page(0).release(200.0, 640.0);
    assert_eq!(stretched.position, from_page(0).position(200.0));
    assert!(stretched.velocity < 0.0);
    assert!(stretched.velocity.abs() < RUBBER_BAND * 640.0);
}

#[test]
fn the_released_speed_matches_how_the_strip_was_moving() {
    for start in [0, 2, 4] {
        let drag = from_page(start);
        for translation in [-300.0, 150.0, 500.0, 2000.0] {
            // The finger moves a little further at 1000 DIPs per second.
            let moved = drag.position(translation + 0.5) - drag.position(translation - 0.5);
            let release = drag.release(translation, 1000.0);
            assert!(
                (release.velocity - moved * 1000.0).abs() < 2.0,
                "{translation}"
            );
        }
    }
}

#[test]
fn a_release_hands_over_to_a_spring_that_ends_on_the_page() {
    let drag = from_page(1);
    let release = drag.release(-200.0, -900.0);
    assert_eq!(release.page, 2);

    let mut strip = Animated::new(release.position);
    let target = FIVE.position(release.page);
    strip.launch(0.0, release.velocity, target, PAGE, Pace::Full);
    assert_eq!(strip.sample(0.0).value, release.position);
    assert_eq!(strip.sample(0.0).velocity, release.velocity);
    assert_eq!(strip.sample(5.0).value, target);
}

#[test]
fn odd_strips_and_broken_numbers_are_harmless() {
    let odd = [
        Pages {
            width: WIDTH,
            count: 0,
        },
        Pages {
            width: WIDTH,
            count: 1,
        },
        Pages {
            width: 0.0,
            count: 3,
        },
        Pages {
            width: -5.0,
            count: 3,
        },
        Pages {
            width: f32::NAN,
            count: 3,
        },
        Pages {
            width: f32::INFINITY,
            count: 3,
        },
    ];
    for pages in odd {
        assert!(pages.position(1).is_finite(), "{pages:?}");
        for position in [0.0, 50.0, -50.0, f32::NAN, f32::INFINITY] {
            let drag = PageDrag::begin(pages, position);
            for translation in [0.0, 300.0, -300.0, f32::NAN, f32::NEG_INFINITY] {
                assert!(drag.position(translation).is_finite(), "{pages:?}");
                let release = drag.release(translation, f32::NAN);
                assert!(release.position.is_finite() && release.velocity.is_finite());
                assert!(release.page <= pages.count.saturating_sub(1), "{pages:?}");
            }
        }
    }
}
