//! The bubble follows the pointer and the strip, without a jump and back
//! to rest.

use super::*;

const ROW: [PageId; 5] = [
    PageId::Home,
    PageId::Calendar,
    PageId::Media,
    PageId::Tray,
    PageId::Notes,
];
/// Long after the panel opened.
const LATER: f64 = 10.0;
const FRAME: f64 = 1.0 / 120.0;
const STILL: f32 = 0.0;

fn on(pages: &[PageId], page: f32, hovered: Option<usize>) -> Lead<'_> {
    Lead {
        pages,
        strip: Sample {
            value: page,
            velocity: STILL,
        },
        current: page.round() as usize,
        hovered,
    }
}

/// A bubble that has been at rest behind the first page for a while.
fn rested() -> Bubble {
    let mut bubble = Bubble::default();
    let shown = bubble.follow(on(&ROW, 0.0, None), 0.0, Pace::Full);
    assert_eq!((shown.at.value, shown.moving), (0.0, false));
    bubble
}

/// Draws frames with `lead` from `from` until nothing moves. Returns every
/// place the bubble was at, and checks that it never jumped.
fn run(bubble: &mut Bubble, lead: Lead<'_>, from: f64) -> Vec<Sample> {
    let mut path: Vec<Sample> = Vec::new();
    for frame in 0..600 {
        let now = from + f64::from(frame) * FRAME;
        let shown = bubble.follow(lead, now, Pace::Full);
        if let Some(last) = path.last() {
            let furthest = last.velocity.abs().max(shown.at.velocity.abs()) * FRAME as f32;
            let step = (shown.at.value - last.value).abs();
            assert!(step <= furthest * 1.5 + 0.01, "{last:?} to {:?}", shown.at);
        }
        path.push(shown.at);
        if !shown.moving {
            return path;
        }
    }
    panic!("it never came to rest");
}

#[test]
fn it_flows_to_the_pointer_goes_a_little_past_and_settles() {
    let mut bubble = rested();
    let path = run(&mut bubble, on(&ROW, 0.0, Some(3)), LATER);
    assert_eq!(path.first().map(|at| at.value), Some(0.0));
    assert_eq!(path.last().map(|at| at.value), Some(3.0));
    let furthest = path.iter().fold(0.0_f32, |most, at| most.max(at.value));
    assert!(furthest > 3.03 && furthest < 3.3, "{furthest}");
    // And back to the open page once the pointer has left.
    let back = run(&mut bubble, on(&ROW, 0.0, None), LATER + 9.0);
    assert_eq!(back.last().map(|at| at.value), Some(0.0));
}

#[test]
fn another_tab_on_the_way_turns_it_without_a_jump() {
    let mut bubble = rested();
    for frame in 0..12 {
        let now = LATER + f64::from(frame) * FRAME;
        bubble.follow(on(&ROW, 0.0, Some(4)), now, Pace::Full);
    }
    let turned = LATER + 12.0 * FRAME;
    let before = bubble.seen.as_ref().map(|seen| seen.at).unwrap();
    assert!(before.value > 0.3 && before.velocity > 1.0, "{before:?}");
    let path = run(&mut bubble, on(&ROW, 0.0, Some(1)), turned);
    assert!((path[0].value - before.value).abs() < 0.001);
    assert!((path[0].velocity - before.velocity).abs() < 0.01);
    assert_eq!(path.last().map(|at| at.value), Some(1.0));
}

#[test]
fn it_goes_along_with_the_strip_and_stays_in_the_row() {
    let mut bubble = rested();
    for page in [0.25, 0.5, 1.5, 4.0] {
        let shown = bubble.follow(on(&ROW, page, None), LATER, Pace::Full);
        assert_eq!((shown.at.value, shown.moving), (page, false));
    }
    let pulled = bubble.follow(on(&ROW, 4.3, None), LATER, Pace::Full);
    assert_eq!(pulled.at.value, 4.0);
}

#[test]
fn just_after_opening_it_comes_up_under_the_pointer_and_does_not_fly_in() {
    let mut bubble = rested();
    let shown = bubble.follow(on(&ROW, 0.0, Some(4)), 0.1, Pace::Full);
    assert_eq!((shown.at.value, shown.grown), (4.0, 0.0));
    assert!(shown.moving);
    let grown = bubble.follow(on(&ROW, 0.0, Some(4)), 5.0, Pace::Full);
    assert_eq!((grown.grown, grown.moving), (1.0, false));
    // The next tab is close enough to flow to.
    let mut bubble = rested();
    let shown = bubble.follow(on(&ROW, 0.0, Some(1)), 0.1, Pace::Full);
    assert_eq!((shown.at.value, shown.grown), (0.0, 1.0));
}

#[test]
fn without_animations_it_is_there_at_once_and_keeps_its_shape() {
    let mut bubble = rested();
    for (hovered, now) in [(Some(4), 0.1), (Some(1), LATER), (None, LATER)] {
        let shown = bubble.follow(on(&ROW, 0.0, hovered), now, Pace::Reduced);
        assert_eq!(shown.at.value, hovered.unwrap_or(0) as f32);
        assert_eq!((shown.at.velocity, shown.grown), (0.0, 1.0));
        assert!(!shown.moving);
    }
}

#[test]
fn it_stays_with_its_page_when_the_row_changes() {
    let mut bubble = rested();
    bubble.follow(on(&ROW, 1.0, None), LATER, Pace::Full);
    // A page comes before it: it is where its icon is now.
    let more = [
        PageId::Home,
        PageId::Widgets,
        PageId::Calendar,
        PageId::Media,
    ];
    let shown = bubble.follow(on(&more, 2.0, None), LATER, Pace::Full);
    assert_eq!((shown.at.value, shown.moving), (2.0, false));
}

#[test]
fn when_its_page_goes_it_flows_on_from_where_it_was() {
    let mut bubble = rested();
    bubble.follow(on(&ROW, 4.0, None), LATER, Pace::Full);
    // The last of five goes, and with it half a step on each side.
    let shown = bubble.follow(on(&ROW[..4], 0.0, None), LATER, Pace::Full);
    assert!(shown.moving);
    assert_eq!(shown.at.value, 3.0, "no further than the row goes");
    let path = run(&mut bubble, on(&ROW[..4], 0.0, None), LATER + FRAME);
    assert!(path.iter().all(|at| (-0.5..=3.0).contains(&at.value)));
    assert_eq!(path.last().map(|at| at.value), Some(0.0));
}

#[test]
fn it_stretches_along_its_way_and_not_without_end() {
    let tab = Rect::new(0.0, 0.0, 28.0, 28.0);
    let rest = shape(tab, 0.0);
    assert_eq!(rest.size, Size::new(BUBBLE_WIDTH, BUBBLE_HEIGHT));
    let (slow, fast) = (shape(tab, 4.0), shape(tab, -60.0));
    assert!(rest.width() < slow.width() && slow.width() < fast.width());
    assert!(rest.height() > slow.height() && slow.height() > fast.height());
    let wild = shape(tab, 1.0e6);
    assert!(wild.width() <= BUBBLE_WIDTH + BUBBLE_STRETCH);
    assert!(wild.height() >= BUBBLE_HEIGHT - BUBBLE_THIN);
    assert_eq!(wild.center(), tab.center());
}

#[test]
fn it_lies_under_the_tabs_it_is_between() {
    assert_eq!([0, 1, 2].map(|tab| covered(0.0, tab)), [1.0, 0.0, 0.0]);
    assert_eq!([0, 1, 2].map(|tab| covered(1.25, tab)), [0.0, 0.75, 0.25]);
}
