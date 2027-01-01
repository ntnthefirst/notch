//! The players there are, the output they play on, and how loud that is.

use super::super::context::{Context, Sound};
use super::super::effect::{Effect, Reply};
use super::super::input::Wheel;
use super::super::text;
use super::{MEDIA, MediaEffect, Player};
use crate::appicons;
use crate::geometry::{Rect, Size};
use crate::goto::{self, AppTarget};
use crate::icons::Icon;
use crate::media::{Media, Session, SessionId};
use crate::motion::Pace;
use crate::pages::badge;
use crate::render::Painter;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::kit::{ICON, ROW_GAP, ROW_PAD};
use crate::theme::media_page::{
    PLAYER_PAD, PLAYER_ROW, PLAYER_TILE, VOLUME as VOLUME_ROW, VOLUME_GAP, VOLUME_SPACE,
    VOLUME_WIDTH,
};
use crate::theme::small::VOLUME_LOUD;
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::layout::stacked_row;
use crate::ui::{Button, Id, Label, Role, Row, Scroll, Slider, Symbol, Tone, Ui};

/// The lines of the sentence that there is no output.
const SENTENCE_LINES: u32 = 2;

const LIST: Id = MEDIA.child("players");
const LIST_VIEW: Id = MEDIA.child("players-view");
const PLAYER: Id = MEDIA.child("player");
pub(super) const OUTPUT: Id = MEDIA.child("output");
pub(super) const MUTE: Id = MEDIA.child("mute");
pub(super) const VOLUME: Id = MEDIA.child("volume");

/// The list of players: how far it is scrolled, and which player it was
/// last scrolled to.
#[derive(Debug, Default)]
pub(super) struct List {
    scroll: Scroll,
    shown: Option<SessionId>,
}

impl List {
    /// Brings the player the page is about into view when it becomes
    /// another one. The user is free to scroll away from it.
    fn follow(&mut self, ui: &Ui<'_>, area: Rect, height: f32, cx: &Context<'_>) {
        let players = cx.models.around.players;
        let current = cx.models.media.and_then(Media::current).map(Session::id);
        if current == self.shown {
            return;
        }
        let at = players
            .iter()
            .position(|about| Some(about.session) == current);
        let Some(index) = at else {
            return;
        };
        let (now, env) = (cx.env.now, &cx.env);
        // The first time it is simply there.
        let pace = if self.shown.is_some() {
            env.pace
        } else {
            Pace::Reduced
        };
        self.shown = current;
        let (view, top) = (ui.snap_rect(area).height(), index as f32 * height);
        self.scroll
            .set_extent(height * players.len() as f32, view, now, pace);
        // In the middle, clear of the fade at both ends.
        let around = ((view - height) / 2.0).max(0.0);
        self.scroll
            .reveal(top - around, top + height + around, now, pace);
    }

    /// Lets go of where it was, for when the page is hidden.
    pub(super) fn forget(&mut self) {
        *self = Self::default();
    }
}

/// The row of a player.
pub(super) const fn player(session: SessionId) -> Id {
    PLAYER.item(session.0)
}

/// Draws the zone: the players from the top, the output and the volume
/// at the bottom.
pub(super) fn draw(ui: &mut Ui<'_>, area: Rect, cx: &Context<'_>, list: &mut List) -> Result<()> {
    let bottom = match cx.models.sound {
        Some(_) => VOLUME_ROW,
        // Room for the sentence that there is nothing to play on.
        None => SENTENCE_LINES as f32 * text::line(ui, text::frame(ui, CAPTION)),
    };
    let (rest, volume) = area.split_bottom(bottom, VOLUME_GAP);
    let height = PLAYER_ROW.max(text::line(ui, BODY) + 2.0 * PLAYER_PAD);
    let (rows, output) = rest.split_bottom(height, VOLUME_GAP);
    players(ui, rows, height, cx, list)?;
    self::output(ui, output, cx)?;
    level(ui, volume, cx)
}

