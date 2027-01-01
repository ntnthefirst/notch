//! What every page has to pass, whatever it shows: nothing outside its
//! room, nothing over anything else, a name on every control and nothing
//! the [`audit`] finds, at every display scale and text size and in both
//! languages.
//!
//! The review reads the list of elements the frame records, so whatever a
//! page draws by itself counts only when it records it.

use super::bench::{Bench, PANEL};
use super::{World, shelf};
use crate::accessibility::audit;
use crate::dev::offscreen::Offscreen;
use crate::geometry::Rect;
use crate::pages::badge;
use crate::pages::layout::page_area;
use crate::pages::page::group_id;
use crate::pages::shared::ARTWORK;
use crate::pages::{Host, Input, PageId, title};
use crate::strings::Lang;
use crate::theme::kit::CHIP;
use crate::ui::{Element, Frame, Id, Role};

/// A state of a page: what a failure calls it, and how the world is.
pub type State = (&'static str, fn(Lang) -> World);

const SCALES: [f32; 3] = [1.0, 1.5, 2.0];
/// The text sizes: as designed, a common larger one, the largest.
pub const TEXTS: [f32; 3] = [1.0, 1.5, 2.25];

/// Elements may share this much without a remark: they snap to pixels.
const SLACK: f32 = 1.0;

/// Draws `page` in each of `states` at every scale and text size and in
/// both languages, and checks each frame.
pub fn review(page: PageId, states: &[State]) {
    review_after(page, states, &[]);
}

/// The same for what a page shows after each of `clicks` in turn: a form
/// or a list it opens itself.
pub fn review_after(page: PageId, states: &[State], clicks: &[Id]) {
    let offscreen = Offscreen::new().unwrap();
    for (state, world) in states {
        for lang in Lang::ALL {
            for text in TEXTS {
                for scale in SCALES {
                    let host = Host::with_pages(&shelf()).unwrap();
                    host.set_text_scale(text);
                    let mut bench = Bench::with_host(&offscreen, world(lang), host, scale);
                    bench.host.open(Some(page));
                    bench.settle();
                    for click in clicks {
                        bench.click(*click);
                        // The pointer moves off, so no tooltip stays.
                        bench.act(Input::Leave);
                        bench.settle();
                    }
                    let at = format!("{state}, {lang:?}, text {text}, scale {scale}");
                    check(&bench, page, lang, &at);
                }
            }
        }
    }
}

/// Checks the last frame of `bench`, which shows `page`.
pub fn check(bench: &Bench<'_>, page: PageId, lang: Lang, at: &str) {
    let frame = bench.host.kit().frame();
    let mut found = faults(frame, page_area(PANEL), page, lang);
    found.extend(audit(frame).iter().map(|finding| format!("{finding:?}")));
    assert!(found.is_empty(), "{at}:\n{}", found.join("\n"));
}

/// Everything wrong with the page `page` in `frame`, which has `area`.
fn faults(frame: &Frame, area: Rect, page: PageId, lang: Lang) -> Vec<String> {
    let called = |element: &Element| format!("{:?} \"{}\"", element.role, frame.name(element));
    let mut found = Vec::new();
    let name = title(page).get(lang);
    let own: Vec<&Element> = frame
        .elements()
        .iter()
        .filter(|element| is_part_of_page(frame, element))
        .collect();
    if own.is_empty() {
        found.push(format!("nothing on {name}"));
    }
    for (index, element) in own.iter().enumerate() {
        // Longer content is cut off by the scroll area it is in.
        let shows = if is_scrolled(frame, element) {
            element.visible
        } else {
            element.rect
        };
        if !holds(&area, &shows) {
            found.push(format!("{} sticks out: {shows:?}", called(element)));
        }
        if needs_name(element.role) && frame.name(element).trim().is_empty() {
            found.push(format!("{} has no name: {shows:?}", called(element)));
        }
        let smallest = element.rect.width().min(element.rect.height());
        if element.is_usable() && smallest < CHIP - SLACK {
            found.push(format!("{} is hard to hit: {shows:?}", called(element)));
        }
        for other in &own[index + 1..] {
            if !may_share(element, other) && overlap(element, other) {
                let (one, two) = (called(element), called(other));
                found.push(format!(
                    "{one} {:?} lies under {two} {:?}",
                    element.rect, other.rect
                ));
            }
        }
    }
    found
}

/// Whether `element` was drawn by the page: it is inside the group the
/// host puts around it, which the switcher is not.
fn is_part_of_page(frame: &Frame, element: &Element) -> bool {
    let is_page = |id| PageId::ALL.iter().any(|page| id == group_id(*page));
    ancestors(frame, element).any(|ancestor| is_page(ancestor.id))
}

fn is_scrolled(frame: &Frame, element: &Element) -> bool {
    ancestors(frame, element).any(|ancestor| ancestor.role == Role::ScrollArea)
}

fn ancestors<'a>(frame: &'a Frame, element: &Element) -> impl Iterator<Item = &'a Element> {
    let first = element.parent.and_then(|id| frame.get(id));
    std::iter::successors(first, |inner| inner.parent.and_then(|id| frame.get(id)))
}

