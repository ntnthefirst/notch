//! What a page asks the app to do. Plain data: the page says what, the
//! app decides how and does it later, on its own thread and its own
//! terms.
//!
//! A page with wishes of its own adds one line to [`Effect`], holding an
//! enum that lives with that page: `Notes(NotesEffect)`. What more than
//! one page asks for stands here by itself.

use std::fmt;

use super::calendar::CalendarEffect;
use super::calls::CallsEffect;
use super::media::MediaEffect;
use super::notifications::NotificationsEffect;
use super::page::PageId;
use super::widgets::WidgetsEffect;
use crate::calendar::join::JoinLink;
use crate::calls::WindowId;
use crate::media::{Command, SessionId};
use crate::net::{HttpsUrl, Purpose};
use crate::ui::Kit;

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
}

/// Text on its way to the clipboard.
#[derive(Clone, PartialEq, Eq)]
pub struct Copied(String);

impl Copied {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for Copied {
    fn from(text: String) -> Self {
        Self(text)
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
    /// Whether Shift was held when the main button went down.
    shift: bool,
    effects: &'a mut Vec<Effect>,
}

impl<'a> Reply<'a> {
    pub fn new(kit: &'a mut Kit, shift: bool, effects: &'a mut Vec<Effect>) -> Self {
        Self {
            kit,
            shift,
            effects,
        }
    }

    /// Whether Shift was held when the main button went down: it extends
    /// a selection, or means the other way to do the same thing.
    pub const fn shift(&self) -> bool {
        self.shift
    }

    /// Asks the app for `effect`.
    pub fn ask(&mut self, effect: Effect) {
        self.effects.push(effect);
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
