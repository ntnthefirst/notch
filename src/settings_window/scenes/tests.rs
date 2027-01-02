//! Every section and first-run screen passes what the pages pass, and the
//! window does what its controls say.

use super::accounts::Accounts;
use super::stage::{Look, Stage};
use super::updates::Updates;
use crate::accessibility::audit;
use crate::dev::offscreen::Offscreen;
use crate::geometry::Rect;
use crate::settings_window::{STEPS, Section};
use crate::strings::Lang;
use crate::theme::kit::CHIP;
use crate::theme::settings_window::{DEFAULT_SIZE, MIN_SIZE};
use crate::ui::{Element, Frame, Role};

mod actions;

const SCALES: [f32; 3] = [1.0, 1.5, 2.0];
const TEXTS: [f32; 3] = [1.0, 1.5, 2.25];
/// Elements may share this much without a remark: they snap to pixels.
const SLACK: f32 = 1.0;

fn looks() -> Vec<(String, Look)> {
    let mut looks = Vec::new();
    for section in Section::ALL {
        let look = Look::of(section);
        looks.push((format!("{section:?}"), look));
        looks.push((format!("{section:?}, long"), look.long()));
    }
    let calendar = Look::of(Section::Calendar);
    looks.push(("editing".to_owned(), calendar.editing()));
    looks.push(("removing".to_owned(), calendar.removing()));
    for accounts in [
        Accounts::Listed,
        Accounts::Joining,
        Accounts::Google,
        Accounts::Renewing,
    ] {
        looks.push((format!("{accounts:?}"), calendar.accounts(accounts)));
    }
    for updates in Updates::ALL {
        let about = Look::of(Section::About);
        looks.push((format!("{updates:?}"), about.updates(updates)));
    }
    looks.push(("no calendars".to_owned(), calendar.bare()));
    let home = Look::of(Section::Home);
    looks.push(("fixed home".to_owned(), home.fixed()));
    let privacy = Look::of(Section::Privacy);
    looks.push(("sure".to_owned(), privacy.clearing()));
    let general = Look::of(Section::General);
    looks.push(("troubled".to_owned(), general.troubled()));
    looks.push(("maximised".to_owned(), general.maximized().inactive()));
    for step in 0..STEPS {
        looks.push((format!("first run {step}"), Look::first_run(step)));
    }
    looks
}

fn is_scrolled(frame: &Frame, element: &Element) -> bool {
    let first = element.parent.and_then(|id| frame.get(id));
    std::iter::successors(first, |inner| inner.parent.and_then(|id| frame.get(id)))
        .any(|ancestor| ancestor.role == Role::ScrollArea)
}

fn holds(outer: &Rect, inner: &Rect) -> bool {
    let room = outer.grown(SLACK);
    inner.is_empty()
        || (inner.left() >= room.left()
            && inner.top() >= room.top()
            && inner.right() <= room.right()
            && inner.bottom() <= room.bottom())
}

fn may_share(under: &Element, over: &Element) -> bool {
    let container = |role| {
        matches!(
            role,
            Role::Group | Role::List | Role::TabList | Role::ScrollArea
        )
    };
    container(under.role)
        || container(over.role)
        || (under.role == Role::ListItem && holds(&under.rect, &over.rect))
}

/// Everything wrong with a frame of a window of `window`.
fn faults(frame: &Frame, window: Rect) -> Vec<String> {
    let called = |element: &Element| format!("{:?} \"{}\"", element.role, frame.name(element));
    let mut found: Vec<String> = audit(frame)
        .iter()
        .map(|finding| format!("{finding:?}"))
        .collect();
    let elements = frame.elements();
    for (index, element) in elements.iter().enumerate() {
        let shows = if is_scrolled(frame, element) {
            element.visible
        } else {
            element.rect
        };
        if !holds(&window, &shows) {
            found.push(format!("{} sticks out: {shows:?}", called(element)));
        }
        let smallest = element.rect.width().min(element.rect.height());
        if element.is_usable() && smallest < CHIP - SLACK {
            // The kit's switch is lower; its row of air makes it easy to hit.
            if element.role != Role::Switch {
                found.push(format!("{} is hard to hit: {shows:?}", called(element)));
            }
        }
        for other in &elements[index + 1..] {
            let shared = element.visible.intersection(&other.visible);
            let overlaps = shared.width() > SLACK && shared.height() > SLACK;
            if overlaps && !may_share(element, other) {
                found.push(format!(
                    "{} {:?} lies under {} {:?}",
                    called(element),
                    element.rect,
                    called(other),
                    other.rect
                ));
            }
        }
    }
    found
}

fn review(lang: Lang) {
    let offscreen = Offscreen::new().unwrap();
    for (name, look) in looks() {
        for text in TEXTS {
            for scale in SCALES {
                for small in [false, true] {
                    let mut stage = Stage::for_look(look.text(text), lang).unwrap();
                    stage.frame(&offscreen, scale, small).unwrap();
                    let size = if small { MIN_SIZE } else { DEFAULT_SIZE };
                    let window = Rect::new(0.0, 0.0, size.width, size.height);
                    let found = faults(stage.screen.kit().frame(), window);
                    assert!(
                        found.is_empty(),
                        "{name}, {lang:?}, text {text}, scale {scale}, small {small}:\n{}",
                        found.join("\n")
                    );
                }
            }
        }
    }
}

#[test]
fn every_dutch_screen_is_in_order() {
    review(Lang::Nl);
}

#[test]
fn every_english_screen_is_in_order() {
    review(Lang::En);
}
