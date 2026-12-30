//! Looks a frame over for what gets in the way of someone who uses the
//! panel through a screen reader, the keyboard or an unsteady pointer.
//!
//! For tests: a page draws itself and asserts that nothing was found.
//!
//! Contrast is not looked at, because a frame records no colours. All text
//! takes its colours from the palette, whose own tests hold every pair of
//! text and ground to 4.5 to 1.

use super::tree::words;
use crate::geometry::{Point, Rect};
use crate::theme::accessibility::{EDGE_SLACK, TARGET_MIN};
use crate::ui::interaction::is_stop;
use crate::ui::{Element, Frame, Id, Role};

/// What is wrong with an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// It can be used or holds other elements, and is not called
    /// anything: give it a name, or a tooltip when it only shows an icon.
    Unnamed,
    /// An element before it has the same id, so the keyboard, the pointer
    /// and a screen reader take one for the other. Words that go by
    /// themselves may stand twice: nothing is done to them.
    Twin,
    /// It shows outside the element it is part of, or that element was
    /// not drawn before it.
    Outside,
    /// It is smaller than a target may be, and something else that can
    /// be used is so close that it is easily hit instead.
    Small,
    /// The Tab key goes back up or to the left to get to it.
    Backwards,
}

/// Something to put right in a page. It says where, and not what the
/// element is called: names can be private.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finding {
    pub problem: Problem,
    pub id: Id,
    pub role: Role,
    pub rect: Rect,
}

/// Everything that is wrong with `frame`, in the order it was drawn.
pub fn audit(frame: &Frame) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut last_stop = None;
    for (at, element) in frame.elements().iter().enumerate() {
        let before = &frame.elements()[..at];
        let mut check = |problem: Problem, wrong: bool| {
            if wrong {
                found.push(Finding {
                    problem,
                    id: element.id,
                    role: element.role,
                    rect: element.rect,
                });
            }
        };
        check(Problem::Unnamed, is_unnamed(frame, element));
        check(Problem::Twin, has_twin(before, element));
        check(Problem::Outside, is_outside(before, element));
        check(Problem::Small, is_small(frame, at, element));
        // What is scrolled out of view comes into view on the way to it.
        if is_stop(frame, element) && !element.visible.is_empty() {
            let back = last_stop.is_some_and(|last| goes_back(&last, &element.visible));
            check(Problem::Backwards, back);
            last_stop = Some(element.visible);
        }
    }
    found
}

fn is_unnamed(frame: &Frame, element: &Element) -> bool {
    let owes_name = element.role.is_interactive()
        || matches!(
            element.role,
            Role::TabList | Role::List | Role::Grid | Role::ScrollArea | Role::Progress
        );
    owes_name && words(frame, element).0.is_empty()
}

fn has_twin(before: &[Element], element: &Element) -> bool {
    let is_words = |element: &Element| matches!(element.role, Role::Text | Role::Header);
    before
        .iter()
        .any(|twin| twin.id == element.id && !(is_words(twin) && is_words(element)))
}

fn is_outside(before: &[Element], element: &Element) -> bool {
    let Some(parent) = element.parent else {
        return false;
    };
    let mut before = before.iter().rev();
    match before.find(|other| other.id == parent) {
        Some(parent) => !holds(&parent.visible, &element.visible),
        None => true,
    }
}

/// Whether `inner` lies in `outer`, or shows nothing at all.
fn holds(outer: &Rect, inner: &Rect) -> bool {
    let room = outer.grown(EDGE_SLACK);
    inner.is_empty()
        || (inner.left() >= room.left()
            && inner.top() >= room.top()
            && inner.right() <= room.right()
            && inner.bottom() <= room.bottom())
}

/// Whether an element is too small to be hit with ease. As in WCAG 2.2,
/// it is not when a circle of the smallest size around its middle touches
/// nothing else that can be used, nor the circle around something else
/// that is small.
fn is_small(frame: &Frame, at: usize, element: &Element) -> bool {
    if !element.role.is_interactive() || is_large(&element.rect) {
        return false;
    }
    let middle = element.rect.center();
    let crowds = |other: &Element| {
        let apart = distance(middle, other.rect.center());
        distance(middle, nearest(&other.rect, middle)) < TARGET_MIN / 2.0
            || (!is_large(&other.rect) && apart < TARGET_MIN)
    };
    let others = frame.elements().iter().enumerate();
    others
        .filter(|(index, other)| *index != at && other.role.is_interactive())
        .any(|(_, other)| crowds(other))
}