fn players(
    ui: &mut Ui<'_>,
    area: Rect,
    height: f32,
    cx: &Context<'_>,
    list: &mut List,
) -> Result<()> {
    let players = cx.models.around.players;
    if players.is_empty() {
        return Ok(());
    }
    list.follow(ui, area, height, cx);
    let name = Text::MediaPlayers.get(cx.lang);
    let length = height * players.len() as f32;
    ui.scroll_area(
        LIST_VIEW,
        area,
        name,
        &mut list.scroll,
        length,
        |ui, content| {
            ui.group(LIST, Role::List, content, name, |ui| {
                for (index, player) in players.iter().enumerate() {
                    let rect = stacked_row(content, height, 0.0, index);
                    one(ui, rect, cx, player)?;
                }
                Ok(())
            })
        },
    )
}

fn one(ui: &mut Ui<'_>, rect: Rect, cx: &Context<'_>, about: &Player) -> Result<()> {
    let media = cx.models.media;
    let current = media.and_then(Media::current);
    let session = media.and_then(|media| media.session(about.session));
    let title = session.map_or("", |session| session.track().title.as_str());
    let mut row = Row::new(&about.name)
        .leading(PLAYER_TILE)
        .detail(title)
        .selected(current.is_some_and(|current| current.id() == about.session));
    // Large text needs the room of the mark for the name.
    let words = rect.width() - 2.0 * (ROW_PAD + ROW_GAP) - PLAYER_TILE - ICON;
    let has_room = text::width(ui, &about.name, BODY)? <= words;
    if has_room && session.is_some_and(|session| session.is_playing()) {
        row = row.accessory(Icon::Waveform);
    }
    let slots = ui.row(player(about.session), rect, row)?;
    let tile = slots.leading.centered(Size::new(PLAYER_TILE, PLAYER_TILE));
    let tile = ui.snap_rect(tile);
    let light = ui.palette().is_light();
    let paint = |painter: &Painter<'_>| {
        appicons::paint(painter, &about.tile, tile.origin, PLAYER_TILE, light)
    };
    // The button lies on the row, so the row is drawn first.
    if session.is_some_and(|session| goto::reachable(session.app_id(), cx.models.windows)) {
        let name = badge::label(cx.lang, &about.name);
        return badge::draw(ui, badge::id(player(about.session)), tile, &name, paint);
    }
    paint(ui.painter())
}

/// What a press on `id` asks for, when it is the tile of a player: its
/// window, with the song it plays, if there is one.
fn goes(id: Id, cx: &Context<'_>) -> Option<Effect> {
    let mut players = cx.models.around.players.iter();
    let about = players.find(|about| badge::id(player(about.session)) == id)?;
    let session = cx.models.media?.session(about.session)?;
    let target = AppTarget::titled(session.app_id(), &session.track().title);
    Some(Effect::GoToApp(target))
}

/// What people call an output: `Speakers`, of `Speakers (Maker of the
/// chip)`, which is what Windows says.
fn short(name: &str) -> &str {
    match name.split_once(" (") {
        Some((first, _)) if !first.trim().is_empty() => first.trim(),
        _ => name,
    }
}

/// The output that plays. Windows lets only the user change it, so a
/// click opens the place where that is done.
fn output(ui: &mut Ui<'_>, rect: Rect, cx: &Context<'_>) -> Result<()> {
    let Some(name) = cx.models.around.output else {
        return Ok(());
    };
    let name = match name {
        "" => Text::MediaOutput.get(cx.lang),
        name => short(name),
    };
    let row = Row::new(name)
        .icon(Icon::Speaker)
        .leading(PLAYER_TILE)
        .detail(Text::MediaChooseOutput.get(cx.lang));
    ui.row(OUTPUT, rect, row)?;
    Ok(())
}

