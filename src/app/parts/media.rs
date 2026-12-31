//! What plays: the media page, the music on the small notch and the
//! volume. See [`MediaPart`].

use std::sync::Arc;

use super::{Changed, Lend, Lends, Name, Part, Start, With};
use crate::app::media::{MediaPart, MediaPorts};
use crate::appicons::system::MakeFetch;
use crate::live_view::LiveView;
use crate::media::SessionId;
use crate::media::listening::Listening;
use crate::media::players::Players;
use crate::pages::media::VIDEO;
use crate::pages::{Effect, Models};
use crate::sound::Sound;

pub struct Tools {
    pub players: Box<dyn Players>,
    pub listening: Box<dyn Listening>,
    pub sound: Box<dyn Sound>,
    pub live_view: Box<dyn LiveView>,
    pub icons: Arc<MakeFetch>,
}

pub struct Media {
    app: MediaPart,
}

impl Media {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self {
        let ports = MediaPorts {
            players: tools.players,
            listening: tools.listening,
            sound: tools.sound,
            live_view: tools.live_view,
        };
        let wake = start.wake(Name::Media);
        let mut app = MediaPart::new(ports, tools.icons, start.look.lang, wake);
        app.start(start.now.ms);
        Self { app }
    }

    /// The session that plays a video in the program `process` now.
    pub fn video_in(&self, process: &str) -> Option<SessionId> {
        self.app.video_in(process)
    }

    pub fn carry_out(&mut self, effect: &Effect, with: &mut With<'_>) {
        let done = self.app.carry_out(effect, with.panel, with.now.ms);
        with.redraw_if(done);
    }
}

impl Part for Media {
    fn heard(&mut self, with: &mut With<'_>) {
        let changed = self.app.heard(with.now.ms);
        with.redraw_if(changed);
    }

    fn follow(&mut self, with: &mut With<'_>) {
        let changed = self
            .app
            .follow(with.wants, with.scale(), &*with.calls, with.now.ms);
        with.redraw_if(changed);
    }

    /// A sentence about something that went wrong has been there long
    /// enough: `follow`, which comes next, takes it away.
    fn due(&self) -> Option<u64> {
        self.app.due()
    }

    fn drawn(&mut self, with: &mut With<'_>) {
        let changed = self.app.settle_live(with.seat(VIDEO));
        with.redraw_if(changed);
    }

    /// The live picture cannot shrink along with the panel.
    fn closing(&mut self, _: &mut With<'_>) {
        self.app.settle_live(None);
    }

    fn hidden(&mut self, _: &mut With<'_>) {
        self.app.release();
    }

    fn changed(&mut self, what: Changed, with: &mut With<'_>) {
        if what == Changed::Windows {
            self.app.set_lang(with.lang());
        }
    }

    fn close(&mut self) {
        self.app.stop();
    }
}

impl Lend for &MediaPart {
    fn fill<'a>(&'a self, models: &mut Models<'a>) {
        self.lend(models);
    }
}

impl Lends for Media {
    type Lent<'a> = &'a MediaPart;

    fn lend(&self) -> &MediaPart {
        &self.app
    }
}
