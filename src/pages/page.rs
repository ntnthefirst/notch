//! What a page is: its identity, and what the host asks of it.

use super::context::Context;
use super::drops::Hover;
use super::effect::Reply;
use super::input::Loose;
use super::shared::Place;
use crate::geometry::Point;
use crate::icons::Icon;
use crate::render::Result;
use crate::shelf::payload::{Feedback, Payload};
use crate::strings::Text;
use crate::ui::{Action, Id, Ui};

/// Which page: the same name the settings keep the order of the pages
/// under.
pub use crate::settings::pages::Page as PageId;

/// The name of a page, for its tooltip in the page switcher and for the
/// list of pages in the settings.
pub const fn title(page: PageId) -> Text {
    match page {
        PageId::Home => Text::PageHome,
        PageId::Calendar => Text::PageCalendar,
        PageId::Media => Text::PageMedia,
        PageId::Tray => Text::PageTray,
        PageId::Clipboard => Text::PageClipboard,
        PageId::Notes => Text::PageNotes,
        PageId::Calls => Text::PageCalls,
        PageId::Notifications => Text::PageNotifications,
        PageId::Ai => Text::PageAi,
        PageId::Widgets => Text::PageWidgets,
        PageId::Focus => Text::PageFocus,
        PageId::Mail => Text::PageMail,
    }
}

/// The icon of a page. Each has a filled drawing, which the page
/// switcher shows for the page that is open.
pub const fn icon(page: PageId) -> Icon {
    match page {
        PageId::Home => Icon::Home,
        PageId::Calendar => Icon::Calendar,
        PageId::Media => Icon::Music,
        PageId::Tray => Icon::Tray,
        PageId::Clipboard => Icon::Clipboard,
        PageId::Notes => Icon::Note,
        PageId::Calls => Icon::Call,
        PageId::Notifications => Icon::Bell,
        PageId::Ai => Icon::Ai,
        PageId::Widgets => Icon::Widgets,
        PageId::Focus => Icon::Focus,
        PageId::Mail => Icon::Mail,
    }
}

/// The element that holds everything `page` draws. The host tells by it
/// whose an element is.
pub(super) const fn group_id(page: PageId) -> Id {
    Id::new("page").child(page.code())
}

/// Something the app keeps going only while a page that wants it is on
/// screen. New wants are added here, at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// The keyboard, taken from the app in front and given back when it
    /// is no longer wanted. The host wants it by itself while a text
    /// field has the focus or the focus ring shows; a page wants it only
    /// when it takes typing without a click first.
    Keyboard,
    /// The picture of what plays, read and scaled.
    Artwork,
    /// The bars of the waveform, from the sound that plays.
    Waveform,
    /// The calendars over the days around today, as an agenda.
    Agenda,
    /// Everything about the players: where each is on its timeline, the
    /// tile of its app, the output, and which window plays a video.
    Players,
    /// The bars of the waveform of the media page, of which there are
    /// more than on the small notch.
    Spectrum,
    /// The pictures of files, made by Windows and kept in memory.
    Thumbnails,
    /// Sharing with a phone. It stops the moment this is not wanted.
    Sharing,
    /// The pictures of the clipboard history, decoded to the size shown.
    Clippings,
    /// The notes page is on screen: a note is open to type in, and what
    /// was typed is written when it goes.
    Notes,
    /// The pictures of the camera. It is on for exactly as long as this
    /// is wanted.
    Camera,
    /// The widgets: their folder, and the sources that have data due.
    Widgets,
    /// How the AI tools are linked, looked up anew.
    AiTools,
    /// Volume, screens, battery, apps and the window in front.
    System,
    /// The pictures of kept files on another page than the tray: making
    /// them, without the tray being on screen.
    Keepsakes,
    /// The mail page is on screen: its accounts are connected.
    Mail,
}

impl Want {
    const fn bit(self) -> u32 {
        1 << self as u32
    }
}

/// What the pages on screen want together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wants(u32);

impl Wants {
    pub const NONE: Self = Self(0);

    #[must_use]
    pub const fn with(self, want: Want) -> Self {
        Self(self.0 | want.bit())
    }

    #[must_use]
    pub const fn without(self, want: Want) -> Self {
        Self(self.0 & !want.bit())
    }

    pub const fn has(self, want: Want) -> bool {
        self.0 & want.bit() != 0
    }

    /// Everything either of the two wants.
    #[must_use]
    pub const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// The mouse pulls something on a page from left to right, or back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drag {
    /// A press that began here has gone sideways, wherever it began. The
    /// page says whether there is something to pull.
    Begin { from: Point },
    /// It has gone this far to the right since.
    Move { by: f32 },
    /// The button came up while it went this fast to the right, in DIPs
    /// per second.
    End { velocity: f32 },
}

