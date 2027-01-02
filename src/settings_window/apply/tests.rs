//! Every request against fakes, in a folder of its own.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::ai::Tool;
use crate::ai::connection::Share;
use crate::autostart::fake::FakeRunKey;
use crate::calendar::store::StoreError;
use crate::explorer_menu::fake::FakeClasses;
use crate::pages::ai::{AiEffect, Change, LinkState, ToolLink};
use crate::platform::protect::SecretLink;
use crate::settings_window::CalendarEntry;
use crate::smart::counters::AppUsage;
use crate::storage::testing::TestDir;
use crate::strings::Text;

/// Takes every shortcut but those it was told are in use.
struct FakeKeys {
    taken: Vec<String>,
    applied: Rc<RefCell<Vec<Shortcuts>>>,
}

impl Keys for FakeKeys {
    fn apply(&mut self, shortcuts: &Shortcuts) -> Vec<Binding> {
        self.applied.borrow_mut().push(shortcuts.clone());
        let bound = Action::ALL.into_iter().filter_map(|action| {
            let shortcut = action.shortcut(shortcuts)?;
            let state = if self.taken.contains(&shortcut.to_string()) {
                State::Taken
            } else {
                State::Active
            };
            Some(Binding {
                action,
                shortcut,
                state,
                lost: Vec::new(),
            })
        });
        bound.collect()
    }
}

#[derive(Default)]
struct FakeBook {
    entries: Vec<CalendarEntry>,
}

impl Book for FakeBook {
    fn entries(&self) -> Vec<CalendarEntry> {
        self.entries.clone()
    }

    fn add(&mut self, name: &str, colour: u8, _: SecretLink) -> Result<(), StoreError> {
        self.entries.push(CalendarEntry {
            id: 1,
            name: name.to_owned(),
            host: String::new(),
            colour,
            stale: false,
        });
        Ok(())
    }

    fn change(&mut self, _: u32, _: &str, _: u8) -> Result<(), StoreError> {
        Err(StoreError::UnknownCalendar)
    }

    fn remove(&mut self, _: u32) -> Result<(), StoreError> {
        self.entries.clear();
        Ok(())
    }
}

struct World {
    folder: TestDir,
    run: FakeRunKey,
    applied: Rc<RefCell<Vec<Shortcuts>>>,
    backend: Backend,
    book: FakeBook,
}

fn world() -> World {
    let folder = TestDir::new("settings-apply");
    let data = DataDir::new(folder.path().join("data"));
    let exe = folder.path().join("notch.exe");
    let run = FakeRunKey::default();
    let applied = Rc::new(RefCell::new(Vec::new()));
    let keys = FakeKeys {
        taken: vec!["Ctrl+Alt+K".to_owned()],
        applied: Rc::clone(&applied),
    };
    let ports = Ports {
        data: data.clone(),
        autostart: Autostart::new(Box::new(run.clone()), &exe),
        menu: ExplorerMenu::new(Box::new(FakeClasses::default()), data, &exe),
        home: Some(folder.path().join("home")),
        app_name: |stem| (stem == "code").then(|| "Visual Studio Code".to_owned()),
        keys: Box::new(keys),
    };
    let backend = Backend::new(ports, Document::default(), Lang::Nl, Vec::new());
    World {
        folder,
        run,
        applied,
        backend,
        book: FakeBook::default(),
    }
}

impl World {
    fn carry(&mut self, effect: SettingsEffect) -> Outcome {
        self.backend.carry(effect, &mut self.book)
    }

    fn model(&self) -> Model {
        self.backend.model(&self.book, Vec::new(), &[])
    }

    fn stored(&self) -> Settings {
        let data = DataDir::new(self.folder.path().join("data"));
        store::load(&data).value.settings().clone()
    }
}

fn shortcut(text: &str) -> Shortcut {
    Shortcut::parse(text).unwrap()
}

#[test]
fn a_change_is_stored_and_what_differs_handed_on() {
    let mut world = world();
    let mut settings = world.backend.settings().clone();
    settings.notifications.hide_content = true;
    let outcome = world.carry(SettingsEffect::Change(Box::new(settings.clone())));
    assert!(matches!(outcome.handed, Some(Handed::Changed(ref c)) if c.len() == 1));
    assert_eq!(world.stored(), settings);
}

#[test]
fn starting_with_windows_goes_through_the_run_key() {
    let mut world = world();
    let outcome = world.carry(SettingsEffect::StartWithWindows(true));
    assert_eq!(outcome.sentence, None);
    assert!(world.model().starts_with_windows);
    assert!(world.stored().general.start_with_windows);
    world.carry(SettingsEffect::StartWithWindows(false));
    assert!(!world.model().starts_with_windows);
}

#[test]
fn a_run_key_that_fails_leaves_the_switch_and_says_why() {
    let mut world = world();
    world.run.fail_with(Some(5));
    let outcome = world.carry(SettingsEffect::StartWithWindows(true));
    assert!(outcome.sentence.is_some());
    assert!(!world.model().starts_with_windows);
    assert!(!world.backend.settings().general.start_with_windows);
}

