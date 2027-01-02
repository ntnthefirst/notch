//! The right zone: the message that is open, and the buttons beside it.
//! What it is about scrolls along with the text, since the panel is low.

use super::list::{local, sender, subject};
use super::model::{Listed, MailModel, Opened, State};
use super::{MAIL, failed};
use crate::geometry::Rect;
use crate::icons::Icon;
use crate::mail::MailKey;
use crate::mail::body::{Body, Piece};
use crate::pages::context::Context;
use crate::pages::{format, text};
use crate::render::Result;
use crate::strings::Text;
use crate::theme::kit::{CONTROL, FIELD_PAD, ICON_BUTTON, SPACE, SPACE_TIGHT};
use crate::theme::mail::{MAIL_TEXT, PIECE_LINES, SUBJECT_LINES};
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::layout::{Insets, stacked_row};
use crate::ui::{Button, Id, Label, Row, Scroll, Status, Tone, Ui};

const AREA: Id = MAIL.child("text");
const PIECES: Id = MAIL.child("pieces");
const SUBJECT: Id = MAIL.child("subject");
const FROM: Id = MAIL.child("from");
const ADDRESS: Id = MAIL.child("address");
const ENDING: Id = MAIL.child("ending");
const STATUS: Id = MAIL.child("status");
pub(super) const WEB: Id = MAIL.child("web");
pub(super) const SEEN: Id = MAIL.child("seen");

/// The element of a piece of the text.
pub(super) fn piece_id(index: usize) -> Id {
    PIECES.item(index as u64)
}

/// Where the message is scrolled to, and how high its parts are, which is
/// only measured anew when something about it changes.
#[derive(Debug, Default)]
pub(super) struct Reader {
    pub(super) scroll: Scroll,
    view: f32,
    measured: Option<Measured>,
}

#[derive(Debug)]
struct Measured {
    of: MailKey,
    width: f32,
    line: f32,
    /// The top of every piece, and the end of the last.
    tops: Vec<f32>,
}

impl Reader {
    /// Scrolls on by most of what is in view.
    pub(super) fn read_on(&mut self, cx: &Context<'_>) -> bool {
        let limit = self.scroll.limit();
        let (now, pace) = (cx.env.now, cx.env.pace);
        let at = self.scroll.offset(now);
        if at >= limit {
            return false;
        }
        let to = at + self.view - MAIL_TEXT.line;
        self.scroll.reveal(to, to + self.view, now, pace);
        true
    }

    pub(super) fn draw(
        &mut self,
        ui: &mut Ui<'_>,
        zone: Rect,
        mail: &MailModel<'_>,
        cx: &Context<'_>,
    ) -> Result<()> {
        let word = |text: Text| text.get(cx.lang);
        let Some((key, opened)) = mail.open else {
            self.measured = None;
            return ui.status(STATUS, zone, resting(mail, cx).status(cx));
        };
        let (room, rail) = zone.split_right(ICON_BUTTON, SPACE);
        buttons(ui, rail, mail, cx)?;
        let body = match opened {
            Opened::Text(body) => body,
            Opened::Gone => {
                return ui.status(STATUS, room, Status::empty(word(Text::MailGone), ""));
            }
            Opened::Coming => {
                let status = match mail.state {
                    State::Failed(why) => failed(why, cx),
                    _ => Status::loading(word(Text::MailLoading)),
                };
                return ui.status(STATUS, room, status);
            }
        };
        self.message(ui, room, key, body, mail, cx)
    }

