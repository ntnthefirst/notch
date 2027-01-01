//! The clipboard history on the panel of the running app. The clipboard is
//! the scripted one: the real one is shared with whoever uses the PC.

use notch::app::parts::Ask;
use notch::clipboard::item::Content;
use notch::clipboard::port::fake::{Clip, Event, Written};
use notch::clipboard::port::{PasteError, PasteTarget, ReadError};
use notch::clipboard::privacy::Signals;
use notch::pages::Effect;
use notch::pages::clipboard::{PAUSE, row_id};
use notch::pages::effect::Copied;
use notch::platform::service_window::{message, timer};
use notch::platform::window::WindowId;
use notch::reveal::State;
use notch::settings::pages::Page;
use notch::settings::store;
use notch::shelf::carry::DragEnd;
use notch::storage::DataDir;

use crate::accessibility::a_screen_reader_runs;
use crate::support::{App, SETTLE_MS, on_a_hidden_desktop};

const EDITOR: PasteTarget = PasteTarget(20);

impl App {
    /// Another program copies, and Windows reports it.
    fn copied(&self, clip: Clip) {
        self.fakes().clipboard.copy(clip);
        self.deliver(message::CLIPBOARD_CHANGE, 0, 0);
        // The news goes on to the panel as a message of its own.
        assert_eq!(notch::platform::window::pump(), None);
    }

    fn history(&self) -> Vec<String> {
        self.look(|_, cx| {
            let model = cx.models.clipboard.unwrap();
            let items = model.history.items().iter();
            items
                .filter_map(|item| match item.content() {
                    Content::Text(text) => Some(text.plain.clone()),
                    _ => None,
                })
                .collect()
        })
    }

    fn clip_problem(&self) -> Option<String> {
        self.look(|_, cx| cx.models.clipboard.unwrap().problem.map(str::to_owned))
    }

    fn click_first(&self) {
        let id = self.look(|_, cx| cx.models.clipboard.unwrap().history.items()[0].id());
        self.click(row_id(id));
    }

    /// The moment after a paste was asked for has passed.
    fn paste_moment(&self) {
        self.pass(SETTLE_MS);
        self.deliver(message::TIMER, timer::PARTS, 0);
    }

    fn pasted(&self) -> Vec<Event> {
        let events = self.fakes().clipboard.take_events().into_iter();
        events
            .filter(|event| matches!(event, Event::Pasted(_)))
            .collect()
    }
}

/// The app with an editor in front and one line that was copied there.
fn with_a_line(test: &str) -> App {
    let app = App::with_pages(test);
    app.desk.foreground.set(Some(WindowId::from_raw(20)));
    app.fakes().clipboard.set_focused(Some(EDITOR));
    app.copied(Clip::text("appel"));
    app.open(Page::Clipboard);
    app.pass(SETTLE_MS);
    app
}

#[test]
fn what_was_copied_shows_and_private_copies_never_do() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("clip-kept");
        app.copied(Clip::text("appel"));
        let secret = Signals {
            exclude_from_monitors: true,
            ..Signals::default()
        };
        app.copied(Clip::text("geheim").with_signals(secret));
        app.open(Page::Clipboard);
        assert_eq!(app.history(), ["appel"]);
        // A copy made while the page shows appears by itself.
        let frames = app.frames();
        app.copied(Clip::text("peer"));
        app.pass(100);
        assert_eq!(app.history(), ["peer", "appel"]);
        assert!(app.frames() > frames);
        app.put_away();
        app.assert_asleep();
    });
}

#[test]
fn a_click_closes_the_panel_and_pastes_a_moment_later() {
    on_a_hidden_desktop(|| {
        let app = with_a_line("clip-paste");
        app.click_first();
        app.pass(10);
        assert_ne!(app.state(), State::Open);
        // Nothing is sent while the panel still has the keyboard.
        assert_eq!(app.pasted(), []);
        // Nor while the button is still down.
        app.desk.primary_down.set(true);
        app.paste_moment();
        assert_eq!(app.pasted(), []);
        app.desk.primary_down.set(false);
        app.paste_moment();
        assert_eq!(app.pasted(), [Event::Pasted(EDITOR)]);
        let written = app.fakes().clipboard.written();
        assert_eq!(written, [vec![Written::Text("appel".to_owned())]]);
        app.leave();
        app.assert_asleep();
    });
}