#[test]
fn the_explorer_menu_switches_on_and_off() {
    let mut world = world();
    assert_eq!(
        world.carry(SettingsEffect::ExplorerMenu(true)).sentence,
        None
    );
    assert!(world.model().in_explorer_menu);
    world.carry(SettingsEffect::ExplorerMenu(false));
    assert!(!world.model().in_explorer_menu);
}

#[test]
fn a_taken_shortcut_keeps_the_old_one_and_says_why() {
    let mut world = world();
    let taken = shortcut("Ctrl+Alt+K");
    let outcome = world.carry(SettingsEffect::Shortcut(Action::Toggle, Some(taken)));
    assert!(outcome.sentence.is_some_and(|s| s.contains("Ctrl+Alt+K")));
    assert_eq!(
        world.backend.settings().shortcuts.toggle,
        Some(Shortcut::TOGGLE)
    );
    // The old one was registered again.
    let last = world.applied.borrow().last().map(|s| s.toggle);
    assert_eq!(last, Some(Some(Shortcut::TOGGLE)));
    let free = shortcut("Ctrl+Alt+J");
    world.carry(SettingsEffect::Shortcut(Action::Toggle, Some(free)));
    assert_eq!(world.stored().shortcuts.toggle, Some(free));
}

#[test]
fn a_shortcut_can_be_switched_off_and_stays_off() {
    let mut world = world();
    let off = SettingsEffect::Shortcut(Action::OpenClipboard, None);
    assert_eq!(world.carry(off).sentence, None);
    assert_eq!(world.stored().shortcuts.clipboard, None);
    let last = world.applied.borrow().last().map(|s| s.clipboard);
    assert_eq!(last, Some(None));
}

#[test]
fn habits_go_by_the_names_people_know() {
    let world = world();
    let usage = |app: &str| AppUsage {
        app: app.to_owned(),
        pages: Vec::new(),
        formats: Vec::new(),
    };
    let habits = vec![usage("code"), usage("winword")];
    let model = world.backend.model(&world.book, habits, &[]);
    let names: Vec<_> = model.habits.iter().map(|u| u.app.as_str()).collect();
    assert_eq!(names, ["Visual Studio Code", "Winword"]);
}

#[test]
fn linking_is_left_to_the_app() {
    let mut world = world();
    for effect in [
        AiEffect::Link(Tool::Codex),
        AiEffect::Unlink(Tool::Codex),
        AiEffect::Connect(true),
        AiEffect::NewKey,
    ] {
        let outcome = world.carry(SettingsEffect::Ai(effect));
        assert_eq!(outcome.handed, Some(Handed::Ai(effect)));
    }
    let share = world.carry(SettingsEffect::Share(Share::Json));
    assert_eq!(share.handed, Some(Handed::Share(Share::Json)));
}

#[test]
fn a_tool_shows_once_it_was_looked_up() {
    let world = world();
    let home = world.folder.path().join("home");
    let link = |tool, state| ToolLink {
        tool,
        state,
        route: None,
        busy: false,
        changes: vec![Change {
            file: home.join(".codex/config.toml").display().to_string(),
            what: Text::AiAddsNotify,
        }],
    };
    let links = [
        link(Tool::ClaudeCode, None),
        link(Tool::ClaudeDesktop, Some(LinkState::NotFound)),
        link(Tool::Codex, Some(LinkState::On { hooks: true })),
    ];
    let tools = world.backend.model(&world.book, Vec::new(), &links).tools;
    let seen: Vec<_> = tools.iter().map(|t| (t.installed, t.linked)).collect();
    assert_eq!(seen, [(false, false), (true, true)]);
    assert_eq!(tools[1].files, ["~\\.codex\\config.toml"]);
}

#[test]
fn calendars_are_added_and_a_failure_is_one_sentence() {
    let mut world = world();
    let link = SecretLink::new("https://example.com/a.ics").unwrap();
    let outcome = world.carry(SettingsEffect::AddCalendar {
        name: "Werk".to_owned(),
        colour: 2,
        link,
    });
    assert!(outcome.added);
    assert_eq!(world.model().calendars.len(), 1);
    let failed = world.carry(SettingsEffect::ChangeCalendar {
        id: 9,
        name: String::new(),
        colour: 0,
    });
    assert!(failed.sentence.is_some());
    world.carry(SettingsEffect::RemoveCalendar(1));
    assert_eq!(world.model().calendars, []);
}

#[test]
fn what_other_parts_do_is_handed_to_them() {
    let mut world = world();
    for (effect, handed) in [
        (SettingsEffect::ClearClipboard, Handed::ClearClipboard),
        (SettingsEffect::ResetHabits, Handed::ResetHabits),
        (SettingsEffect::Paste, Handed::Paste),
        (SettingsEffect::Close, Handed::Close),
    ] {
        assert_eq!(world.carry(effect).handed, Some(handed));
    }
}
