//! The window does what its controls say, and says nothing it may not.

use crate::dev::offscreen::Offscreen;
use crate::hotkeys::Action;
use crate::motion::Pace;
use crate::pages::{Input, Typing};
use crate::settings::appearance::{Bubble, Colours};
use crate::settings::pages::Page;
use crate::settings::shortcut::Modifiers;
use crate::settings_window::scenes::stage::Stage;
use crate::settings_window::{Section, SettingsEffect};
use crate::strings::Lang;
use crate::ui::interaction::is_stop;
use crate::ui::{Id, Key, Role};

struct Window {
    offscreen: Offscreen,
    stage: Stage,
}

impl Window {
    fn open(section: Section) -> Self {
        let offscreen = Offscreen::new().unwrap();
        let mut stage = Stage::new(Lang::Nl).unwrap();
        stage.screen.show(section);
        let mut window = Self { offscreen, stage };
        window.draw();
        window
    }

    fn draw(&mut self) {
        self.stage.frame(&self.offscreen, 1.0, false).unwrap();
    }

    fn click(&mut self, id: Id) -> Vec<SettingsEffect> {
        self.stage
            .screen
            .scroll_to(id, self.stage.now, Pace::Reduced);
        self.stage.now += 1.0;
        self.draw();
        let out = self.stage.click(id);
        self.draw();
        out
    }

    fn key(&mut self, key: Key) -> Vec<SettingsEffect> {
        let out = self.stage.press(key);
        self.draw();
        out
    }

    fn typed(&mut self, field: Id, text: &str) {
        self.click(field);
        self.stage.act(Input::Text(Typing::Pasted(text.to_owned())));
        self.draw();
    }

    fn shows(&self, words: &str) -> bool {
        let frame = self.stage.screen.kit().frame();
        frame.elements().iter().any(|element| {
            frame.name(element).contains(words) || frame.detail(element).contains(words)
        })
    }
}

const SIDE: Id = Id::new("settings.side");

#[test]
fn the_list_on_the_left_changes_the_section() {
    let mut window = Window::open(Section::General);
    for (n, section) in Section::ALL.into_iter().enumerate() {
        assert_eq!(window.click(SIDE.item(n as u64)), []);
        assert_eq!(window.stage.screen.section(), section);
    }
}

#[test]
fn a_switch_asks_for_what_it_says_and_keeps_nothing_itself() {
    let mut window = Window::open(Section::General);
    let start = Id::new("settings.start");
    let asked = window.click(start);
    assert_eq!(asked, [SettingsEffect::StartWithWindows(true)]);
    // It failed: the world did not change, so neither did the switch.
    assert_eq!(
        window.click(start),
        [SettingsEffect::StartWithWindows(true)]
    );
}

#[test]
fn a_choice_changes_the_setting_at_once() {
    let mut window = Window::open(Section::Appearance);
    // Two choices: automatic and solid.
    let out = window.click(Id::new("settings.surface").item(1));
    assert!(matches!(out[..], [SettingsEffect::Change(_)]));
    let surface = window.stage.model.settings.appearance.surface;
    assert_eq!(surface.code(), "solid");
}

#[test]
fn a_page_to_open_on_can_be_picked_once_the_last_one_is_not_remembered() {
    let mut window = Window::open(Section::Pages);
    let first = Id::new("settings.page.first").child("notes");
    let has = |window: &Window| {
        let frame = window.stage.screen.kit().frame();
        frame.elements().iter().any(|element| element.id == first)
    };
    assert!(!has(&window));
    window.click(Id::new("settings.page.remember"));
    assert!(!window.stage.model.settings.pages.remember);
    assert!(has(&window));
}

#[test]
fn the_colours_are_automatic_light_or_dark() {
    let mut window = Window::open(Section::Appearance);
    for (index, colours) in Colours::ALL.iter().enumerate().rev() {
        let out = window.click(Id::new("settings.colours").item(index as u64));
        assert!(
            matches!(out[..], [SettingsEffect::Change(_)]),
            "{colours:?}"
        );
        assert_eq!(window.stage.model.settings.appearance.colours, *colours);
    }
}

#[test]
fn every_dot_gives_the_bubble_its_own_colour() {
    let mut window = Window::open(Section::Appearance);
    for (index, bubble) in Bubble::ALL.iter().enumerate().rev() {
        let dot = Id::new("settings.bubble").item(index as u64);
        let out = window.click(dot);
        assert!(matches!(out[..], [SettingsEffect::Change(_)]), "{bubble:?}");
        assert_eq!(window.stage.model.settings.appearance.bubble, *bubble);
    }
}

#[test]
fn a_shortcut_is_recorded_from_the_keys_pressed() {
    let mut window = Window::open(Section::General);
    let record = Id::new("settings.shortcut.record").item(0);
    window.click(record);
    assert!(window.stage.screen.is_recording());
    let none = Modifiers {
        ctrl: false,
        alt: false,
        shift: false,
        win: false,
    };
    let model = window.stage.model.clone();
    let letter = |window: &mut Window, key, modifiers| {
        window.stage.screen.record_key(key, modifiers, &model)
    };
    // A letter alone is not a shortcut, and says why.
    assert_eq!(letter(&mut window, u16::from(b'K'), none), []);
    assert!(window.stage.screen.is_recording());
    let held = Modifiers {
        ctrl: true,
        alt: true,
        ..none
    };
    // The one the clipboard has is refused.
    assert_eq!(letter(&mut window, u16::from(b'V'), held), []);
    let out = letter(&mut window, u16::from(b'K'), held);
    assert!(matches!(
        out[..],
        [SettingsEffect::Shortcut(Action::Toggle, _)]
    ));
    assert!(!window.stage.screen.is_recording());
}

