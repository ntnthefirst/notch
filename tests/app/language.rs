//! Another language, chosen in the settings, reaches every part of the
//! running app at once: what they say next is in it.

use notch::app::parts::Ask;
use notch::app::parts::settings::shown;
use notch::media::Command;
use notch::media::players::MediaEvent;
use notch::pages::calendar::{CalendarEffect, Notice};
use notch::pages::{Effect, TrayEffect};
use notch::settings::pages::Page;
use notch::strings::{Lang, Text};
use notch::ui::Id;
use notch::{notifications::OpenError, settings::Settings};

use crate::pages::song;
use crate::settings::close;
use crate::support::{App, on_a_hidden_desktop};

const SIDE: Id = Id::new("settings.side");
const GENERAL: u64 = 0;
/// The choices of the language: that of Windows, Dutch and English.
const DUTCH: u64 = 1;
const ENGLISH: u64 = 2;
const KEEP_ENTRY: &str = r"*\shell\Notch.Keep";

/// Which sentence each part is to say.
#[derive(Debug, Default, PartialEq)]
struct Said {
    calendar: String,
    tray: String,
    clipboard: String,
    notes: String,
    media: String,
}

impl App {
    fn said(&self) -> Said {
        self.look(|_, cx| {
            let models = &cx.models;
            let calendar = models.planner.as_ref().and_then(|planner| planner.notice);
            let tray = models.tray.as_ref().and_then(|tray| tray.problem);
            let clipboard = models.clipboard.as_ref().and_then(|clip| clip.problem);
            let notes = models.notes.as_ref().and_then(|notes| notes.problem);
            let owned = |sentence: Option<&str>| sentence.unwrap_or_default().to_owned();
            Said {
                calendar: match calendar {
                    Some(Notice::Trouble(sentence)) => sentence.to_owned(),
                    _ => String::new(),
                },
                tray: owned(tray),
                clipboard: owned(clipboard),
                notes: owned(notes),
                media: owned(models.around.trouble),
            }
        })
    }

    /// Has every part run into something it has a sentence for.
    fn cause_trouble(&self) {
        let missing = self.profile.data_dir().join("not there.txt");
        self.fakes().clipboard.hold_busy(1000);
        for effect in [
            Effect::Calendar(CalendarEffect::Delete("no such event".into())),
            Effect::Tray(TrayEffect::Open(missing)),
            Effect::CopyText("text".to_owned().into()),
        ] {
            self.stage().ask(Ask::Do(effect));
        }
        self.fakes().players.tell(MediaEvent::Refused {
            session: notch::media::SessionId(1),
            command: Command::Play,
        });
        self.until(|app| {
            let said = app.said();
            !said.tray.is_empty() && !said.media.is_empty()
        });
    }

    fn choose_language(&self, choice: u64) {
        // The panel came to say that the file did not open.
        self.put_away();
        let window = self.open_settings();
        self.click_in(&window, SIDE.item(GENERAL));
        self.click_in(&window, Id::new("settings.language").item(choice));
        let id = window.id();
        drop(window);
        close(self, id);
        assert!(shown().is_none());
    }

    fn menu_entry(&self) -> Option<String> {
        self.fakes().classes.text(KEEP_ENTRY, "")
    }

    fn tooltip(&self) -> &'static str {
        self.fakes().tray.icon().unwrap().tooltip
    }
}

fn expected(lang: Lang, clipboard: &str) -> Said {
    let say = |text: Text| text.get(lang).to_owned();
    Said {
        calendar: say(Text::CalendarEventGone),
        tray: say(Text::FileNotFound),
        clipboard: clipboard.to_owned(),
        notes: say(Text::NotesNotSaved),
        media: say(Text::MediaRefused),
    }
}

#[test]
fn another_language_reaches_every_part_at_once() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("language-everywhere");
        app.fakes().players.tell(song());
        app.fakes().opener.fail_with(Some(OpenError::NotFound));
        for page in Settings::default().pages.visible() {
            app.open(page);
        }
        app.open(Page::Notes);
        app.until(|app| app.look(|_, cx| cx.models.notes.is_some()));
        // From here on a note cannot be written: its folder is a file.
        let folder = app.profile.data_dir().join("notes");
        std::fs::create_dir_all(app.profile.data_dir()).unwrap();
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::write(&folder, "").unwrap();
        for unit in "melk".encode_utf16() {
            notch::platform::window::send(
                app.panel_window(),
                notch::platform::message::Message::Char(unit),
            );
        }
        app.put_away();
        app.until(|app| !app.said().notes.is_empty());

        let window = app.open_settings();
        app.click_in(&window, Id::new("settings.explorer"));
        drop(window);
        let dutch_entry = app.menu_entry().unwrap();
        let dutch_tooltip = app.tooltip();
        app.cause_trouble();
        let dutch_clipboard = app.said().clipboard;
        assert_eq!(app.said(), expected(Lang::Nl, &dutch_clipboard));

        app.choose_language(ENGLISH);
        assert_ne!(app.menu_entry().unwrap(), dutch_entry);
        assert_ne!(app.tooltip(), dutch_tooltip);
        app.cause_trouble();
        let english_clipboard = app.said().clipboard;
        assert_ne!(english_clipboard, dutch_clipboard);
        assert_eq!(app.said(), expected(Lang::En, &english_clipboard));

        app.choose_language(DUTCH);
        assert_eq!(app.menu_entry().unwrap(), dutch_entry);
        assert_eq!(app.tooltip(), dutch_tooltip);
        app.cause_trouble();
        assert_eq!(app.said(), expected(Lang::Nl, &dutch_clipboard));
    });
}
