use super::*;
use crate::theme::motion::SETTLE_DISTANCE;

const FULL: Pace = Pace::Full;

/// Content of 500 in a view of 200: it scrolls 300.
fn scroll() -> Scroll {
    let mut scroll = Scroll::default();
    scroll.set_extent(500.0, 200.0, 0.0, FULL);
    scroll
}

#[test]
fn content_that_fits_does_not_scroll() {
    let mut scroll = Scroll::default();
    scroll.set_extent(150.0, 200.0, 0.0, FULL);
    assert_eq!(scroll.limit(), 0.0);
    scroll.wheel(3.0, 0.0, FULL);
    assert_eq!(scroll.offset(10.0), 0.0);
    assert!(scroll.is_settled(10.0));
}

#[test]
fn the_wheel_moves_a_notch_on_a_spring() {
    let mut scroll = scroll();
    assert!(scroll.is_settled(0.0));
    scroll.wheel(1.0, 1.0, FULL);
    assert_eq!(scroll.offset(1.0), 0.0);
    assert!(!scroll.is_settled(1.0));
    let halfway = scroll.offset(1.1);
    assert!(halfway > 0.0 && halfway < WHEEL_NOTCH);
    assert_eq!(scroll.offset(5.0), WHEEL_NOTCH);
    assert!(scroll.is_settled(5.0));
}

#[test]
fn quick_turns_of_the_wheel_add_up_and_stop_at_the_ends() {
    let mut scroll = scroll();
    scroll.wheel(1.0, 1.0, FULL);
    scroll.wheel(1.0, 1.02, FULL);
    assert_eq!(scroll.offset(5.0), 2.0 * WHEEL_NOTCH);
    scroll.wheel(100.0, 5.0, FULL);
    assert_eq!(scroll.offset(9.0), 300.0);
    scroll.wheel(-100.0, 9.0, FULL);
    assert_eq!(scroll.offset(15.0), 0.0);
}

#[test]
fn with_animations_off_the_wheel_jumps() {
    let mut scroll = scroll();
    scroll.wheel(1.0, 1.0, Pace::Reduced);
    assert_eq!(scroll.offset(1.0), WHEEL_NOTCH);
    assert!(scroll.is_settled(1.0));
}

#[test]
fn fingers_move_the_content_exactly() {
    let mut scroll = scroll();
    scroll.pan(30.0, 1.0);
    scroll.pan(12.5, 1.01);
    assert_eq!(scroll.offset(1.01), 42.5);
    assert!(!scroll.is_settled(1.01));
    assert_eq!(scroll.wake_at(), Some(1.01 + f64::from(SCROLL_IDLE)));
}

#[test]
fn past_an_end_the_content_follows_less_and_less() {
    let mut scroll = scroll();
    scroll.pan(-50.0, 1.0);
    let first = scroll.offset(1.0);
    assert!(first < 0.0 && first > -50.0);
    scroll.pan(-50.0, 1.01);
    let second = scroll.offset(1.01);
    assert!(second < first);
    assert!(first - second < -first, "the second 50 moves it less");
    // And never further than the view is high.
    scroll.pan(-100_000.0, 1.02);
    assert!(scroll.offset(1.02) > -200.0);
}

#[test]
fn fingers_that_stop_past_an_end_let_the_content_come_back() {
    let mut scroll = scroll();
    scroll.pan(-80.0, 1.0);
    // Still resting: nothing changes by itself yet.
    scroll.settle(1.05, FULL);
    assert!(scroll.wake_at().is_some());
    let pulled = scroll.offset(1.05);
    scroll.settle(1.0 + f64::from(SCROLL_IDLE), FULL);
    assert_eq!(scroll.wake_at(), None);
    let now = 1.0 + f64::from(SCROLL_IDLE);
    assert_eq!(scroll.offset(now), pulled);
    assert!(!scroll.is_settled(now));
    let later = scroll.offset(now + 0.1);
    assert!(later > pulled && later < 0.0);
    assert_eq!(scroll.offset(now + 5.0), 0.0);
    assert!(scroll.is_settled(now + 5.0));
}

#[test]
fn fingers_that_stop_inside_leave_the_content_there() {
    let mut scroll = scroll();
    scroll.pan(120.0, 1.0);
    scroll.settle(2.0, FULL);
    assert_eq!(scroll.offset(2.0), 120.0);
    assert!(scroll.is_settled(2.0));
}

