//! The media page: what plays, large, with everything its player lets the
//! user do; the other players; and how loud it is. When a window plays a
//! video it can show live in the place of the artwork.

mod around;
mod effect;
mod live;
mod sound;
mod timeline;
mod transport;
mod wave;
mod words;

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

pub use around::{Around, Live, Player};
pub use effect::MediaEffect;
pub use live::VIDEO;

use super::context::{AppMark, Context};
use super::effect::{Effect, Reply};
use super::home::glow;
use super::input::Loose;
use super::layout::hairline_between;
use super::page::{Page, PageId, Want, Wants};
use super::shared::{self, ARTWORK as SHARED_ARTWORK, Place};
use crate::geometry::{Point, Rect};
use crate::icons::Icon;
use crate::media::{Kind, Media as Model, Session, Status as Playing};
use crate::render::Result;
use crate::strings::Text;
use crate::theme::media_page::{
    ARTWORK, ARTWORK_GAP, ARTWORK_RADIUS, GLOW_RADIUS, LIVE_WIDTH, PLAY, SOUND_WIDTH, TRANSPORT_GAP,
};
use crate::theme::pages::ZONE_GAP;
use crate::ui::{Action, Id, Image, Picture, Status, Ui};

/// Every element of the page is named under this.
const MEDIA: Id = Id::new("media");

const GLOW: Id = MEDIA.child("glow");
const NOTHING: Id = MEDIA.child("nothing-playing");
const TROUBLE: Id = MEDIA.child("trouble");
const RETRY: Id = MEDIA.child("retry");

/// The media page. It keeps what belongs to the hand of the user: where
/// the list of players stands, and what a drag started from.
#[derive(Debug, Default)]
pub struct MediaPage {
    players: sound::List,
    /// Where the timeline was when the user took hold of it, in seconds.
    held: Option<f32>,
    /// Where the pointer last was in a drag over the live picture.
    dragged: Option<Point>,
}

/// The session the page is about: the one the media model puts first,
/// unless its app has closed what it played.
fn playing<'a>(cx: &Context<'a>) -> Option<&'a Session> {
    let session = cx.models.media.and_then(Model::current)?;
    (session.playback().status != Playing::Closed).then_some(session)
}

/// What `session` plays, for the user.
fn title_of<'a>(session: &'a Session, cx: &Context<'_>) -> &'a str {
    match session.track().title.as_str() {
        "" => Text::MediaUntitled.get(cx.lang),
        title => title,
    }
}

impl Page for MediaPage {
    fn id(&self) -> PageId {
        PageId::Media
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        let session = playing(cx);
        // The live picture takes the place of the artwork and the room of
        // the players.
        if let Some(session) = session.filter(|_| cx.models.around.live.is_open()) {
            let (frame, rest) = place.area().split_left(LIVE_WIDTH, ARTWORK_GAP);
            live::draw(ui, frame, cx, session)?;
            return beside(ui, rest, cx, session);
        }
        let [art, middle, right] = zones(place.area());
        hairline_between(ui, middle, right);
        match session {
            Some(session) => {
                artwork(ui, place, art, cx, session)?;
                beside(ui, middle, cx, session)?;
            }
            None => nothing(ui, art, middle, cx)?,
        }
        sound::draw(ui, right, cx, &mut self.players)
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        match action {
            Action::Activate(id) => {
                if id == RETRY {
                    reply.ask(Effect::MediaPage(MediaEffect::Retry));
                } else if !transport::act(id, cx, reply) && !live::act(id, cx, reply) {
                    sound::act(id, cx, reply);
                }
            }
            Action::Adjust { id, value, done } if id == timeline::TIMELINE => {
                timeline::adjust(&mut self.held, value, done, cx, reply);
            }
            Action::Adjust { id, value, .. } if id == sound::VOLUME => {
                sound::adjust(value, cx, reply);
            }
            Action::Point { id, pointed } if id == VIDEO => {
                live::drag(&mut self.dragged, pointed, cx, reply);
            }
            _ => {}
        }
    }

