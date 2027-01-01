//! The window's contents: the list of sections, the column of the one
//! that shows, and the screens of the first run.

mod input;

use super::block::Block;
use super::column;
use super::first_run;
use super::model::Model;
use super::sections::{self, Cx, Section};
use super::state::{AccountForm, State};
use super::title_bar::{self, Stance};
use crate::geometry::Rect;
use crate::pages::text;
use crate::render::{Canvas, Result};
use crate::strings::{Lang, Text};
use crate::theme::kit::{ROW, SPACE, SPACE_TIGHT};
use crate::theme::settings_window::{
    COLUMN, CONTENT_PAD, HEAD_GAP, NOTE_LINES, SIDEBAR, SIDEBAR_GAP, SIDEBAR_PAD, SIDEBAR_SHARE,
};
use crate::theme::title_bar::{BUTTONS, HEIGHT};
use crate::theme::typography::{BODY, CAPTION, HEADLINE};
use crate::ui::{Env, Id, Kit, Label, Needs, Role, Row, Tone, Ui};

const SIDE: Id = Id::new("settings.side");
const SIDE_LIST: Id = Id::new("settings.side.list");
const CONTENT: Id = Id::new("settings.content");
const TITLE: Id = Id::new("settings.title");
const NOTICE: Id = Id::new("settings.notice");

/// Draws the window and takes what the user does with it. It holds no
/// settings: each call is lent them.
pub struct Screen {
    kit: Kit,
    pub(super) state: State,
    stance: Stance,
    /// Where the content of the last frame lay.
    view: Rect,
    /// The width of the last frame, to tell the sides apart.
    split: f32,
}

impl Screen {
    pub fn new() -> Result<Self> {
        Ok(Self {
            kit: Kit::new()?,
            state: State::default(),
            stance: Stance::default(),
            view: Rect::new(0.0, 0.0, 0.0, 0.0),
            split: SIDEBAR,
        })
    }

    /// The text size setting of Windows.
    pub fn set_text_scale(&self, scale: f32) {
        self.kit.typesetter().set_text_scale(scale);
    }

    /// How the window stands, which its title bar shows.
    pub fn stand(&mut self, stance: Stance) {
        self.stance = stance;
    }

    /// Shows the screens of the first run instead of the sections.
    pub fn begin_first_run(&mut self) {
        self.state.first_run = Some(0);
    }

    pub fn in_first_run(&self) -> bool {
        self.state.first_run.is_some()
    }

    pub fn section(&self) -> Section {
        self.state.section
    }

    pub fn show(&mut self, section: Section) {
        self.state.go(section);
    }

    /// Why what was asked last did not happen, or `None` when it did.
    pub fn notice(&mut self, sentence: Option<String>) {
        self.state.notice = sentence;
    }

    /// The calendar that was asked for was added.
    pub fn calendar_added(&mut self) {
        self.state.fields = Default::default();
        self.state.colour = 0;
    }

    /// The account that was asked for is there.
    pub fn account_added(&mut self) {
        if matches!(self.state.account, Some(AccountForm::Add(_))) {
            self.state.close_account();
        }
    }

    /// Whether a shortcut waits for its keys: the window then hands every
    /// key to [`Screen::record_key`].
    pub fn is_recording(&self) -> bool {
        self.state.recording.is_some()
    }

    /// The kit, for the window that tells screen readers what is shown.
    pub fn kit(&self) -> &Kit {
        &self.kit
    }

    /// The text of the field `id`, for a screen reader.
    pub fn text_of(&self, id: Id) -> Option<String> {
        self.state
            .fields
            .get(id)
            .map(|editor| editor.text().to_owned())
    }

    pub fn draw(&mut self, canvas: &Canvas<'_>, env: &Env<'_>, model: &Model) -> Result<Needs> {
        let stance = self.stance;
        let state = &mut self.state;
        let size = canvas.size();
        let whole = Rect::new(0.0, 0.0, size.width, size.height);
        let (view, needs) = self.kit.paint(canvas, env, |ui| {
            let ground = ui.palette().shell.alpha(1.0);
            ui.painter().fill_rect(whole, ground);
            if state.first_run.is_some() {
                let room = whole.width() - BUTTONS;
                title_bar::draw(ui, whole, room, stance, model.lang())?;
                first_run::draw(ui, whole, model, state)
            } else {
                let side = sidebar(ui, whole.width());
                let left = Rect::new(0.0, 0.0, side, whole.height());
                ui.painter().fill_rect(left, ui.palette().side);
                title_bar::draw(ui, whole, side, stance, model.lang())?;
                draw(ui, whole, side, model, state)
            }
        })?;
        self.view = view;
        self.split = view.left() - CONTENT_PAD;
        let Some(id) = self.state.focus.take() else {
            return Ok(needs);
        };
        // Only now it is there to go to.
        self.kit.interaction_mut().set_focus(Some(id), true);
        self.scroll_to(id, env.now, env.pace);
        Ok(Needs {
            animating: true,
            ..needs
        })
    }
}