fn is_large(rect: &Rect) -> bool {
    rect.width().min(rect.height()) >= TARGET_MIN - EDGE_SLACK
}

/// The point of `rect` that is nearest to `point`.
fn nearest(rect: &Rect, point: Point) -> Point {
    Point::new(
        point.x.max(rect.left()).min(rect.right()),
        point.y.max(rect.top()).min(rect.bottom()),
    )
}

fn distance(a: Point, b: Point) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Whether going from `from` to `to` goes against the way people read. A
/// next column starts higher, which is fine: it lies to the right.
fn goes_back(from: &Rect, to: &Rect) -> bool {
    let above = to.bottom() <= from.top() + EDGE_SLACK;
    let right = to.left() >= from.right() - EDGE_SLACK;
    let left = to.right() <= from.left() + EDGE_SLACK;
    let shared = from.bottom().min(to.bottom()) - from.top().max(to.top());
    let same_line = shared > from.height().min(to.height()) / 2.0;
    (above && !right) || (same_line && left)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accessibility::testing::page;

    const A: Id = Id::new("a");
    const B: Id = Id::new("b");
    const C: Id = Id::new("c");
    const OUTER: Id = Id::new("outer");

    /// The problems of a frame, each with the element that has it.
    fn problems(add: impl FnOnce(&mut Frame)) -> Vec<(Problem, Id)> {
        let mut frame = Frame::default();
        add(&mut frame);
        let found = audit(&frame);
        found
            .iter()
            .map(|finding| (finding.problem, finding.id))
            .collect()
    }

    fn button(frame: &mut Frame, id: Id, rect: Rect) {
        frame.add(id, Role::Button, rect).name("Knop");
    }

    fn square(x: f32, y: f32, side: f32) -> Rect {
        Rect::new(x, y, side, side)
    }

    #[test]
    fn a_page_that_is_in_order_has_no_findings() {
        assert_eq!(audit(&page()), []);
        assert_eq!(audit(&Frame::default()), []);
    }

    #[test]
    fn what_is_used_or_holds_something_needs_a_name() {
        for (role, owes_name) in [
            (Role::Button, true),
            (Role::ListItem, true),
            (Role::TextField, true),
            (Role::TabList, true),
            (Role::ScrollArea, true),
            (Role::Progress, true),
            (Role::Image, false),
            (Role::Text, false),
            (Role::Group, false),
        ] {
            let found = problems(|frame| {
                frame.add(A, role, square(0.0, 0.0, 30.0)).name(" ");
            });
            let wanted: &[_] = if owes_name {
                &[(Problem::Unnamed, A)]
            } else {
                &[]
            };
            assert_eq!(found, wanted, "{role:?}");
            // A tooltip names an icon.
            let found = problems(|frame| {
                frame.add(A, role, square(0.0, 0.0, 30.0)).detail("Weg");
            });
            assert_eq!(found, [], "{role:?}");
        }
    }

    #[test]
    fn an_id_is_used_once() {
        let found = problems(|frame| {
            button(frame, A, square(0.0, 0.0, 30.0));
            button(frame, B, square(40.0, 0.0, 30.0));
            button(frame, A, square(80.0, 0.0, 30.0));
        });
        assert_eq!(found, [(Problem::Twin, A)]);
        let words = |role| {
            problems(|frame| {
                frame.add(A, role, square(0.0, 0.0, 30.0)).name("12:00");
                let again = square(40.0, 0.0, 30.0);
                frame.add(A, Role::Text, again).name("12:00");
            })
        };
        assert_eq!(words(Role::Text), []);
        assert_eq!(words(Role::Header), []);
        assert_eq!(words(Role::Button), [(Problem::Twin, A)]);
    }

    #[test]
    fn a_part_lies_in_what_it_is_part_of() {
        let within = |rect: Rect| {
            problems(|frame| {
                frame.add(OUTER, Role::Group, square(10.0, 10.0, 100.0));
                frame.open(OUTER);
                button(frame, A, rect);
            })
        };
        assert_eq!(within(square(10.0, 10.0, 30.0)), []);
        // Half a pixel over the edge is rounding.
        assert_eq!(within(square(9.6, 80.4, 30.0)), []);
        let outside = [(Problem::Outside, A)];
        assert_eq!(within(square(8.0, 10.0, 30.0)), outside);
        assert_eq!(within(square(90.0, 90.0, 30.0)), outside);
        // What a scroll area cuts off shows nowhere, so not outside it.
        let cut = problems(|frame| {
            frame.add(OUTER, Role::Group, square(10.0, 10.0, 100.0));
            frame.open(OUTER);
            frame.clip(square(10.0, 10.0, 100.0));
            button(frame, A, square(10.0, 95.0, 30.0));
            button(frame, B, square(10.0, 300.0, 30.0));
        });
        assert_eq!(cut, []);
    }

    #[test]
    fn a_part_of_something_that_was_not_drawn_is_found() {
        let found = problems(|frame| {
            frame.open(OUTER);
            button(frame, A, square(0.0, 0.0, 30.0));
        });
        assert_eq!(found, [(Problem::Outside, A)]);
    }

    #[test]
    fn a_small_target_needs_room_around_it() {
        let beside = |gap: f32, side: f32| {
            problems(|frame| {
                button(frame, A, square(0.0, 0.0, 16.0));
                button(frame, B, square(16.0 + gap, 0.0, side));
            })
        };
        // Alone or far from others it can be as small as it is.
        assert_eq!(beside(200.0, 16.0), []);
        assert_eq!(beside(8.0, 16.0), []);
        assert_eq!(beside(4.0, 40.0), []);
        let (a, b) = ((Problem::Small, A), (Problem::Small, B));
        assert_eq!(beside(7.0, 16.0), [a, b]);
        assert_eq!(beside(3.0, 40.0), [a]);
        // Two that are large enough may touch.
        let large = problems(|frame| {
            button(frame, A, square(0.0, 0.0, TARGET_MIN));
            button(frame, B, square(TARGET_MIN, 0.0, TARGET_MIN));
        });
        assert_eq!(large, []);
    }

    #[test]
    fn a_small_target_on_top_of_another_is_found() {
        let found = problems(|frame| {
            let row = Rect::new(0.0, 0.0, 200.0, 40.0);
            frame.add(A, Role::ListItem, row).name("Rij");
            button(frame, B, square(170.0, 10.0, 20.0));
        });
        assert_eq!(found, [(Problem::Small, B)]);
    }

    #[test]
    fn the_tab_key_goes_down_and_to_the_right() {
        let order = |places: [(f32, f32); 3]| {
            problems(|frame| {
                for (id, (x, y)) in [A, B, C].into_iter().zip(places) {
                    button(frame, id, square(x, y, 30.0));
                }
            })
        };
        assert_eq!(order([(0.0, 0.0), (40.0, 0.0), (0.0, 40.0)]), []);
        // A second column starts at the top again.
        assert_eq!(order([(0.0, 0.0), (0.0, 40.0), (40.0, 0.0)]), []);
        // Almost on one line is on one line.
        assert_eq!(order([(0.0, 6.0), (40.0, 0.0), (80.0, 4.0)]), []);
        let back = |id| [(Problem::Backwards, id)];
        assert_eq!(order([(40.0, 0.0), (0.0, 4.0), (0.0, 40.0)]), back(B));
        assert_eq!(order([(0.0, 0.0), (0.0, 80.0), (0.0, 40.0)]), back(C));
    }

    #[test]
    fn what_the_tab_key_skips_has_no_place_in_its_order() {
        let found = problems(|frame| {
            button(frame, A, square(40.0, 40.0, 30.0));
            frame
                .add(B, Role::Button, square(0.0, 0.0, 30.0))
                .name("Uit")
                .disabled(true);
            let caption = square(0.0, 0.0, 30.0);
            frame.add(C, Role::Text, caption).name("Titel");
        });
        assert_eq!(found, []);
    }

    #[test]
    fn a_finding_does_not_print_what_the_element_is_called() {
        let mut frame = Frame::default();
        for _ in 0..2 {
            frame
                .add(A, Role::Button, square(0.0, 0.0, 30.0))
                .name("geheim");
        }
        let found = audit(&frame);
        assert!(!found.is_empty());
        assert!(!format!("{found:?}").contains("geheim"));
    }
}