#[test]
fn a_paste_that_fails_brings_the_page_back_with_the_reason() {
    on_a_hidden_desktop(|| {
        let app = with_a_line("clip-failed");
        app.fakes().clipboard.fail_pastes(PasteError::NotPasted);
        app.click_first();
        app.pass(10);
        app.put_away();
        app.paste_moment();
        app.pass(SETTLE_MS);
        assert_eq!(
            (app.state(), app.page()),
            (State::Open, Some(Page::Clipboard))
        );
        assert!(app.clip_problem().is_some());
    });
}

#[test]
fn text_is_copied_pasted_into_a_field_and_dragged_out() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("clip-text");
        app.stage()
            .ask(Ask::Do(Effect::CopyText(Copied::from("som".to_owned()))));
        let written = app.fakes().clipboard.written();
        assert_eq!(written, [vec![Written::Text("som".to_owned())]]);

        app.fakes().clipboard.copy(Clip::text("uit de editor"));
        app.open(Page::Notes);
        app.until(|app| app.look(|_, cx| cx.models.notes.is_some()));
        app.pass(SETTLE_MS);
        app.stage().ask(Ask::Do(Effect::PasteText));
        let text = app.look(|_, cx| {
            let notes = cx.models.notes.unwrap().notes;
            notes.ordered()[0].text().to_owned()
        });
        assert_eq!(text, "uit de editor");

        app.fakes().carry.end_with(DragEnd::Failed);
        app.stage()
            .ask(Ask::CarryText(Copied::from("regel".to_owned())));
        assert_eq!(app.fakes().carry.said(), ["regel"]);
        assert!(app.clip_problem().is_some());
    });
}

#[test]
fn a_copy_that_worked_is_announced_without_what_was_copied() {
    on_a_hidden_desktop(|| {
        // A screen reader would read this out to whoever uses the PC.
        if a_screen_reader_runs() {
            println!("skipped: a screen reader is on");
            return;
        }
        let app = with_a_line("clip-announced");
        let copy = || {
            let text = Copied::from("geheim".to_owned());
            app.stage().ask(Ask::Do(Effect::CopyText(text)));
        };
        copy();
        assert_eq!(app.stage().take_announced(), ["Gekopieerd"]);

        // Pasting is not copying: what arrives in the editor says enough.
        app.click_first();
        app.pass(10);
        app.put_away();
        app.paste_moment();
        assert_eq!(app.pasted(), [Event::Pasted(EDITOR)]);
        assert!(app.stage().take_announced().is_empty());

        // With nowhere to paste, the item is only copied.
        app.fakes().clipboard.set_focused(None);
        app.open(Page::Clipboard);
        app.pass(SETTLE_MS);
        app.click_first();
        assert_eq!(app.stage().take_announced(), ["Gekopieerd"]);

        // Another program holds the clipboard: the page says so itself.
        app.fakes().clipboard.hold_busy(u32::MAX);
        copy();
        app.click_first();
        assert!(app.clip_problem().is_some());
        assert!(app.stage().take_announced().is_empty());
    });
}

#[test]
fn a_clipboard_that_cannot_be_read_says_so() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("clip-unreadable");
        app.open(Page::Clipboard);
        app.copied(Clip {
            read_error: Some(ReadError::Unreadable),
            ..Clip::text("kapot")
        });
        app.pass(100);
        assert!(app.history().is_empty());
        assert!(app.clip_problem().is_some());
        app.put_away();
        app.assert_asleep();
    });
}

#[test]
fn switching_the_page_off_lets_go_of_the_clipboard_and_its_shortcut() {
    on_a_hidden_desktop(|| {
        let app = with_a_line("clip-off");
        app.put_away();
        let switch = |on| {
            app.stage().ask(Ask::Settings(Box::new(move |settings| {
                settings.pages.set_enabled(Page::Clipboard, on);
            })));
        };
        switch(false);
        assert!(!app.fakes().clipboard.is_listening());
        assert!(app.history().is_empty());
        assert_eq!(app.fakes().hotkeys.registered().len(), 1);
        switch(true);
        assert!(app.fakes().clipboard.is_listening());
        assert!(app.history().is_empty(), "it starts afresh");
        assert_eq!(app.fakes().hotkeys.registered().len(), 2);
    });
}

#[test]
fn a_pause_on_the_page_is_kept_in_the_settings() {
    on_a_hidden_desktop(|| {
        let app = with_a_line("clip-pause-kept");
        app.click(PAUSE);
        let stored = store::load(&DataDir::new(app.profile.data_dir())).value;
        assert!(!stored.settings().clipboard.keep);
        assert!(!app.fakes().clipboard.is_listening());
    });
}