/// How much larger text is than usual.
fn growth(ui: &Ui<'_>) -> f32 {
    text::line(ui, BODY) / BODY.line
}

/// The width of the list of sections, wider with large text.
fn sidebar(ui: &Ui<'_>, width: f32) -> f32 {
    ui.snap((SIDEBAR * growth(ui)).min(width * SIDEBAR_SHARE))
}

/// Draws the list, `side` wide, and the section, all below the title bar.
fn draw(ui: &mut Ui<'_>, whole: Rect, side: f32, model: &Model, state: &mut State) -> Result<Rect> {
    let lang = model.lang();
    let left = Rect::new(0.0, HEIGHT, side, whole.height() - HEIGHT);
    list(ui, left, lang, state)?;
    let rule = Rect::new(side, 0.0, ui.hairline(), whole.height());
    ui.painter().fill_rect(rule, ui.palette().hairline);
    let area = Rect::new(side, HEIGHT, whole.width() - side, whole.height() - HEIGHT);
    let width = (area.width() - 2.0 * CONTENT_PAD).min(COLUMN);
    let column = Rect::new(
        area.left() + (area.width() - width) / 2.0,
        area.top(),
        width,
        area.height(),
    );
    let top = head(ui, column, state.section.title().get(lang), state)?;
    let view = Rect::new(area.left(), top, area.width(), area.bottom() - top);
    let blocks = sections::blocks(state.section, &Cx { model, state, lang });
    body(ui, view, column, &blocks, state, Text::PrefsTitle.get(lang))?;
    Ok(Rect::new(column.left(), view.top(), width, view.height()))
}

/// The list of sections.
fn list(ui: &mut Ui<'_>, area: Rect, lang: Lang, state: &mut State) -> Result<()> {
    let high = ROW * growth(ui);
    let count = Section::ALL.len() as f32;
    let length = count * (high + SIDEBAR_GAP) + SPACE_TIGHT + SIDEBAR_PAD;
    let name = Text::PrefsTitle.get(lang);
    let chosen = state.section;
    ui.scroll_area(SIDE, area, name, &mut state.side, length, |ui, content| {
        let inner = Rect::new(
            content.left() + SIDEBAR_PAD,
            content.top() + SPACE_TIGHT,
            content.width() - 2.0 * SIDEBAR_PAD,
            count * (high + SIDEBAR_GAP) - SIDEBAR_GAP,
        );
        ui.group(SIDE_LIST, Role::List, inner, name, |ui| {
            for (n, section) in Section::ALL.into_iter().enumerate() {
                let top = inner.top() + n as f32 * (high + SIDEBAR_GAP);
                let rect = Rect::new(inner.left(), top, inner.width(), high);
                let row = Row::new(section.title().get(lang))
                    .icon(section.icon())
                    .selected(section == chosen);
                ui.row(SIDE.item(n as u64), rect, row)?;
            }
            Ok(())
        })
    })
}

/// The title of the section and, under it, why something did not happen.
/// Returns where the content starts.
fn head(ui: &mut Ui<'_>, column: Rect, title: &str, state: &State) -> Result<f32> {
    let mut top = column.top() + SPACE_TIGHT;
    let high = text::line(ui, HEADLINE);
    let rect = Rect::new(column.left(), top, column.width(), high);
    ui.label(rect, Label::new(title).style(HEADLINE).id(TITLE))?;
    top += high + HEAD_GAP;
    if let Some(notice) = &state.notice {
        let lines = text::lines(ui, notice, CAPTION, column.width(), NOTE_LINES)?;
        let high = lines as f32 * text::line(ui, CAPTION);
        let rect = Rect::new(column.left(), top, column.width(), high);
        let label = Label::new(notice)
            .style(CAPTION)
            .tone(Tone::Warning)
            .lines(NOTE_LINES)
            .id(NOTICE);
        ui.label(rect, label)?;
        top += high + SPACE_TIGHT;
    }
    Ok(top)
}

/// The column of blocks, scrolled.
fn body(
    ui: &mut Ui<'_>,
    view: Rect,
    column: Rect,
    blocks: &[Block],
    state: &mut State,
    name: &str,
) -> Result<()> {
    let pad = SPACE;
    let length = column::height(ui, blocks, column.width())? + pad + CONTENT_PAD;
    let fields = &state.fields;
    ui.scroll_area(
        CONTENT,
        view,
        name,
        &mut state.scroll,
        length,
        |ui, content| {
            let area = Rect::new(
                column.left(),
                content.top() + pad,
                column.width(),
                content.height(),
            );
            column::draw(ui, blocks, area, fields)
        },
    )
}