/// One page of the open panel.
///
/// A page is drawn anew for every frame from the models it is lent, and
/// keeps only what belongs to the view: a scroll position, a selection,
/// an editor. It never calls Windows; what has to happen outside it
/// leaves as an [`Effect`](super::Effect).
pub trait Page {
    fn id(&self) -> PageId;

    /// Draws the page in `place.area()` with the elements of the kit.
    /// Called for every frame the page is on screen, and for nothing
    /// else: ask for the next frame with `ui.animate()` or `ui.wake_at()`
    /// when the page changes by itself.
    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()>;

    /// The user did something to an element this page drew.
    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let _ = (action, cx, reply);
    }

    /// Something no element took: a key, typed text, the wheel. Returns
    /// whether the page used it. What it leaves goes to the host, which
    /// turns pages with the arrow keys and with a sideways wheel, and
    /// closes the panel on Escape.
    fn loose(&mut self, input: Loose, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        let _ = (input, cx, reply);
        false
    }

    /// The mouse pulls at the page. Returns whether there is something to
    /// pull where it began; if not, the press may become a swipe that
    /// turns the page.
    fn drag(&mut self, drag: Drag, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        let _ = (drag, cx, reply);
        false
    }

    /// Something is dragged over the page from another program. The answer
    /// is what the pointer shows; with [`Feedback::None`] a drop does
    /// nothing, and the host may go to the page that does take it.
    fn hovered(&mut self, hover: Hover<'_>, cx: &Context<'_>) -> Feedback {
        let _ = (hover, cx);
        Feedback::None
    }

    /// It was dropped on the page, at a point in DIPs from the corner of
    /// the panel. The answer is what the program it came from is told.
    fn dropped(
        &mut self,
        payload: Payload,
        at: Point,
        cx: &Context<'_>,
        reply: &mut Reply<'_>,
    ) -> Feedback {
        let _ = (payload, at, cx, reply);
        Feedback::None
    }

    /// The user pressed the element `id` and moves away with the button
    /// down. A page that lets it be dragged out asks for
    /// [`Effect::Carry`](super::Effect::Carry) and returns `true`; the
    /// press is no click any more then. It is asked before [`Page::drag`],
    /// which hears nothing of a press that takes something along.
    fn lifted(&mut self, id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        let _ = (id, cx, reply);
        false
    }

    /// The control that has the keyboard when the page opens, for a page
    /// the user opens to type or to search. A page the user comes back
    /// to while the panel is open has the focus where it was left.
    fn first_focus(&self) -> Option<Id> {
        None
    }

    /// The text of the field `id` of this page, for a screen reader. Only
    /// asked while one listens. A field that holds a secret is drawn as
    /// [`Field::secret`](crate::ui::Field::secret) and never asked for.
    fn text_of<'a>(&'a self, id: Id, cx: &Context<'a>) -> Option<&'a str> {
        let _ = (id, cx);
        None
    }

    /// The page comes on screen.
    fn shown(&mut self, cx: &Context<'_>) {
        let _ = cx;
    }

    /// The page left the screen: another page took its place, or the
    /// panel closed. It lets go of everything large. View state may stay:
    /// the host drops the page itself when the panel closes.
    fn hidden(&mut self) {}

    /// What the app has to keep going while this page is on screen.
    fn wants(&self, cx: &Context<'_>) -> Wants {
        let _ = cx;
        Wants::NONE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strings::Lang;

    #[test]
    fn every_page_has_a_name_in_both_languages_and_a_filled_icon() {
        for page in PageId::ALL {
            for lang in Lang::ALL {
                assert!(!title(*page).get(lang).is_empty(), "{page:?}");
            }
            assert!(icon(*page).has_filled(), "{page:?}");
        }
    }

    #[test]
    fn no_two_pages_share_a_name_or_an_icon() {
        for (index, page) in PageId::ALL.iter().enumerate() {
            for other in &PageId::ALL[index + 1..] {
                assert_ne!(title(*page), title(*other), "{page:?} and {other:?}");
                assert_ne!(icon(*page), icon(*other), "{page:?} and {other:?}");
            }
        }
    }

    #[test]
    fn wants_add_up() {
        let home = Wants::NONE.with(Want::Artwork).with(Want::Agenda);
        let small = Wants::NONE.with(Want::Waveform);
        let both = home.and(small);
        assert!(both.has(Want::Artwork) && both.has(Want::Waveform) && both.has(Want::Agenda));
        assert!(!home.has(Want::Waveform));
        assert_eq!(both.without(Want::Waveform), home);
        assert_eq!(Wants::NONE.and(Wants::NONE), Wants::default());
    }
}
