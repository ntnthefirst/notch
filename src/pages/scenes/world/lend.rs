//! Lending the world to a page: the context of one frame.

use super::reminder::Remembered;
use super::{Calendars, World};
use crate::appicons::{Tile, icon_pixels};
use crate::calendar::agenda::Agenda;
use crate::dev::sample::Moment;
use crate::media::source;
use crate::pages::calendar::Planner;
use crate::pages::calls::CallsState;
use crate::pages::media::{Around, Player};
use crate::pages::scenes::clip_world::ClipWorld;
use crate::pages::scenes::mail_world::MailWorld;
use crate::pages::scenes::notes_world::NotesWorld;
use crate::pages::scenes::player;
use crate::pages::scenes::tray_world::TrayWorld;
use crate::pages::{AppMark, CalendarState, Context, Models};
use crate::theme::clock::SECOND_MS;
use crate::theme::kit::CARET_BLINK;
use crate::theme::media_page::PLAYER_TILE;
use crate::theme::pages::APP_MARK;
use crate::ui::{Env, Picture};
use crate::widgets::board::Board;

fn has_widgets(board: &Board) -> bool {
    !board.cards.is_empty() || !board.broken.is_empty()
}

impl World {
    fn artwork(&self) -> Picture<'_> {
        let session = self
            .media
            .as_ref()
            .and_then(|sample| sample.media.current());
        let wanted = session.and_then(|session| session.track().artwork);
        let cover = wanted.and_then(|id| self.covers.iter().find(|(known, _)| *known == id.0));
        match cover {
            Some((_, pixels)) if self.has_artwork => Picture::Ready(pixels),
            Some(_) => Picture::Loading,
            None => Picture::Missing,
        }
    }

    /// The app behind every session, with the stand-in for its icon.
    fn players(&self, scale: f32) -> Vec<Player> {
        let sessions = self.media.iter().flat_map(|sample| sample.media.sessions());
        let tile = Tile::Icon(player::icon(icon_pixels(PLAYER_TILE, scale)));
        sessions
            .map(|session| Player {
                session: session.id(),
                name: source::name(session.app_id()),
                tile: tile.clone(),
            })
            .collect()
    }

    fn planner<'a>(&'a self, months: &'a Agenda<'a>) -> Option<Planner<'a>> {
        (self.calendars != Calendars::Loading).then_some(Planner {
            agenda: months,
            zone: &self.zone,
            order: Moment::entry_context().order,
            calendars: &self.listed,
            notice: self.notice,
            sync: self.sync,
        })
    }

    fn calls(&self) -> CallsState<'_> {
        CallsState {
            microphone: self.microphone,
            mirror: self.mirror.as_ref(),
            camera_trouble: self.camera_trouble,
            trouble: self.call_trouble,
            picture_trouble: self.picture_trouble,
        }
    }

    fn calendar_state<'a>(&self, agenda: &'a Agenda<'a>) -> CalendarState<'a> {
        match self.calendars {
            Calendars::None => CalendarState::None,
            Calendars::Loading => CalendarState::Loading,
            Calendars::Ready(failure) => CalendarState::Ready { agenda, failure },
        }
    }

    /// Lends the world to `draw` as the context of one frame.
    pub fn lend<T>(&self, scale: f32, draw: impl FnOnce(&Context<'_>) -> T) -> T {
        let agenda = self.calendar.agenda();
        let calendar = self.calendar_state(&agenda);
        let months = self.plan.agenda();
        let tile = Tile::Icon(player::icon(icon_pixels(APP_MARK, scale)));
        let levels = self.media.as_ref().map(|sample| sample.levels.as_slice());
        let players = self.players(scale);
        let cx = Context {
            env: Env {
                scale,
                now: self.now_ms() as f64 / SECOND_MS as f64,
                pace: self.pace,
                palette: &self.palette,
                caret_blink: Some(CARET_BLINK),
            },
            lang: self.lang,
            regional: Default::default(),
            wall: self.wall(),
            models: Models {
                media: self.media.as_ref().map(|sample| &sample.media),
                artwork: self.artwork(),
                media_app: self.media.as_ref().map(|_| AppMark {
                    name: "Spotify",
                    tile: &tile,
                    go: false,
                }),
                windows: &self.windows,
                waveform: levels,
                sound: self.sound,
                calendar,
                call: self.call.as_ref(),
                focus: self.focus.as_ref(),
                timer: self.timer.as_ref(),
                around: Around {
                    players: &players,
                    output: self.output.as_deref(),
                    trouble: self.trouble.as_deref(),
                    blind: self.blind,
                    live: self.live.lend(),
                },
                planner: self.planner(&months),
                tray: self.tray.as_ref().map(TrayWorld::lend),
                clipboard: self.clipboard.as_ref().map(ClipWorld::lend),
                notes: self.notes.as_ref().map(NotesWorld::lend),
                notifications: self.notifications.as_ref().map(|listed| listed.state()),
                calls: self.calls(),
                widgets: self.widgets.as_ref(),
                ai: self.ai.as_ref(),
                focus_board: self.focus_board.as_ref(),
                system: self.system.as_ref(),
                reminder: self.reminder.as_ref().map(Remembered::lend),
                notice: self.smart_notice(),
                offers: self.offers(),
                widgets_there: self.widgets.as_ref().is_some_and(has_widgets),
                has_notifications: self
                    .notifications
                    .as_ref()
                    .is_some_and(|listed| listed.center.count() > 0),
                home: self.home,
                mail: self.mail.as_ref().map(MailWorld::lend),
                newer_version: self.newer_version,
            },
        };
        draw(&cx)
    }
}
