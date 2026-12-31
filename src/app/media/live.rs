//! The live picture of the window that plays: which window that is, how
//! the user looks at it, and where the picture lies.

use crate::calls::WindowId;
use crate::calls::port::Port as Calls;
use crate::geometry::Rect;
use crate::live_view::{LiveView, NotShown, Placed, View, on_screen, size_of};
use crate::media::{Session, SessionId, source};
use crate::pages::media::Live as Lent;
use crate::platform::px::{PxPoint, PxSize};
use crate::platform::window::WindowId as PanelId;
use crate::strings::Lang;

/// Where the frame of the live picture stands after a frame of the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    /// The rectangle of [`VIDEO`](crate::pages::media::VIDEO), in DIPs
    /// from the corner of the panel.
    pub frame: Rect,
    /// The corner of the panel on the screen.
    pub panel: PxPoint,
    /// How many pixels a DIP is there.
    pub scale: f32,
}

/// The picture while the user watches it.
struct Watching {
    view: View,
    source: PxSize,
    /// Why nothing shows, in a sentence.
    failure: Option<(NotShown, String)>,
    /// Whether the port has the window. When opening it failed there is
    /// nothing to ask about it.
    is_open: bool,
    placed: Option<Placed>,
}

pub(super) struct Live {
    port: Box<dyn LiveView>,
    /// The window that plays something to look at.
    window: Option<WindowId>,
    /// For what that window was looked up.
    looked_up: Option<(SessionId, String)>,
    watching: Option<Watching>,
    /// The picture was asked for before the page is there to show it. This
    /// is the window of the panel.
    asked: Option<PanelId>,
}

impl Live {
    pub fn new(port: Box<dyn LiveView>) -> Self {
        Self {
            port,
            window: None,
            looked_up: None,
            watching: None,
            asked: None,
        }
    }

    /// Finds the window of what plays, once for every track: the list of
    /// windows is long. Returns whether another one plays now.
    pub fn follow(&mut self, session: Option<&Session>, calls: &dyn Calls) -> bool {
        let about = session.map(|session| (session.id(), session.track().title.clone()));
        if about == self.looked_up {
            return false;
        }
        self.looked_up = about;
        let window = session.and_then(|session| source::window_of(session, &calls.windows()));
        if window == self.window {
            return false;
        }
        self.window = window;
        self.stop();
        true
    }

    /// Looks the window up again: it may have opened or closed since.
    pub fn forget_window(&mut self) {
        self.looked_up = None;
    }

    pub fn watch(&mut self, panel: PanelId, lang: Lang) {
        let Some(window) = self.window else {
            return;
        };
        let opened = self.port.open(panel, window);
        self.watching = Some(Watching {
            view: View::WHOLE,
            source: opened.unwrap_or_default(),
            failure: opened.err().map(|why| (why, why.sentence(lang))),
            is_open: opened.is_ok(),
            placed: None,
        });
    }

    /// Says why the picture is not there in `lang`.
    pub fn set_lang(&mut self, lang: Lang) {
        if let Some((why, said)) = self.watching.as_mut().and_then(|w| w.failure.as_mut()) {
            *said = why.sentence(lang);
        }
    }

    /// Has the picture start as soon as the page is there.
    pub fn ask(&mut self, panel: PanelId) {
        self.asked = Some(panel);
    }

    /// Starts the picture that was asked for, now that the page is there
    /// and the window was looked up. Returns whether it did.
    pub fn start_asked(&mut self, lang: Lang) -> bool {
        let Some(panel) = self.asked.take().filter(|_| self.watching.is_none()) else {
            return false;
        };
        self.watch(panel, lang);
        self.watching.is_some()
    }

    /// The panel is gone, and with it whatever was asked for.
    pub fn release(&mut self) {
        self.asked = None;
        self.stop();
    }

    pub fn stop(&mut self) {
        if self.watching.take().is_some() {
            self.port.close();
        }
    }

    pub fn look(&mut self, view: View) {
        if let Some(watching) = &mut self.watching {
            watching.view = view;
        }
    }

    /// Lays the picture in its frame, or takes it off the screen when
    /// there is no frame. Returns whether the panel has to be drawn again:
    /// the window changed its size, was minimised or came back.
    pub fn settle(&mut self, seat: Option<Seat>, lang: Lang) -> bool {
        let Some(watching) = self.watching.as_mut().filter(|watching| watching.is_open) else {
            return false;
        };
        let result = self.port.size().and_then(|source| {
            let placed = seat.and_then(|seat| {
                let placement = watching.view.placement(size_of(source), seat.frame)?;
                on_screen(&placement, seat.panel, seat.scale)
            });
            if placed != watching.placed || watching.failure.is_some() {
                self.port.place(placed)?;
                watching.placed = placed;
            }
            Ok(source)
        });
        match result {
            Ok(source) => {
                let changed = source != watching.source || watching.failure.is_some();
                watching.source = source;
                watching.failure = None;
                changed
            }
            Err(why) => {
                // What the layer still shows lies over the sentence.
                let _ = self.port.place(None);
                watching.placed = None;
                let changed = watching.failure.as_ref().is_none_or(|(old, _)| *old != why);
                watching.failure = Some((why, why.sentence(lang)));
                changed
            }
        }
    }

    pub fn lend(&self) -> Lent<'_> {
        match &self.watching {
            Some(watching) => match &watching.failure {
                Some((_, sentence)) => Lent::Failed(sentence),
                None => Lent::Shown {
                    view: watching.view,
                    source: watching.source,
                },
            },
            None if self.window.is_some() => Lent::Offered,
            None => Lent::None,
        }
    }
}
