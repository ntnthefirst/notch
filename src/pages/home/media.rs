//! What plays, on the home page, with the picture of it, the app it plays
//! in, and the buttons the app allows.

use super::super::context::{AppMark, Context};
use super::super::effect::{Effect, Reply};
use super::super::layout::{Row, stack, stacked_height};
use super::super::shared::{ARTWORK as SHARED_ARTWORK, Place};
use super::super::text;
use super::{HOME, glow};
use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::media::{Command, Media, Session, Status as Playing};
use crate::render::Result;
use crate::strings::Text;
use crate::theme::home::{
    ARTWORK, ARTWORK_COMPACT, ARTWORK_GAP, ARTWORK_LARGE, ARTWORK_RADIUS, COMPACT_TEXT_FROM,
    CONTROLS_GAP, GLOW_RADIUS, GLOW_RADIUS_LARGE, HINT_GAP, HINT_LINES, PLAY as PLAY_SIDE, SKIP,
    TITLE_LINES, TRANSPORT_SPACE, WORDS_LEAST,
};
use crate::theme::typography::{BODY, CAPTION, TITLE};
use crate::ui::{Button, Id, Image, Label, Picture, Symbol, Tone, Ui};

const NOTHING: Id = HOME.child("nothing-playing");
const HINT: Id = HOME.child("nothing-playing-hint");
const GLOW: Id = HOME.child("glow");
const TITLE_ID: Id = HOME.child("playing-title");
const ARTIST: Id = HOME.child("playing-artist");
pub(super) const PREVIOUS: Id = HOME.child("previous");
pub(super) const PLAY: Id = HOME.child("play");
pub(super) const NEXT: Id = HOME.child("next");

/// The session the zone is about: the one the media model puts first,
/// unless its app has closed what it played.
pub(super) fn playing<'a>(cx: &Context<'a>) -> Option<&'a Session> {
    let session = cx.models.media.and_then(Media::current)?;
    (session.playback().status != Playing::Closed).then_some(session)
}

/// Where the parts stand in a zone.
struct Places {
    art: Rect,
    words: Rect,
    buttons: Rect,
    glow: f32,
}

impl Places {
    /// The artwork with the words beside it and the buttons under both; in
    /// a wide zone as large as the zone is high, with both beside it.
    fn new(ui: &Ui<'_>, zone: Rect) -> Self {
        // Large text needs the room more than the picture does.
        let compact = ui.typesetter().text_scale() >= COMPACT_TEXT_FROM;
        if !compact && zone.width() >= ARTWORK_LARGE + ARTWORK_GAP + WORDS_LEAST {
            let (art, rest) = zone.split_left(ARTWORK_LARGE, ARTWORK_GAP);
            let (words, buttons) = rest.split_bottom(PLAY_SIDE, CONTROLS_GAP);
            return Self {
                art: Rect::new(
                    art.left(),
                    art.top(),
                    ARTWORK_LARGE,
                    ARTWORK_LARGE.min(art.height()),
                ),
                words,
                buttons,
                glow: GLOW_RADIUS_LARGE,
            };
        }
        let (top, buttons) = zone.split_bottom(PLAY_SIDE, CONTROLS_GAP);
        let side = if compact { ARTWORK_COMPACT } else { ARTWORK };
        let (art, words) = top.split_left(side, ARTWORK_GAP);
        Self {
            art: Rect::new(art.left(), art.top(), side, side.min(top.height())),
            words,
            buttons,
            glow: GLOW_RADIUS,
        }
    }
}

pub(super) fn draw(ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
    let Places {
        art,
        words,
        buttons,
        glow: reach,
    } = Places::new(ui, place.area());
    let Some(session) = playing(cx) else {
        return nothing(ui, art, words, cx);
    };
    let track = session.track();
    let title = if track.title.is_empty() {
        Text::MediaUntitled.get(cx.lang)
    } else {
        track.title.as_str()
    };
    // The light goes on and off with the music, and only once the picture
    // has arrived.
    let shines = session.is_playing() && !place.is_travelling();
    let lit = ui.levels(GLOW, shines).on;
    if let Picture::Ready(pixels) = cx.models.artwork {
        glow::draw(ui, place.body(), art, pixels, reach, lit)?;
    }
    let image = Image::new(title, cx.models.artwork)
        .radius(ARTWORK_RADIUS)
        .fallback(Icon::Music);
    let source = cx.models.media_app.map(|app| {
        let source = Text::MediaSource.get(cx.lang);
        (format!("{source} {}", app.name), app.tile)
    });
    let mark = source.as_ref().map(|(name, tile)| AppMark { name, tile });
    place.picture(ui, SHARED_ARTWORK, art, image, mark)?;
    names(ui, words, title, &track.artist)?;
    transport(ui, buttons, session, cx)
}