    fn message(
        &mut self,
        ui: &mut Ui<'_>,
        room: Rect,
        key: MailKey,
        body: &Body,
        mail: &MailModel<'_>,
        cx: &Context<'_>,
    ) -> Result<()> {
        let width = room.width() - 2.0 * FIELD_PAD;
        if self.measured.as_ref().is_none_or(|known| known.of != key) {
            self.scroll = Scroll::default();
        }
        let head = Head::new(ui, mail, width, cx)?;
        self.measure(ui, key, body, width)?;
        let measured = self.measured.take();
        let tops = measured.as_ref().map_or(&[][..], |known| &known.tops);
        let text_height = tops.last().copied().unwrap_or(0.0);
        let ending = ending(body, cx);
        let ending_height = height(ui, &ending, CAPTION, width)?;
        let length = head.height + text_height + ending_height;
        self.view = room.height();
        let name = Text::PageMail.get(cx.lang);
        let offset = self.scroll.offset(cx.env.now);
        let drawn = ui.scroll_area(AREA, room, name, &mut self.scroll, length, |ui, content| {
            let column = content.inset(Insets::symmetric(FIELD_PAD, 0.0));
            head.draw(ui, column)?;
            let start = column.top() + head.height;
            let places = tops.windows(2).map(|pair| (pair[0], pair[1]));
            for (index, (piece, (top, end))) in body.pieces.iter().zip(places).enumerate() {
                // Only what is in view is laid out.
                let from = head.height + top - offset;
                let below = from > room.height() + CONTROL;
                if below || from + (end - top) < -CONTROL {
                    continue;
                }
                let rect = Rect::new(column.left(), start + top, width, end - top - SPACE);
                draw_piece(ui, rect, index, piece)?;
            }
            if !ending.is_empty() {
                let top = start + text_height;
                let rect = Rect::new(column.left(), top, width, ending_height);
                let label = Label::new(&ending).style(CAPTION).tone(Tone::Secondary);
                ui.label(rect, label.lines(PIECE_LINES).id(ENDING))?;
            }
            Ok(())
        });
        self.measured = measured;
        drawn
    }

    /// Finds the top of every piece, unless that is known already.
    fn measure(&mut self, ui: &Ui<'_>, of: MailKey, body: &Body, width: f32) -> Result<()> {
        let line = text::line(ui, MAIL_TEXT);
        let count = body.pieces.len() + 1;
        if let Some(known) = &self.measured {
            let same = known.of == of && known.width == width && known.line == line;
            if same && known.tops.len() == count {
                return Ok(());
            }
        }
        let mut tops = vec![0.0];
        let mut top = 0.0;
        for piece in &body.pieces {
            top += SPACE
                + match piece {
                    Piece::Text(words) => height(ui, words, MAIL_TEXT, width)?,
                    Piece::Link { .. } => CONTROL.max(text::line(ui, BODY) + SPACE_TIGHT),
                };
            tops.push(top);
        }
        self.measured = Some(Measured {
            of,
            width,
            line,
            tops,
        });
        Ok(())
    }
}

fn height(ui: &Ui<'_>, words: &str, style: crate::theme::TextStyle, width: f32) -> Result<f32> {
    if words.is_empty() {
        return Ok(0.0);
    }
    let lines = text::lines(ui, words, style, width, PIECE_LINES)?;
    Ok(lines as f32 * text::line(ui, style))
}

/// What is said while no message is open: how many there are to read, or
/// what went wrong.
enum Resting {
    Failed(crate::mail::Failure),
    Unread(String),
    AllRead,
}

fn resting(mail: &MailModel<'_>, cx: &Context<'_>) -> Resting {
    match (mail.state, mail.unread()) {
        (State::Failed(why), _) => Resting::Failed(why),
        (_, 0) => Resting::AllRead,
        (_, count) => Resting::Unread(format!("{count} {}", Text::MailUnread.get(cx.lang))),
    }
}

impl Resting {
    fn status(&self, cx: &Context<'_>) -> Status<'_> {
        let choose = Text::MailChoose.get(cx.lang);
        let (title, icon) = match self {
            Self::Failed(why) => return failed(*why, cx),
            Self::Unread(count) => (count.as_str(), Icon::Mail),
            Self::AllRead => (Text::MailNoneUnread.get(cx.lang), Icon::Check),
        };
        Status::empty(title, choose).icon(icon, Tone::Tertiary)
    }
}

/// What a message is about and who sent it, above its text.
struct Head {
    subject: String,
    subject_height: f32,
    from: String,
    from_height: f32,
    address: String,
    address_height: f32,
    height: f32,
}

impl Head {
    fn new(ui: &Ui<'_>, mail: &MailModel<'_>, width: f32, cx: &Context<'_>) -> Result<Self> {
        let message = mail.opened();
        let subject = message.map_or("", |message| subject(message, cx));
        let from = message.map(|message| {
            let at = local(message.summary.received, cx);
            let day = format::date_short(cx.lang, cx.regional, at.date());
            format!(
                "{}, {day} {}",
                sender(message, cx),
                format::clock(cx.regional, at.time())
            )
        });
        let address = address(message, mail);
        let lines = text::lines(ui, subject, BODY.strong(), width, SUBJECT_LINES)?;
        let caption = text::line(ui, CAPTION);
        let subject_height = lines as f32 * text::line(ui, BODY.strong());
        let address_height = if address.is_empty() { 0.0 } else { caption };
        Ok(Self {
            subject: subject.to_owned(),
            subject_height,
            from: from.unwrap_or_default(),
            from_height: caption,
            address,
            address_height,
            height: subject_height + caption + address_height + SPACE,
        })
    }

