//! The controls of the player: every one it allows, and none it does not.

use super::super::context::Context;
use super::super::effect::{Effect, Reply};
use super::{MEDIA, playing, sound};
use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::media::{Command, Control, Controls, Repeat, Session};
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::kit::{CHIP, SPACE_WIDE};
use crate::theme::media_page::{
    PLAY as PLAY_SIDE, SKIP, SPEED as SPEED_WIDTH, SPEEDS, TRANSPORT_SPACE, TRANSPORT_SPACE_TIGHT,
};
use crate::ui::{Button, Id, Symbol, Ui, icon_inset};

pub(super) const STOP: Id = MEDIA.child("stop");
pub(super) const SHUFFLE: Id = MEDIA.child("shuffle");
pub(super) const PREVIOUS: Id = MEDIA.child("previous");
pub(super) const REWIND: Id = MEDIA.child("rewind");
pub(super) const PLAY: Id = MEDIA.child("play");
pub(super) const FORWARD: Id = MEDIA.child("forward");
pub(super) const NEXT: Id = MEDIA.child("next");
pub(super) const REPEAT: Id = MEDIA.child("repeat");
pub(super) const SPEED: Id = MEDIA.child("speed");

/// The controls on both sides of play, from the middle outwards. The two
/// of a pair have their places as soon as the player knows one of them,
/// so play stays in the middle and nothing jumps when the last track of a
/// list has no next one.
const PAIRS: [(Control, Control); 4] = [
    (Control::Rewind, Control::FastForward),
    (Control::Previous, Control::Next),
    (Control::Shuffle, Control::Repeat),
    (Control::Stop, Control::Rate),
];

/// How wide the place of a control is.
fn width_of(control: Control) -> f32 {
    match control {
        Control::Rate => SPEED_WIDTH,
        _ => SKIP,
    }
}

/// The places of the controls a player knows, with play in the middle of
/// `row`, from left to right. A row that is longer on the right than the
/// zone moves over.
fn places(row: Rect, controls: Controls) -> Vec<(Control, Rect)> {
    let play = row.centered(Size::new(PLAY_SIDE, PLAY_SIDE));
    let mut places = vec![(Control::Play, play)];
    let (mut left, mut right) = (play.left(), play.right());
    let is_there = |(one, other): &(Control, Control)| controls.has(*one) || controls.has(*other);
    let all = PAIRS.iter().all(is_there);
    for (before, after) in PAIRS.into_iter().filter(is_there) {
        // The outermost two stand a little closer when everything is
        // there, so that it fits.
        let space = if all && after == Control::Rate {
            TRANSPORT_SPACE_TIGHT
        } else {
            TRANSPORT_SPACE
        };
        let place = |left: f32, control| {
            let size = Size::new(width_of(control), SKIP);
            Rect::new(
                left,
                play.center().y - size.height / 2.0,
                size.width,
                size.height,
            )
        };
        left -= space + width_of(before);
        places.push((before, place(left, before)));
        places.push((after, place(right + space, after)));
        right += space + width_of(after);
    }
    let over = (right - row.right())
        .max(0.0)
        .min((left - row.left()).max(0.0));
    for (_, place) in &mut places {
        *place = place.moved(-over, 0.0);
    }
    places.sort_by(|(_, one), (_, other)| one.left().total_cmp(&other.left()));
    places
}

/// How far a row of `controls` reaches, from the middle of play to the
/// left and to the right. Stop counts only when it is there: the speed is
/// often there without it.
fn reach(controls: Controls) -> (f32, f32) {
    let mut places = places(Rect::new(0.0, 0.0, 0.0, 0.0), controls);
    places.retain(|(control, _)| *control != Control::Stop || controls.has(Control::Stop));
    let left = places
        .iter()
        .map(|(_, rect)| rect.left())
        .fold(0.0, f32::min);
    let right = places
        .iter()
        .map(|(_, rect)| rect.right())
        .fold(0.0, f32::max);
    (-left, right)
}

/// Draws the controls in the middle of `row`. With a live picture the
/// players have made room, and the volume stands at the end of this row.
pub(super) fn draw(ui: &mut Ui<'_>, row: Rect, cx: &Context<'_>, session: &Session) -> Result<()> {
    let controls = session.playback().controls;
    let live = cx.models.around.live.is_open();
    let (left, right) = reach(controls);
    let room = if live {
        // From the start of the row, under the words.
        let play = row.left() + left - PLAY_SIDE / 2.0 - icon_inset(SKIP);
        Rect::new(play, row.top(), PLAY_SIDE, row.height())
    } else {
        row
    };
    for (control, place) in places(room, controls) {
        one(ui, place, cx, session, control)?;
    }
    if live {
        sound::compact(ui, row, left + right + SPACE_WIDE, cx)?;
    }
    Ok(())
}