    fn loose(&mut self, input: Loose, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        match input {
            Loose::Wheel(wheel) => {
                live::wheel(wheel, cx, reply) || sound::wheel(wheel, &mut self.players, cx, reply)
            }
            Loose::Key(stroke) => live::key(stroke, cx, reply),
            Loose::Text(_) => false,
        }
    }

    fn hidden(&mut self) {
        self.players.forget();
        self.held = None;
        self.dragged = None;
    }

    fn wants(&self, cx: &Context<'_>) -> Wants {
        let wants = Wants::NONE.with(Want::Players);
        match playing(cx) {
            // While nothing plays there is nothing to listen to.
            Some(session) if session.is_playing() => wants.with(Want::Artwork).with(Want::Spectrum),
            Some(_) => wants.with(Want::Artwork),
            None => wants,
        }
    }
}

/// The artwork, the words with the controls, and the players with the
/// volume.
fn zones(area: Rect) -> [Rect; 3] {
    let (main, right) = area.split_right(SOUND_WIDTH, 2.0 * ZONE_GAP);
    let (art, middle) = main.split_left(ARTWORK, ARTWORK_GAP);
    // A square: below it the tile of the app has its corner.
    let art = Rect::new(
        art.left(),
        art.top(),
        art.width(),
        art.height().min(ARTWORK),
    );
    [art, middle, right]
}

/// The artwork with its light on the shell.
fn artwork(
    ui: &mut Ui<'_>,
    place: &mut Place<'_>,
    art: Rect,
    cx: &Context<'_>,
    session: &Session,
) -> Result<()> {
    let shines = session.is_playing() && !place.is_travelling();
    let lit = ui.levels(GLOW, shines).on;
    if let Picture::Ready(pixels) = cx.models.artwork {
        glow::draw(ui, place.body(), art, pixels, GLOW_RADIUS, lit)?;
    }
    let image = Image::new(title_of(session, cx), cx.models.artwork)
        .radius(ARTWORK_RADIUS)
        .fallback(match session.playback().kind {
            Kind::Video => Icon::Video,
            _ => Icon::Music,
        });
    let source = shared::player_mark(cx);
    let mark = source.as_ref().map(|(name, tile, go)| AppMark {
        name,
        tile,
        go: *go,
    });
    place.picture(ui, SHARED_ARTWORK, art, image, mark)
}

/// Everything beside the picture: what it is and the buttons for the live
/// picture at the top, the controls at the bottom, and between them the
/// timeline and the waveform, which takes the room that is left. Drawn from
/// the top down, because that is the way the Tab key goes.
fn beside(ui: &mut Ui<'_>, area: Rect, cx: &Context<'_>, session: &Session) -> Result<()> {
    let (rest, buttons) = area.split_bottom(PLAY, TRANSPORT_GAP);
    let (rest, line) = timeline::split(rest, cx, session);
    let left = words::draw(ui, rest, cx, session)?;
    match cx.models.around.trouble {
        Some(sentence) => words::trouble(ui, left, sentence)?,
        None => wave::draw(ui, left, cx, session),
    }
    if let Some(row) = line {
        timeline::draw(ui, row, cx, session)?;
    }
    transport::draw(ui, buttons, cx, session)
}

/// Nothing plays: a quiet surface where the picture will be, so nothing
/// moves when the music starts. When the players cannot be seen at all,
/// the sentence that says so and a way to try again.
fn nothing(ui: &mut Ui<'_>, art: Rect, middle: Rect, cx: &Context<'_>) -> Result<()> {
    let title = Text::MediaNothing.get(cx.lang);
    let image = Image::new(title, Picture::Missing)
        .radius(ARTWORK_RADIUS)
        .fallback(Icon::Music);
    ui.image(NOTHING, art, image)?;
    let around = cx.models.around;
    let status = match around.trouble {
        Some(sentence) if around.blind => {
            Status::failed(sentence, "").action(RETRY, Text::TryAgain.get(cx.lang))
        }
        Some(sentence) => Status::failed(sentence, ""),
        None => Status::empty(title, Text::MediaNothingHint.get(cx.lang)),
    };
    ui.status(TROUBLE, middle, status)
}
