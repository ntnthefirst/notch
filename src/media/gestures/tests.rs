use super::*;

const NOTCH: i32 = tuning::WHEEL_NOTCH;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

/// The volume change of an action, in whole percents.
fn percents(action: Option<Action>) -> i32 {
    match action {
        Some(Action::Volume(change)) => {
            let percents = change / tuning::VOLUME_GRAIN;
            assert!(close(percents, percents.round()), "{change} is not whole");
            percents.round() as i32
        }
        None => 0,
        other => panic!("not a volume change: {other:?}"),
    }
}

#[test]
fn only_a_middle_click_means_something_for_the_music() {
    let gestures = Gestures::new();
    assert_eq!(gestures.clicked(Button::Middle), Some(Action::ToggleMute));
    assert_eq!(gestures.clicked(Button::Left), None);
    assert_eq!(gestures.clicked(Button::Right), None);
}

#[test]
fn a_swipe_to_the_left_is_the_next_track() {
    let mut gestures = Gestures::new();
    gestures.drag_started();
    assert_eq!(gestures.dragged(-10.0, 1.0), None);
    assert_eq!(gestures.dragged(-39.9, 2.0), None);
    assert_eq!(gestures.dragged(-40.0, 2.0), Some(Action::NextTrack));
}

#[test]
fn a_swipe_to_the_right_is_the_previous_track() {
    let mut gestures = Gestures::new();
    gestures.drag_started();
    assert_eq!(gestures.dragged(25.0, -3.0), None);
    assert_eq!(gestures.dragged(52.0, -3.0), Some(Action::PreviousTrack));
}

#[test]
fn one_drag_changes_track_once() {
    let mut gestures = Gestures::new();
    gestures.drag_started();
    assert_eq!(gestures.dragged(-60.0, 0.0), Some(Action::NextTrack));
    assert_eq!(gestures.dragged(-200.0, 0.0), None);
    // Not even all the way back and out the other side.
    assert_eq!(gestures.dragged(200.0, 0.0), None);

    gestures.drag_ended();
    gestures.drag_started();
    assert_eq!(gestures.dragged(-60.0, 0.0), Some(Action::NextTrack));
    // A press that follows without a release in between starts over too.
    gestures.drag_started();
    assert_eq!(gestures.dragged(60.0, 0.0), Some(Action::PreviousTrack));
}

#[test]
fn dragging_the_notch_up_never_changes_track() {
    let mut gestures = Gestures::new();
    gestures.drag_started();
    assert_eq!(gestures.dragged(-5.0, -20.0), None);
    assert_eq!(gestures.dragged(-12.0, -45.0), None);
    // The hand wanders sideways afterwards: still the same tuck away.
    assert_eq!(gestures.dragged(-150.0, -45.0), None);
    assert_eq!(gestures.dragged(150.0, 60.0), None);
}

#[test]
fn a_slanted_drag_must_be_mostly_sideways() {
    let mut gestures = Gestures::new();
    gestures.drag_started();
    assert_eq!(gestures.dragged(-45.0, 40.0), None);
    assert_eq!(gestures.dragged(-59.0, 40.0), None);
    assert_eq!(gestures.dragged(-60.0, 40.0), Some(Action::NextTrack));
}

#[test]
fn movement_that_is_not_a_number_is_no_swipe() {
    let mut gestures = Gestures::new();
    gestures.drag_started();
    assert_eq!(gestures.dragged(f32::NAN, 0.0), None);
    assert_eq!(gestures.dragged(-80.0, f32::NAN), None);
    assert_eq!(gestures.dragged(f32::NAN, f32::NAN), None);
    assert_eq!(gestures.dragged(-80.0, 0.0), Some(Action::NextTrack));
}

#[test]
fn one_click_of_a_tilt_wheel_changes_track() {
    let mut gestures = Gestures::new();
    assert_eq!(
        gestures.scrolled_sideways(NOTCH, 0),
        Some(Action::NextTrack)
    );
    assert_eq!(
        gestures.scrolled_sideways(-NOTCH, 1_000),
        Some(Action::PreviousTrack)
    );
}

#[test]
fn holding_a_tilt_wheel_changes_track_once() {
    let mut gestures = Gestures::new();
    let changes = (0..20)
        .filter_map(|repeat| gestures.scrolled_sideways(NOTCH, repeat * 100))
        .count();
    assert_eq!(changes, 1);
}

#[test]
fn a_touchpad_swipe_changes_track_once_however_long_it_coasts() {
    let mut gestures = Gestures::new();
    let mut fired = Vec::new();
    // Fingers move, then the scroll coasts on for a second.
    for event in 0..140_u64 {
        let delta = if event < 20 { 15 } else { 3 };
        if let Some(action) = gestures.scrolled_sideways(delta, event * 8) {
            fired.push((event, action));
        }
    }
    assert_eq!(fired, [(7, Action::NextTrack)]);

    // After a pause the next swipe counts again.
    let later = 140 * 8 + tuning::SWIPE_WHEEL_GAP_MS + 1;
    assert_eq!(gestures.scrolled_sideways(-90, later), None);
    assert_eq!(
        gestures.scrolled_sideways(-90, later + 8),
        Some(Action::PreviousTrack)
    );
}

#[test]
fn turning_around_while_coasting_is_a_new_swipe() {
    let mut gestures = Gestures::new();
    assert_eq!(gestures.scrolled_sideways(130, 0), Some(Action::NextTrack));
    assert_eq!(gestures.scrolled_sideways(20, 10), None);
    assert_eq!(gestures.scrolled_sideways(-30, 20), None);
    assert_eq!(gestures.scrolled_sideways(-50, 30), None);
    assert_eq!(
        gestures.scrolled_sideways(-40, 40),
        Some(Action::PreviousTrack)
    );
}