fn one(
    ui: &mut Ui<'_>,
    place: Rect,
    cx: &Context<'_>,
    session: &Session,
    control: Control,
) -> Result<()> {
    let playback = session.playback();
    if control != Control::Play && !playback.controls.has(control) {
        return Ok(());
    }
    let simple = |text: Text| Button::new(text.get(cx.lang));
    let solid = Symbol::Solid;
    let (id, button, symbol) = match control {
        Control::Play if session.play_pause().is_none() => return Ok(()),
        Control::Play => {
            let playing = session.is_playing();
            let name = if playing {
                Text::MediaPause
            } else {
                Text::MediaPlay
            };
            (PLAY, simple(name).second_form(playing), Symbol::PlayPause)
        }
        Control::Stop => (STOP, simple(Text::MediaStop), solid(Icon::Stop)),
        Control::Previous => (PREVIOUS, simple(Text::MediaPrevious), solid(Icon::Previous)),
        Control::Next => (NEXT, simple(Text::MediaNext), solid(Icon::Next)),
        Control::Rewind => (REWIND, simple(Text::MediaRewind), solid(Icon::Rewind)),
        Control::FastForward => (FORWARD, simple(Text::MediaForward), solid(Icon::Forward)),
        Control::Shuffle => {
            let on = playback.shuffle.unwrap_or(false);
            let button = simple(Text::MediaShuffle).toggled(on);
            (SHUFFLE, button, Symbol::Icon(Icon::Shuffle))
        }
        Control::Repeat => {
            let (name, icon) = repeat(playback.repeat);
            let on = !matches!(playback.repeat, None | Some(Repeat::Off));
            (REPEAT, simple(name).toggled(on), Symbol::Icon(icon))
        }
        Control::Rate => return speed(ui, place, cx, playback.rate),
        Control::Pause | Control::TogglePlayPause | Control::Seek => return Ok(()),
    };
    ui.icon_button(id, place, button, symbol)
}

/// What the repeat button says and shows.
const fn repeat(mode: Option<Repeat>) -> (Text, Icon) {
    match mode {
        Some(Repeat::Track) => (Text::MediaRepeatOne, Icon::RepeatOne),
        Some(Repeat::List) => (Text::MediaRepeatAll, Icon::Repeat),
        Some(Repeat::Off) | None => (Text::MediaRepeat, Icon::Repeat),
    }
}

/// A speed as people write it: "1,5\u{d7}".
fn speed_label(lang: Lang, rate: f64) -> String {
    let figure = format!("{}", (rate * 100.0).round() / 100.0);
    match lang {
        Lang::Nl => format!("{}\u{d7}", figure.replace('.', ",")),
        Lang::En => format!("{figure}\u{d7}"),
    }
}

fn speed(ui: &mut Ui<'_>, place: Rect, cx: &Context<'_>, rate: f64) -> Result<()> {
    let label = speed_label(cx.lang, rate);
    let chip = place.centered(Size::new(place.width(), CHIP));
    let button = Button::new(&label).detail(Text::MediaSpeed.get(cx.lang));
    ui.small_button(SPEED, chip, button)
}

/// The next of the speeds the button goes round.
fn next_speed(rate: f64) -> f64 {
    let faster = SPEEDS
        .into_iter()
        .find(|speed| *speed > rate + f64::EPSILON);
    faster.unwrap_or(SPEEDS[0])
}

/// What the button `id` asks of `session`.
fn wanted(id: Id, session: &Session) -> Option<Command> {
    let playback = session.playback();
    let command = match id {
        PLAY => session.play_pause()?,
        STOP => Command::Stop,
        PREVIOUS => Command::Previous,
        NEXT => Command::Next,
        REWIND => Command::Rewind,
        FORWARD => Command::FastForward,
        SHUFFLE => Command::Shuffle(!playback.shuffle.unwrap_or(false)),
        REPEAT => Command::Repeat(match playback.repeat {
            Some(Repeat::List) => Repeat::Track,
            Some(Repeat::Track) => Repeat::Off,
            Some(Repeat::Off) | None => Repeat::List,
        }),
        SPEED => Command::Rate(next_speed(playback.rate)),
        _ => return None,
    };
    // What the session stopped allowing since the frame is not sent.
    playback.controls.allows(command).then_some(command)
}

/// A button was used. Returns whether it is one of the controls.
pub(super) fn act(id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
    let all = [
        STOP, SHUFFLE, PREVIOUS, REWIND, PLAY, FORWARD, NEXT, REPEAT, SPEED,
    ];
    if !all.contains(&id) {
        return false;
    }
    let asked = playing(cx).and_then(|session| Some((session.id(), wanted(id, session)?)));
    if let Some((session, command)) = asked {
        reply.ask(Effect::Media { session, command });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::media_page::MIDDLE_WIDTH;

    fn overlap(a: Rect, b: Rect) -> bool {
        a.left() < b.right() && b.left() < a.right()
    }

    #[test]
    fn every_control_has_its_own_place_inside_the_zone() {
        let all: Controls = PAIRS.iter().flat_map(|(a, b)| [*a, *b]).collect();
        let row = Rect::new(168.0, 120.0, MIDDLE_WIDTH, 32.0);
        let places = places(row, all);
        assert_eq!(places.len(), 9);
        for (at, (control, rect)) in places.iter().enumerate() {
            assert!(rect.left() >= row.left() && rect.right() <= row.right());
            for (_, other) in &places[at + 1..] {
                assert!(!overlap(*rect, *other), "{control:?}");
            }
        }
    }

    #[test]
    fn a_player_with_one_of_a_pair_keeps_room_for_the_other() {
        let next: Controls = [Control::Play, Control::Next].into_iter().collect();
        let both: Controls = [Control::Next, Control::Previous].into_iter().collect();
        let row = Rect::new(0.0, 0.0, 320.0, 32.0);
        assert_eq!(places(row, next), places(row, both));
        // Without either, what lies further out moves in.
        let shuffle: Controls = [Control::Shuffle].into_iter().collect();
        assert_eq!(places(row, shuffle)[0].1, places(row, both)[0].1);
        assert_eq!(places(row, Controls::NONE).len(), 1);
    }

    #[test]
    fn the_speed_goes_round_and_reads_as_people_write_it() {
        assert_eq!(next_speed(1.0), 1.25);
        assert_eq!(next_speed(2.0), 0.5);
        assert_eq!(next_speed(1.1), 1.25);
        assert_eq!(speed_label(Lang::Nl, 1.25), "1,25\u{d7}");
        assert_eq!(speed_label(Lang::En, 1.0), "1\u{d7}");
    }
}