#[test]
fn let_go_at_speed_the_content_coasts_and_comes_to_rest() {
    let mut scroll = scroll();
    scroll.pan(50.0, 1.0);
    scroll.release(400.0, 1.0, FULL);
    assert_eq!(scroll.wake_at(), None);
    let soon = scroll.offset(1.05);
    assert!(soon > 50.0);
    let rest = scroll.offset(20.0);
    assert!(rest > soon && rest <= 300.0);
    scroll.settle(20.0, FULL);
    assert!(scroll.is_settled(20.0));
    // On a whole DIP, so text in it is sharp.
    assert_eq!(rest, rest.round());
}

#[test]
fn a_coast_that_reaches_an_end_turns_back_to_it() {
    let mut scroll = scroll();
    scroll.pan(280.0, 1.0);
    scroll.release(3000.0, 1.0, FULL);
    let mut now = 1.0;
    let mut furthest: f32 = 0.0;
    for _ in 0..600 {
        now += 1.0 / 120.0;
        scroll.settle(now, FULL);
        furthest = furthest.max(scroll.offset(now));
    }
    assert!(furthest > 300.0, "it runs over the end first");
    assert!(furthest < 500.0);
    assert!((scroll.offset(now) - 300.0).abs() <= SETTLE_DISTANCE);
    assert!(scroll.is_settled(now));
}

#[test]
fn with_animations_off_letting_go_leaves_the_content_where_it_is() {
    let mut scroll = scroll();
    scroll.pan(50.0, 1.0);
    scroll.release(2000.0, 1.0, Pace::Reduced);
    assert_eq!(scroll.offset(1.0), 50.0);
    assert!(scroll.is_settled(1.0));
    scroll.pan(-90.0, 2.0);
    scroll.release(0.0, 2.0, Pace::Reduced);
    assert_eq!(scroll.offset(2.0), 0.0);
}

#[test]
fn the_wheel_takes_over_from_a_coast() {
    let mut scroll = scroll();
    scroll.pan(50.0, 1.0);
    scroll.release(600.0, 1.0, FULL);
    let at = scroll.offset(1.1);
    scroll.wheel(1.0, 1.1, FULL);
    assert_eq!(scroll.offset(1.1), at);
    assert!((scroll.offset(9.0) - (at + WHEEL_NOTCH)).abs() < 1.0e-3);
}

#[test]
fn content_that_got_shorter_is_brought_back_into_view() {
    let mut scroll = scroll();
    scroll.wheel(100.0, 0.0, Pace::Reduced);
    assert_eq!(scroll.offset(0.0), 300.0);
    scroll.set_extent(260.0, 200.0, 1.0, FULL);
    assert_eq!(scroll.limit(), 60.0);
    assert!(!scroll.is_settled(1.0));
    assert_eq!(scroll.offset(9.0), 60.0);
}

#[test]
fn a_row_out_of_view_is_scrolled_to_and_no_further() {
    let mut scroll = scroll();
    // Already in view: nothing happens.
    scroll.reveal(40.0, 76.0, 0.0, Pace::Reduced);
    assert_eq!(scroll.offset(0.0), 0.0);
    // Below the view: until its bottom shows.
    scroll.reveal(240.0, 276.0, 0.0, Pace::Reduced);
    assert_eq!(scroll.offset(0.0), 76.0);
    // Above it: until its top shows.
    scroll.reveal(20.0, 56.0, 0.0, Pace::Reduced);
    assert_eq!(scroll.offset(0.0), 20.0);
    scroll.reveal(480.0, 520.0, 0.0, Pace::Reduced);
    assert_eq!(scroll.offset(0.0), 300.0);
}

#[test]
fn broken_numbers_do_no_harm() {
    let mut scroll = Scroll::default();
    scroll.set_extent(f32::NAN, f32::INFINITY, 0.0, FULL);
    assert_eq!(scroll.limit(), 0.0);
    scroll.pan(f32::NAN, 0.0);
    assert_eq!(scroll.offset(0.0), 0.0);
    let mut scroll = Scroll::default();
    scroll.pan(40.0, 0.0);
    assert_eq!(scroll.offset(0.0), 0.0);
}
