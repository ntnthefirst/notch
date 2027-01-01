//! What a page asks the app to do. Plain data: the page says what, the
//! app decides how and does it later, on its own thread and its own
//! terms.
//!
//! A page with wishes of its own adds one line to [`Effect`], holding an
//! enum that lives with that page: `Notes(NotesEffect)`. What more than
//! one page asks for stands here by itself.

use std::fmt;

use super::ai::AiEffect;
use super::calendar::CalendarEffect;
use super::calls::CallsEffect;
use super::clipboard::ClipEffect;
use super::drops::Carried;
use super::focus::FocusEffect;
use super::mail::MailEffect;
use super::media::MediaEffect;
use super::notes::NotesEffect;
use super::notice::SmartEffect;
use super::notifications::NotificationsEffect;
use super::page::PageId;
use super::tray::TrayEffect;
use super::widgets::WidgetsEffect;
use crate::calendar::join::JoinLink;
use crate::calls::WindowId;
use crate::goto::AppTarget;
use crate::media::{Command, SessionId};
use crate::net::{HttpsUrl, Purpose};
use crate::shelf::targets::Action as Dropped;
use crate::ui::{Key, Kit};

/// Something that has to happen outside the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Send a command to a media session.
    Media {
        session: SessionId,
        command: Command,
    },
    /// Set the volume of the device that plays, from 0 to 1.
    SetVolume(f32),
    /// Mute the device that plays, or let it sound again.
    SetMuted(bool),
    /// Open a link in the browser.
    OpenLink(Link),
    /// Bring the app with this window to the front.
    ShowApp(WindowId),
    /// Go to an app, whose icon was pressed: its window comes in front, or
    /// it is started. The panel closes.
    GoToApp(AppTarget),
    /// Put this text on the clipboard.
    CopyText(Copied),
    /// Hand over the text on the clipboard: the app answers with
    /// [`Typing::Pasted`](super::Typing::Pasted).
    PasteText,
    /// Show another page. The host carries this one out itself, so it
    /// never reaches the app.
    GoTo(PageId),
    /// Open the panel, from the small notch.
    Open,
    /// Close the panel.
    Close,
    /// Close the panel and show the window with the settings.
    ShowSettings,
    /// Keep the small notch on screen, or let it hide again.
    Pin(bool),
    /// What only the media page asks for.
    MediaPage(MediaEffect),
    /// Something in the user's calendars.
    Calendar(CalendarEffect),
    /// A wish of the calls page.
    Calls(CallsEffect),
    /// A wish of the notifications page.
    Notifications(NotificationsEffect),
    /// Something the widgets page asks for.
    Widgets(WidgetsEffect),
    /// Do what a drop asks for: keep, convert or send files, or make a
    /// note of text.
    Take(Dropped),
    /// Let the user drag files out of the panel. The button is down now,
    /// and Windows follows the pointer from here.
    Carry(Carried),
    /// Something only the tray page asks for.
    Tray(TrayEffect),
    /// Something only the clipboard page asks for.
    Clipboard(ClipEffect),
    /// Let the user drag this text out of the panel, as with
    /// [`Effect::Carry`].
    CarryText(Copied),
    /// Something only the notes page asks for.
    Notes(NotesEffect),
    /// What the focus and system page asks for.
    Focus(FocusEffect),
    /// What only the AI page asks for.
    Ai(AiEffect),
    /// The answer to what the smart layer shows or offers.
    Smart(SmartEffect),
    /// Something only the mail page asks for.
    Mail(MailEffect),
}

/// How the user got at an element: with how many presses of the button or
/// with which key, and what was held down with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct How {
    /// The key, or `None` for the pointer.
    pub key: Option<Key>,
    /// Which press in a row on the same place it was: 2 for the second of
    /// a double click.
    pub clicks: u8,
    pub shift: bool,
    pub ctrl: bool,
}

/// Text on its way to the clipboard.
#[derive(Clone, PartialEq, Eq)]
pub struct Copied {
    text: String,
    secret: bool,
}

impl Copied {
    /// A text with a key in it, which no list of copies may keep.
    pub const fn secret(text: String) -> Self {
        Self { text, secret: true }
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub const fn is_secret(&self) -> bool {
        self.secret
    }
}

impl From<String> for Copied {
    fn from(text: String) -> Self {
        Self {
            text,
            secret: false,
        }
    }
}

/// Leaves the text out: it can be anything the user wrote.
impl fmt::Debug for Copied {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Copied(..)")
    }
}

/// A link that is safe to hand to the browser: `https`, to a server on
/// the public internet, without anything that hides where it goes.
#[derive(Clone, PartialEq, Eq)]
pub struct Link(String);

impl Link {
    /// A link from text that came from outside: a widget, a note, the
    /// clipboard. `None` when it is not one the app will open.
    pub fn parse(text: &str) -> Option<Self> {
        let url = HttpsUrl::parse(text, Purpose::Link).ok()?;
        Some(Self(url.as_str().to_owned()))
    }

    /// The link of a meeting, which the calendar has checked.
    pub fn to_meeting(link: &JoinLink) -> Self {
        Self(link.as_str().to_owned())
    }

    /// The link, to hand to the browser.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Leaves the link out: whoever has the link of a meeting can walk in.
impl fmt::Debug for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Link(..)")
    }
}

/// Where a page puts what it asks for while it answers the user.
pub struct Reply<'a> {
    /// The kit: the frame on screen, which element has the keyboard, and
    /// giving it to another.
    pub kit: &'a mut Kit,
    how: How,
    effects: &'a mut Vec<Effect>,
}

impl<'a> Reply<'a> {
    pub fn new(kit: &'a mut Kit, how: How, effects: &'a mut Vec<Effect>) -> Self {
        Self { kit, how, effects }
    }

    /// How the user got at what the page answers to.
    pub const fn how(&self) -> How {
        self.how
    }

    /// Whether Shift was held when the main button or the key went down:
    /// it extends a selection, or means the other way to do the same
    /// thing.
    pub const fn shift(&self) -> bool {
        self.how.shift
    }

    /// Asks the app for `effect`.
    pub fn ask(&mut self, effect: Effect) {
        self.effects.push(effect);
    }

    /// Asks the app for `effect`, when there is one.
    pub fn asks(&mut self, effect: Option<Effect>) {
        self.effects.extend(effect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::join;

    #[test]
    fn only_https_links_to_the_internet_are_links() {
        assert!(Link::parse("https://example.org/a?b=c").is_some());
        assert_eq!(Link::parse("http://example.org/"), None);
        assert_eq!(Link::parse("https://localhost/"), None);
        assert_eq!(Link::parse("https://user:secret@example.org/"), None);
        assert_eq!(Link::parse("file:///C:/Windows/notepad.exe"), None);
        assert_eq!(Link::parse("notepad.exe"), None);
    }

    #[test]
    fn a_meeting_link_goes_through_as_the_calendar_checked_it() {
        let found = join::find_in("Kom erbij: https://meet.google.com/abc-defg-hij.").unwrap();
        let link = Link::to_meeting(&found);
        assert_eq!(link.as_str(), "https://meet.google.com/abc-defg-hij");
    }

    #[test]
    fn links_and_copied_text_never_show_up_in_debug_output() {
        let link = Link::parse("https://example.org/geheim").unwrap();
        let copied = Effect::CopyText("geheim".to_owned().into());
        for effect in [Effect::OpenLink(link), copied] {
            assert!(!format!("{effect:?}").contains("geheim"));
        }
    }
}
