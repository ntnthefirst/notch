//! The call that is going on, the microphone and the mirror. The app
//! behind it is [`CallsApp`](crate::app::calls::CallsApp).
//!
//! Who uses the microphone is followed all along, for a call shows on the
//! small notch. The microphone itself, the live picture and the camera are
//! only followed while the panel is open.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use super::{Changed, Lend, Lends, Name, Part, Start, Wake, With};
use crate::app::calls::CallsApp;
use crate::calls::WindowId;
use crate::calls::mirror::Camera;
use crate::live_view::LiveView;
use crate::pages::calls::CALL_VIEW;
use crate::pages::{Effect, Models};
use crate::sound::Sound;

const USAGE: u8 = 1;
const MICROPHONE: u8 = 2;
const PICTURE: u8 = 4;

pub struct Tools {
    pub sound: Box<dyn Sound>,
    pub live_view: Box<dyn LiveView>,
    pub camera: Box<dyn Camera>,
}

/// What came in since the part was last called, and the call for it.
#[derive(Clone)]
struct News {
    bits: Arc<AtomicU8>,
    wake: Wake,
}

impl News {
    fn tell(&self, bit: u8) {
        self.bits.fetch_or(bit, Ordering::AcqRel);
        (self.wake)();
    }
}

pub struct Calls {
    app: CallsApp,
    sound: Box<dyn Sound>,
    live_view: Box<dyn LiveView>,
    camera: Box<dyn Camera>,
    news: News,
}

impl Calls {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self {
        let news = News {
            bits: Arc::default(),
            wake: start.wake(Name::Calls),
        };
        let mut sound = tools.sound;
        let mut app = CallsApp::default();
        let to = news.clone();
        app.start(
            &mut *start.calls,
            &mut *sound,
            Box::new(move || to.tell(USAGE)),
        );
        Self {
            app,
            sound,
            live_view: tools.live_view,
            camera: tools.camera,
            news,
        }
    }

    /// What only the calls page asks for.
    pub fn carry_out(&mut self, effect: &Effect, with: &mut With<'_>) {
        self.app.effect(effect, &*with.calls, &mut *self.sound);
        with.redraw();
    }

    /// Goes back to the window of the call, when that is what `window` is:
    /// a refusal then says why on the calls page. Returns whether it was.
    pub fn show_app(&mut self, window: WindowId, with: &mut With<'_>) -> bool {
        let ours = self.app.call().is_some_and(|call| call.window == window);
        if ours {
            self.carry_out(&Effect::ShowApp(window), with);
        }
        ours
    }

    /// Whether the microphone is muted, as far as is known.
    pub fn is_muted(&self) -> bool {
        self.app.state().microphone == Some(true)
    }

    /// Reads whether the microphone is muted, for an offer about it.
    pub fn read_microphone(&mut self) {
        self.app.read_microphone(&mut *self.sound);
    }

    /// Whether the user shares a screen, during which nothing shows that
    /// nobody asked for. Windows does not say so: see `docs/limits.md`.
    pub fn shares_screen(&self) -> bool {
        false
    }

    fn follow_camera(&mut self, with: &mut With<'_>) {
        let shown = |app: &CallsApp| {
            let state = app.state();
            (state.mirror.is_some(), state.camera_trouble)
        };
        let before = shown(&self.app);
        let to = self.news.clone();
        self.app.follow(
            with.wants,
            &mut *self.camera,
            Box::new(move || to.tell(PICTURE)),
        );
        with.redraw_if(shown(&self.app) != before);
    }
}

impl Part for Calls {
    fn heard(&mut self, with: &mut With<'_>) {
        let news = self.news.bits.swap(0, Ordering::AcqRel);
        if news & USAGE != 0 {
            self.app.refresh(&*with.calls);
        }
        if news & MICROPHONE != 0 {
            self.app.read_microphone(&mut *self.sound);
        }
        if news & PICTURE != 0 {
            self.app.camera_frame();
        }
        with.redraw_if(news != 0);
    }

    fn follow(&mut self, with: &mut With<'_>) {
        self.follow_camera(with);
    }

    fn opening(&mut self, with: &mut With<'_>) {
        let to = self.news.clone();
        // Without the reports the microphone is as it is read now.
        let _ = self.sound.watch(Box::new(move |_| to.tell(MICROPHONE)));
        self.app.refresh(&*with.calls);
        self.app.read_microphone(&mut *self.sound);
        with.redraw();
    }

    fn drawn(&mut self, with: &mut With<'_>) {
        let seat = with.seat(CALL_VIEW);
        let changed = self.app.settle_live(seat, with.panel, &mut *self.live_view);
        with.redraw_if(changed);
    }

    /// The live picture cannot shrink along with the panel.
    fn closing(&mut self, _: &mut With<'_>) {
        self.app.release_live(&mut *self.live_view);
    }

    fn hidden(&mut self, _: &mut With<'_>) {
        self.app.release_live(&mut *self.live_view);
        self.sound.stop_watching();
    }

    fn changed(&mut self, what: Changed, with: &mut With<'_>) {
        if what == Changed::Awake {
            self.app.refresh(&*with.calls);
        }
    }

    fn close(&mut self) {
        self.app.release_live(&mut *self.live_view);
        self.sound.stop_watching();
    }
}

impl Lend for &CallsApp {
    fn fill<'a>(&'a self, models: &mut Models<'a>) {
        models.call = self.call();
        models.calls = self.state();
    }
}

impl Lends for Calls {
    type Lent<'a> = &'a CallsApp;

    fn lend(&self) -> &CallsApp {
        &self.app
    }
}