fn needs_name(role: Role) -> bool {
    role.is_interactive() || matches!(role, Role::Image | Role::Progress | Role::Status)
}

/// Holds other elements, and says nothing about what lies over what.
fn is_container(role: Role) -> bool {
    matches!(
        role,
        Role::Group | Role::List | Role::Grid | Role::TabList | Role::ScrollArea
    )
}

/// Whether the later of the two may lie on the earlier: a control on the
/// row it belongs to, the tile of an app on the picture it plays, the ring
/// and the button of a status, the figure inside its own ring.
fn may_share(under: &Element, over: &Element) -> bool {
    is_container(under.role)
        || is_container(over.role)
        || (under.role == Role::Image && over.role == Role::Image)
        || (under.role == Role::Image && over.id == badge::id(ARTWORK.element()))
        || (matches!(under.role, Role::ListItem | Role::Status) && holds(&under.rect, &over.rect))
        || is_figure_in_ring(under, over)
}

/// Whether `over` is words in the middle of the round `under`. A bar is not
/// round: words on that are on top of it.
fn is_figure_in_ring(under: &Element, over: &Element) -> bool {
    let round = (under.rect.width() - under.rect.height()).abs() <= SLACK;
    under.role == Role::Progress
        && over.role == Role::Text
        && round
        && holds(&under.rect, &over.rect)
}

/// Whether `inner` lies inside `outer`, but for the snapping to pixels.
fn holds(outer: &Rect, inner: &Rect) -> bool {
    let room = outer.grown(SLACK);
    inner.is_empty()
        || (inner.left() >= room.left()
            && inner.top() >= room.top()
            && inner.right() <= room.right()
            && inner.bottom() <= room.bottom())
}

fn overlap(one: &Element, other: &Element) -> bool {
    let shared = one.visible.intersection(&other.visible);
    shared.width() > SLACK && shared.height() > SLACK
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0.0, 0.0, 200.0, 100.0);
    const PAGE: PageId = PageId::Notes;

    /// The faults of a page that recorded `elements`, by role, rectangle
    /// and name.
    fn of(elements: &[(Role, Rect, &str)]) -> Vec<String> {
        let mut frame = Frame::default();
        frame.add(group_id(PAGE), Role::Group, AREA);
        frame.open(group_id(PAGE));
        for (index, (role, rect, name)) in elements.iter().enumerate() {
            frame
                .add(Id::new("part").item(index as u64), *role, *rect)
                .name(name);
        }
        frame.close();
        faults(&frame, AREA, PAGE, Lang::Nl)
    }

    const LEFT: Rect = Rect::new(0.0, 0.0, 90.0, 30.0);
    const RIGHT: Rect = Rect::new(100.0, 0.0, 90.0, 30.0);

    #[test]
    fn a_page_in_order_has_no_faults() {
        let found = of(&[(Role::Button, LEFT, "Klaar"), (Role::Text, RIGHT, "")]);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn every_kind_of_fault_is_found() {
        let outside = Rect::new(150.0, 0.0, 90.0, 30.0);
        let over = Rect::new(50.0, 10.0, 90.0, 30.0);
        let tiny = Rect::new(0.0, 0.0, 12.0, 30.0);
        assert_eq!(of(&[]).len(), 1);
        assert_eq!(of(&[(Role::Text, outside, "a")]).len(), 1);
        assert_eq!(of(&[(Role::Button, LEFT, " ")]).len(), 1);
        assert_eq!(of(&[(Role::Button, tiny, "a")]).len(), 1);
        let covered = [(Role::Text, LEFT, "a"), (Role::Text, over, "b")];
        assert_eq!(of(&covered).len(), 1);
    }

    #[test]
    fn a_figure_may_stand_in_its_ring_and_not_on_a_bar() {
        let ring = Rect::new(0.0, 0.0, 90.0, 90.0);
        let figure = Rect::new(20.0, 10.0, 50.0, 16.0);
        let in_a_ring = [(Role::Progress, ring, "a"), (Role::Text, figure, "b")];
        assert!(of(&in_a_ring).is_empty());
        let on_a_bar = [(Role::Progress, LEFT, "a"), (Role::Text, figure, "b")];
        assert_eq!(of(&on_a_bar).len(), 1);
    }

    #[test]
    fn a_control_may_lie_on_the_row_it_belongs_to() {
        let control = Rect::new(60.0, 2.0, 28.0, 26.0);
        let on_a_row = [(Role::ListItem, LEFT, "a"), (Role::Button, control, "b")];
        assert!(of(&on_a_row).is_empty());
        let on_a_text = [(Role::Text, LEFT, "a"), (Role::Button, control, "b")];
        assert_eq!(of(&on_a_text).len(), 1);
    }
}