#[test]
fn escape_leaves_recording_without_a_change() {
    let mut window = Window::open(Section::General);
    window.click(Id::new("settings.shortcut.record").item(1));
    let model = window.stage.model.clone();
    let out = window
        .stage
        .screen
        .record_key(0x1B, Modifiers::default(), &model);
    assert_eq!(out, []);
    assert!(!window.stage.screen.is_recording());
}

#[test]
fn a_calendar_link_goes_in_and_never_shows_again() {
    let mut window = Window::open(Section::Calendar);
    let link = Id::new("settings.field.link");
    window.typed(link, "webcal://example.com/secret-token.ics");
    let out = window.click(Id::new("settings.calendar.add"));
    let [SettingsEffect::AddCalendar { link: sent, .. }] = &out[..] else {
        panic!("{out:?}");
    };
    assert!(sent.expose().starts_with("https://"));
    assert!(!format!("{out:?}").contains("secret"));
    window.stage.screen.calendar_added();
    window.draw();
    assert!(!window.shows("secret"));
}

#[test]
fn a_link_that_is_not_https_is_refused_in_one_sentence() {
    let mut window = Window::open(Section::Calendar);
    window.typed(Id::new("settings.field.link"), "http://example.com/a.ics");
    assert_eq!(window.key(Key::Enter), []);
    assert!(window.shows("geen https-link"));
}

#[test]
fn a_calendar_is_removed_after_a_second_click() {
    let mut window = Window::open(Section::Calendar);
    let remove = Id::new("settings.calendar.remove").item(1);
    assert_eq!(window.click(remove), []);
    let out = window.click(Id::new("settings.calendar.sure").item(1));
    assert_eq!(out, [SettingsEffect::RemoveCalendar(1)]);
}

#[test]
fn clearing_asks_first_and_escape_takes_it_back() {
    let mut window = Window::open(Section::Privacy);
    let clipboard = Id::new("settings.privacy.clipboard");
    let sure = Id::new("settings.privacy.sure");
    assert_eq!(window.click(clipboard), []);
    assert_eq!(window.click(sure), [SettingsEffect::ClearClipboard]);
    assert_eq!(window.click(clipboard), []);
    assert_eq!(window.key(Key::Escape), []);
    assert!(window.stage.centre(sure).is_none());
    assert_eq!(window.key(Key::Escape), [SettingsEffect::Close]);
}

#[test]
fn a_page_moves_by_its_arrows_and_by_dragging_its_handle() {
    let mut window = Window::open(Section::Pages);
    let first = |window: &Window| window.stage.model.settings.pages.order.pages()[0];
    let calendar = Page::Calendar.code();
    window.click(Id::new("settings.page.up").child(calendar));
    assert_eq!(first(&window), Page::Calendar);
    let handle = Id::new("settings.page.handle");
    let from = window.stage.centre(handle.child("media")).unwrap();
    let to = window.stage.centre(handle.child(calendar)).unwrap();
    window.stage.act(Input::Down {
        at: from,
        shift: false,
        ctrl: false,
    });
    let above = crate::geometry::Point::new(to.x, to.y - 2.0);
    window.stage.act(Input::Move(above));
    window.draw();
    window.stage.act(Input::Up(above));
    assert_eq!(first(&window), Page::Media);
}

#[test]
fn the_keyboard_reaches_and_uses_every_control() {
    for section in Section::ALL {
        let mut window = Window::open(section);
        let mut seen = Vec::new();
        for _ in 0..200 {
            window.key(Key::Tab);
            let focused = window.stage.screen.kit().interaction().focused();
            seen.extend(focused);
        }
        let frame = window.stage.screen.kit().frame();
        for element in frame.elements() {
            if is_stop(frame, element) && element.role != Role::ListItem {
                assert!(
                    seen.contains(&element.id),
                    "{section:?}: {}",
                    frame.name(element)
                );
            }
        }
    }
}

#[test]
fn the_first_run_switches_nothing_on_by_itself_and_shows_once() {
    let mut window = Window::open(Section::General);
    window.stage.screen.begin_first_run();
    window.draw();
    let next = Id::new("first.next");
    assert_eq!(window.click(next), []);
    assert_eq!(window.click(Id::new("first.skip")), []);
    let out = window.click(next);
    assert!(matches!(
        out[..],
        [SettingsEffect::Change(_), SettingsEffect::Close]
    ));
    assert!(window.stage.model.settings.general.first_run_done);
    assert!(!window.stage.model.starts_with_windows);
    assert!(!window.stage.screen.in_first_run());
}

#[test]
fn a_first_run_that_is_closed_counts_as_seen() {
    let mut window = Window::open(Section::General);
    window.stage.screen.begin_first_run();
    window.draw();
    let out = window.key(Key::Escape);
    assert!(matches!(
        out[..],
        [SettingsEffect::Change(_), SettingsEffect::Close]
    ));
}

#[test]
fn a_tool_that_is_not_there_cannot_be_linked() {
    let mut window = Window::open(Section::Ai);
    let tool = Id::new("settings.ai.tool");
    assert_eq!(window.click(tool.child("codex")), []);
    let out = window.click(tool.child("claude-code"));
    assert!(matches!(out[..], [SettingsEffect::Unlink(_)]));
}