/// Nothing plays: the same places, with a quiet surface where the picture
/// will be, so nothing moves when the music starts.
fn nothing(ui: &mut Ui<'_>, art: Rect, words: Rect, cx: &Context<'_>) -> Result<()> {
    let title = Text::MediaNothing.get(cx.lang);
    let hint = Text::MediaNothingHint.get(cx.lang);
    let image = Image::new(title, Picture::Missing)
        .radius(ARTWORK_RADIUS)
        .fallback(Icon::Music);
    ui.image(NOTHING, art, image)?;
    let (title_style, hint_style) = (text::name(ui, TITLE), text::name(ui, CAPTION));
    let title_lines = text::lines(ui, title, title_style, words.width(), TITLE_LINES)?;
    let hint_lines = text::lines(ui, hint, hint_style, words.width(), HINT_LINES)?;
    let title_height = title_lines as f32 * text::line(ui, title_style);
    let hint_height = hint_lines as f32 * text::line(ui, hint_style);
    let rows = [
        Row::new(title_height, 0.0, 0),
        Row::new(hint_height, HINT_GAP, 1),
    ];
    let height = stacked_height(&stack(words, rows));
    let middle = words.centered(Size::new(words.width(), height));
    let [first, second] = stack(ui.snap_rect(middle), rows);
    if let Some(rect) = first {
        let label = Label::new(title).style(title_style).lines(title_lines);
        ui.label(rect, label.tone(Tone::Secondary).id(TITLE_ID))?;
    }
    if let Some(rect) = second {
        let label = Label::new(hint).style(hint_style).lines(hint_lines);
        ui.label(rect, label.tone(Tone::Tertiary).id(HINT))?;
    }
    Ok(())
}

/// Title and artist beside the artwork, together in the middle of its
/// height.
fn names(ui: &mut Ui<'_>, words: Rect, title: &str, artist: &str) -> Result<()> {
    let (title_style, artist_style) = (text::name(ui, TITLE), text::name(ui, BODY));
    let title_line = text::line(ui, title_style);
    let artist_line = if artist.is_empty() {
        0.0
    } else {
        text::line(ui, artist_style)
    };
    // The artist always shows; the title gets the lines that are left.
    let room = ((words.height() - artist_line) / title_line)
        .floor()
        .max(1.0);
    let most = TITLE_LINES.min(room as u32);
    let lines = text::lines(ui, title, title_style, words.width(), most)?;
    let title_height = lines as f32 * title_line;
    let block = title_height + artist_line;
    let top = ui.snap(words.top() + ((words.height() - block) / 2.0).max(0.0));
    let title_rect = Rect::new(words.left(), top, words.width(), title_height);
    let label = Label::new(title)
        .style(title_style)
        .lines(most)
        .id(TITLE_ID);
    ui.label(title_rect, label)?;
    if !artist.is_empty() {
        let rect = Rect::new(
            words.left(),
            title_rect.bottom(),
            words.width(),
            artist_line,
        );
        let label = Label::new(artist)
            .style(artist_style)
            .tone(Tone::Secondary)
            .id(ARTIST);
        ui.label(rect, label)?;
    }
    Ok(())
}

/// The three places of the transport row, in the middle of `row`, with
/// play as the largest. Each button has its place whether the others are
/// there or not, so nothing jumps when a track allows less.
fn places(row: Rect) -> [Rect; 3] {
    let play = row.centered(Size::new(PLAY_SIDE, PLAY_SIDE));
    let step = (PLAY_SIDE + SKIP) / 2.0 + TRANSPORT_SPACE;
    let skip = play.centered(Size::new(SKIP, SKIP));
    [skip.moved(-step, 0.0), play, skip.moved(step, 0.0)]
}

/// Previous, play or pause, next: each only when the session takes it.
fn transport(ui: &mut Ui<'_>, row: Rect, session: &Session, cx: &Context<'_>) -> Result<()> {
    let [previous, play, next] = places(row);
    let controls = session.playback().controls;
    if controls.allows(Command::Previous) {
        let button = Button::new(Text::MediaPrevious.get(cx.lang));
        ui.icon_button(PREVIOUS, previous, button, Symbol::Solid(Icon::Previous))?;
    }
    if session.play_pause().is_some() {
        let playing = session.is_playing();
        let name = if playing {
            Text::MediaPause
        } else {
            Text::MediaPlay
        };
        let button = Button::new(name.get(cx.lang)).second_form(playing);
        ui.icon_button(PLAY, play, button, Symbol::PlayPause)?;
    }
    if controls.allows(Command::Next) {
        let button = Button::new(Text::MediaNext.get(cx.lang));
        ui.icon_button(NEXT, next, button, Symbol::Solid(Icon::Next))?;
    }
    Ok(())
}

/// A button of this zone was used. Returns whether `id` is one of them.
pub(super) fn act(id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
    let wanted: fn(&Session) -> Option<Command> = match id {
        id if id == PREVIOUS => |_| Some(Command::Previous),
        id if id == NEXT => |_| Some(Command::Next),
        id if id == PLAY => Session::play_pause,
        _ => return false,
    };
    // What the session stopped allowing since the frame is not sent.
    let asked = playing(cx).and_then(|session| {
        let command = wanted(session)?;
        let allowed = session.playback().controls.allows(command);
        allowed.then_some((session.id(), command))
    });
    if let Some((session, command)) = asked {
        reply.ask(Effect::Media { session, command });
    }
    true
}