    fn draw(&self, ui: &mut Ui<'_>, column: Rect) -> Result<()> {
        let at = |top: f32, height: f32| {
            Rect::new(column.left(), column.top() + top, column.width(), height)
        };
        let subject = Label::new(&self.subject).style(BODY.strong());
        let subject = subject.lines(SUBJECT_LINES).id(SUBJECT);
        ui.label(at(0.0, self.subject_height), subject)?;
        let small = |words, id| {
            let label = Label::new(words).style(CAPTION);
            label.tone(Tone::Secondary).id(id)
        };
        let under = self.subject_height;
        ui.label(at(under, self.from_height), small(&self.from, FROM))?;
        if !self.address.is_empty() {
            let rect = at(under + self.from_height, self.address_height);
            ui.label(rect, small(&self.address, ADDRESS))?;
        }
        Ok(())
    }
}

/// The address of the sender, which a name can lie about, and the account
/// the message came to when there are several.
fn address(message: Option<&Listed>, mail: &MailModel<'_>) -> String {
    let summary = message.map(|message| &message.summary);
    let address = summary.filter(|one| one.address != one.from);
    let address = address.map_or("", |one| one.address.as_str());
    match mail.account {
        Some(account) if address.is_empty() => account.to_owned(),
        Some(account) => format!("{address} \u{2192} {account}"),
        None => address.to_owned(),
    }
}

/// What is not shown: files, and the rest of a long message. And what is
/// to be said of a message without any text.
fn ending(body: &Body, cx: &Context<'_>) -> String {
    let mut lines = Vec::new();
    if body.pieces.is_empty() {
        lines.push(Text::MailNoText.get(cx.lang).to_owned());
    }
    if body.cut {
        lines.push(Text::MailCut.get(cx.lang).to_owned());
    }
    if !body.files.is_empty() {
        let files = body.files.join(", ");
        lines.push(format!("{} {files}", Text::MailFiles.get(cx.lang)));
    }
    lines.join("\n")
}

fn draw_piece(ui: &mut Ui<'_>, rect: Rect, index: usize, piece: &Piece) -> Result<()> {
    match piece {
        Piece::Text(words) => {
            let label = Label::new(words).style(MAIL_TEXT).lines(PIECE_LINES);
            ui.label(rect, label.id(piece_id(index)))?;
        }
        Piece::Link { words, url } => {
            let row = Row::new(words)
                .value(url.host())
                .detail(url.as_str())
                .accessory(Icon::ExternalLink);
            // A row has air at its sides, which the text has not.
            let wide = rect.inset(Insets::symmetric(-FIELD_PAD, 0.0));
            ui.row(piece_id(index), wide, row)?;
        }
    }
    Ok(())
}

/// Show it with the provider, and mark it as read.
fn buttons(ui: &mut Ui<'_>, rail: Rect, mail: &MailModel<'_>, cx: &Context<'_>) -> Result<()> {
    let place = |index| stacked_row(rail, ICON_BUTTON, SPACE_TIGHT, index);
    let unread = mail.opened().is_some_and(|one| one.summary.unread);
    let seen = Button::new(Text::MailMarkRead.get(cx.lang)).disabled(!unread);
    ui.icon_button(SEEN, place(0), seen, Icon::Check)?;
    if mail.has_web {
        let web = Button::new(Text::MailOpenWeb.get(cx.lang));
        ui.icon_button(WEB, place(1), web, Icon::ExternalLink)?;
    }
    Ok(())
}