#[test]
fn a_swipe_that_stopped_short_is_forgotten() {
    let mut gestures = Gestures::new();
    assert_eq!(gestures.scrolled_sideways(70, 0), None);
    assert_eq!(gestures.scrolled_sideways(70, 1_000), None);
    assert_eq!(gestures.scrolled_sideways(-40, 1_010), None);
    // Back and forth within one swipe cancels out.
    assert_eq!(gestures.scrolled_sideways(80, 1_020), None);
    assert_eq!(
        gestures.scrolled_sideways(10, 1_030),
        Some(Action::NextTrack)
    );
}

#[test]
fn a_calm_notch_is_one_small_step() {
    let mut gestures = Gestures::new();
    assert_eq!(percents(gestures.scrolled(NOTCH, 0)), 2);
    assert_eq!(percents(gestures.scrolled(-NOTCH, 2_000)), -2);
    // Unhurried scrolling stays at that step.
    for notch in 0..12 {
        let at = 5_000 + notch * 250;
        assert_eq!(percents(gestures.scrolled(NOTCH, at)), 2, "notch {notch}");
    }
}

#[test]
fn a_fast_turn_counts_for_more() {
    let mut gestures = Gestures::new();
    let steps: Vec<_> = (0..6)
        .map(|notch| percents(gestures.scrolled(NOTCH, notch * 10)))
        .collect();
    assert_eq!(steps, [2, 6, 6, 6, 6, 6]);
}

#[test]
fn the_steps_grow_gradually_with_the_pace() {
    let mut gestures = Gestures::new();
    let steps: Vec<_> = (0..10)
        .map(|notch| percents(gestures.scrolled(-NOTCH, notch * 50)))
        .collect();
    assert_eq!(steps[0], -2);
    assert!(
        steps.windows(2).all(|pair| pair[1] <= pair[0] + 1),
        "{steps:?}"
    );
    let total: i32 = steps.iter().sum();
    assert!((-60..-20).contains(&total), "{steps:?}");
    let last = steps[9];
    assert!((-6..=-4).contains(&last), "{steps:?}");
}

#[test]
fn a_pause_or_a_turn_brings_back_the_calm_step() {
    let mut gestures = Gestures::new();
    for notch in 0..5 {
        gestures.scrolled(NOTCH, notch * 10);
    }
    assert_eq!(percents(gestures.scrolled(-NOTCH, 50)), -2, "turned around");
    for notch in 0..5 {
        gestures.scrolled(-NOTCH, 60 + notch * 10);
    }
    let after = 100 + tuning::VOLUME_SCROLL_GAP_MS + 1;
    assert_eq!(percents(gestures.scrolled(-NOTCH, after)), -2, "paused");
}

#[test]
fn a_touchpad_moves_the_volume_in_single_percents() {
    let mut gestures = Gestures::new();
    let steps: Vec<_> = (0..100)
        .map(|event| percents(gestures.scrolled(4, event * 8)))
        .collect();
    assert!(steps.iter().all(|step| (0..=1).contains(step)), "{steps:?}");
    // A hundred small events add up to a little over three notches.
    assert_eq!(steps.iter().sum::<i32>(), 6);
}

#[test]
fn a_turn_of_nothing_changes_nothing() {
    let mut gestures = Gestures::new();
    gestures.scrolled(40, 0);
    let before = gestures;
    assert_eq!(gestures.scrolled(0, 5), None);
    assert_eq!(gestures.scrolled_sideways(0, 5), None);
    assert_eq!(gestures.volume, before.volume);
}

#[test]
fn the_largest_numbers_do_no_harm() {
    let mut gestures = Gestures::new();
    for (delta, at) in [(i32::MIN, 0), (i32::MAX, 1), (i32::MIN, u64::MAX), (1, 0)] {
        if let Some(Action::Volume(change)) = gestures.scrolled(delta, at) {
            assert!(change.is_finite());
            assert!((0.0..=1.0).contains(&nudged_volume(0.5, change)));
        }
    }
    assert_eq!(
        gestures.scrolled_sideways(i32::MIN, 0),
        Some(Action::PreviousTrack)
    );
    assert_eq!(
        gestures.scrolled_sideways(i32::MAX, 1),
        Some(Action::NextTrack)
    );
    assert_eq!(
        gestures.scrolled_sideways(i32::MIN, u64::MAX),
        Some(Action::PreviousTrack)
    );
    assert_eq!(gestures.dragged(f32::MIN, f32::MAX), None);
    assert_eq!(gestures.dragged(f32::NEG_INFINITY, 0.0), None);
}

#[test]
fn the_volume_stays_in_range_and_on_whole_percents() {
    assert!(close(nudged_volume(0.5, 0.02), 0.52));
    assert!(close(nudged_volume(0.5, -0.06), 0.44));
    assert!(close(nudged_volume(0.333, 0.0), 0.33));
    assert_eq!(nudged_volume(0.99, 0.06), 1.0);
    assert_eq!(nudged_volume(0.01, -0.06), 0.0);
    assert_eq!(nudged_volume(0.5, f32::INFINITY), 1.0);
    assert_eq!(nudged_volume(0.5, f32::NEG_INFINITY), 0.0);
    assert_eq!(nudged_volume(f32::NAN, 0.1), 0.0);
    assert_eq!(nudged_volume(f32::INFINITY, f32::NEG_INFINITY), 0.0);
    for percent in 0..=100 {
        let volume = percent as f32 / 100.0;
        assert!(close(nudged_volume(volume, 0.0), volume), "{percent}");
    }
}