/// Mute and the slider, or why there is nothing to turn.
fn level(ui: &mut Ui<'_>, row: Rect, cx: &Context<'_>) -> Result<()> {
    let Some(sound) = cx.models.sound else {
        let label = Label::new(Text::SoundNoOutput.get(cx.lang))
            .style(text::frame(ui, CAPTION))
            .tone(Tone::Tertiary)
            .lines(SENTENCE_LINES);
        ui.label(row, label.id(VOLUME))?;
        return Ok(());
    };
    let (button, slider) = row.split_left(VOLUME_ROW, VOLUME_SPACE);
    mute(ui, button, cx, sound)?;
    ui.slider(
        VOLUME,
        slider,
        Slider::new(Text::MediaVolume.get(cx.lang), sound.volume),
    )
}

/// The volume at the end of `row`, of which the first `taken` DIPs are
/// for something else: all of it when it fits, otherwise mute alone.
pub(super) fn compact(ui: &mut Ui<'_>, row: Rect, taken: f32, cx: &Context<'_>) -> Result<()> {
    let Some(sound) = cx.models.sound else {
        return Ok(());
    };
    let whole = VOLUME_ROW + VOLUME_SPACE + VOLUME_WIDTH;
    let centered = row.centered(Size::new(row.width(), VOLUME_ROW));
    if taken + whole <= row.width() {
        return level(ui, centered.split_right(whole, 0.0).1, cx);
    }
    mute(ui, centered.split_right(VOLUME_ROW, 0.0).1, cx, sound)
}

fn mute(ui: &mut Ui<'_>, rect: Rect, cx: &Context<'_>, sound: Sound) -> Result<()> {
    let icon = if sound.muted {
        Icon::VolumeMute
    } else if sound.volume <= 0.0 {
        Icon::VolumeNone
    } else if sound.volume < VOLUME_LOUD {
        Icon::VolumeLow
    } else {
        Icon::VolumeHigh
    };
    let name = if sound.muted {
        Text::MediaUnmute
    } else {
        Text::MediaMute
    };
    let button = Button::new(name.get(cx.lang));
    ui.icon_button(MUTE, rect, button, Symbol::Solid(icon))
}

/// A button or a row was used.
pub(super) fn act(id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) {
    if let Some(effect) = goes(id, cx) {
        return reply.ask(effect);
    }
    let effect = match id {
        MUTE => match cx.models.sound {
            Some(sound) => Effect::SetMuted(!sound.muted),
            None => return,
        },
        OUTPUT => Effect::MediaPage(MediaEffect::ChooseOutput),
        _ => {
            let mut players = cx.models.around.players.iter();
            match players.find(|about| player(about.session) == id) {
                Some(about) => Effect::MediaPage(MediaEffect::Choose(about.session)),
                None => return,
            }
        }
    };
    reply.ask(effect);
}

/// The slider was moved. Turning the volume is asking for sound.
pub(super) fn adjust(volume: f32, cx: &Context<'_>, reply: &mut Reply<'_>) {
    let Some(sound) = cx.models.sound else {
        return;
    };
    if sound.muted && volume > sound.volume {
        reply.ask(Effect::SetMuted(false));
    }
    if volume != sound.volume {
        reply.ask(Effect::SetVolume(volume));
    }
}

/// The wheel over the list of players.
pub(super) fn wheel(wheel: Wheel, list: &mut List, cx: &Context<'_>, reply: &Reply<'_>) -> bool {
    let area = reply.kit.frame().scroll_area_at(wheel.at);
    area.is_some_and(|area| area.id == LIST_VIEW) && wheel.scroll(&mut list.scroll, cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_output_goes_by_its_own_name() {
        assert_eq!(short("Luidsprekers (Realtek(R) Audio)"), "Luidsprekers");
        assert_eq!(short("LG ULTRAWIDE"), "LG ULTRAWIDE");
        assert_eq!(
            short(" (NVIDIA High Definition Audio)"),
            " (NVIDIA High Definition Audio)"
        );
    }
}
