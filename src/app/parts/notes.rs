//! The notes. The app behind it is [`NotesApp`].

use super::{Ask, Changed, Lend, Lends, Name, Part, Start, With};
use crate::app::notes::NotesApp;
use crate::pages::{Models, NotesEffect, Want};
use crate::settings::Settings;
use crate::settings::pages::Page;
use crate::shelf::targets::Action;

pub struct Notes {
    /// `None` once the app ends.
    app: Option<NotesApp>,
    /// The page is one the user wants, so text has somewhere to go.
    on: bool,
    shown: bool,
    /// When something typed has to be written.
    due: Option<u64>,
}

fn shows_page(settings: &Settings) -> bool {
    settings.pages.visible().contains(&Page::Notes)
}

impl Notes {
    pub fn connect(start: &mut Start<'_>) -> Self {
        let wake = start.wake(Name::Notes);
        let app = NotesApp::start(start.data.clone(), start.look.lang, wake);
        Self {
            app: Some(app),
            on: shows_page(start.settings),
            shown: false,
            due: None,
        }
    }

    /// What only the notes ask for. What comes back from that, such as text
    /// for the clipboard, goes out with [`Ask::Do`].
    pub fn carry_out(&mut self, effect: NotesEffect, with: &mut With<'_>) {
        let Some(app) = &mut self.app else {
            return;
        };
        for effect in app.carry_out(effect, with.host, with.now.wall.unix_ms) {
            with.ask(Ask::Do(effect));
        }
        with.redraw();
    }

    /// Makes a note of a text. Returns whether the panel is to open on the
    /// notes.
    pub fn take(&mut self, action: Action, with: &mut With<'_>) -> bool {
        let Some(app) = &mut self.app else {
            return false;
        };
        with.redraw();
        app.take(action, with.now.wall.unix_ms)
    }

    /// Whether text has somewhere to go. Asked before it is taken.
    pub fn takes_text(&self) -> bool {
        self.on && self.app.is_some()
    }
}

impl Part for Notes {
    fn heard(&mut self, with: &mut With<'_>) {
        let now = with.now.wall.unix_ms;
        let fresh = self.app.as_mut().is_some_and(|app| app.take_in(now));
        with.redraw_if(fresh);
    }

    fn follow(&mut self, with: &mut With<'_>) {
        let shown = with.wants.has(Want::Notes);
        let now = with.now.wall.unix_ms;
        // A page that comes may get a new note to type in.
        with.redraw_if(std::mem::replace(&mut self.shown, shown) != shown);
        let Some(app) = &mut self.app else {
            return;
        };
        app.set_wants(with.wants, now);
        let wait = app.timer_ms(now);
        self.due = wait.map(|wait| with.now.ms.saturating_add(wait));
    }

    fn due(&self) -> Option<u64> {
        self.due
    }

    fn tick(&mut self, with: &mut With<'_>) {
        if let Some(app) = &mut self.app {
            app.tick(with.now.wall.unix_ms);
        }
    }

    fn changed(&mut self, what: Changed, with: &mut With<'_>) {
        match (what, &mut self.app) {
            (Changed::Settings, _) => self.on = shows_page(with.settings),
            (Changed::Windows, Some(app)) => app.set_lang(with.lang()),
            _ => {}
        }
    }

    /// Dropping the app writes what is not written yet.
    fn close(&mut self) {
        self.app = None;
        self.due = None;
    }
}

/// The notes of one frame.
pub struct Written<'a>(Option<&'a NotesApp>);

impl Lend for Written<'_> {
    fn fill<'a>(&'a self, models: &mut Models<'a>) {
        models.notes = self.0.and_then(NotesApp::model);
    }
}

impl Lends for Notes {
    type Lent<'a> = Written<'a>;

    fn lend(&self) -> Written<'_> {
        Written(self.app.as_ref())
    }
}
