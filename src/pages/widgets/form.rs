//! The parameters of a shipped widget, filled in before it is added: the
//! place of the weather, the date of a countdown.

use super::gallery;
use super::{Values, WIDGETS, WidgetsEffect};
use crate::edit::{Editor, Mode};
use crate::geometry::Rect;
use crate::net::HttpsUrl;
use crate::pages::context::Context;
use crate::pages::effect::{Effect, Reply};
use crate::pages::input::Loose;
use crate::pages::text;
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::kit::{CONTROL, SPACE, SPACE_TIGHT, SPACE_WIDE};
use crate::theme::typography::{BODY, CAPTION, TITLE};
use crate::theme::widgets::PARAM_VALUE_MAX_CHARS;
use crate::ui::layout::equal_columns;
use crate::ui::{Button, Field, Id, Key, Label, Pointed, Tone, Ui};
use crate::widgets::model::Source;
use crate::widgets::parse;
use crate::widgets::shipped::Shipped;

const ADD: Id = WIDGETS.child("form-add");
const CANCEL: Id = WIDGETS.child("form-cancel");
const FIELD: Id = WIDGETS.child("field");
/// Bytes of UTF-8 a character can take, for the limit of a field.
const CHAR_BYTES: usize = 4;

pub(super) struct Form {
    shipped: &'static str,
    file: &'static Shipped,
    fields: Vec<(String, Editor)>,
    /// What the validator said about the values.
    error: Option<String>,
}

fn label(name: &str) -> Option<Text> {
    Some(match name {
        "place" => Text::WidgetsParamPlace,
        "latitude" => Text::WidgetsParamLatitude,
        "longitude" => Text::WidgetsParamLongitude,
        "owner" => Text::WidgetsParamOwner,
        "repo" => Text::WidgetsParamRepo,
        "name" => Text::WidgetsParamName,
        "date" => Text::WidgetsParamDate,
        _ => return None,
    })
}

/// The server a source asks, as the user should read it.
fn server(url: &HttpsUrl) -> &str {
    let rest = url
        .as_str()
        .strip_prefix("https://")
        .unwrap_or(url.as_str());
    rest.split(['/', '?']).next().unwrap_or(rest)
}

impl Form {
    pub(super) fn new(file: &'static Shipped) -> Self {
        let fields = file.params().into_iter().map(|(name, value)| {
            let editor = Editor::with_text(Mode::SingleLine, &value)
                .with_max_bytes(PARAM_VALUE_MAX_CHARS * CHAR_BYTES);
            (name, editor)
        });
        Self {
            shipped: file.id,
            file,
            fields: fields.collect(),
            error: None,
        }
    }

    fn values(&self) -> Vec<(&str, &str)> {
        self.fields
            .iter()
            .map(|(name, editor)| (name.as_str(), editor.text().trim()))
            .collect()
    }

    /// The widget as these values make it, or what is wrong with them.
    fn check(&self, lang: Lang) -> std::result::Result<Option<String>, String> {
        let file = self.file.with_params(&self.values());
        // Only a parameter the widget does not have fails here.
        let file = file.map_err(str::to_owned)?;
        let widget = parse::widget_text(&file, lang).map_err(|why| why.sentence(lang))?;
        Ok(match &widget.source {
            Some(Source::Https(url)) => Some(server(url).to_owned()),
            _ => None,
        })
    }

    pub(super) fn draw(&mut self, ui: &mut Ui<'_>, area: Rect, cx: &Context<'_>) -> Result<()> {
        let (name, _) = gallery::words(self.shipped);
        let title = text::name(ui, TITLE);
        let (head, rest) = area.split_top(text::line(ui, title), SPACE);
        let label_of_form = Label::new(name.get(cx.lang)).style(title);
        ui.label(head, label_of_form.id(WIDGETS.child("form-title")))?;
        let small = text::frame(ui, CAPTION);
        // A field is as high as the text the user types into it.
        let typed = text::line(ui, text::grown(ui, BODY, f32::MAX));
        let field = (typed + SPACE_TIGHT).max(CONTROL);
        let (fields, rest) = rest.split_top(text::line(ui, small) + SPACE_TIGHT + field, SPACE);
        let count = self.fields.len().max(1);
        for (index, (name, editor)) in self.fields.iter().enumerate() {
            let column = equal_columns(fields, SPACE_WIDE, count.max(3), index);
            let (caption, field) = column.split_top(text::line(ui, small), SPACE_TIGHT);
            let words = label(name).map_or(name.as_str(), |text| text.get(cx.lang));
            let id = FIELD.item(index as u64);
            let shown = Label::new(words).style(small).tone(Tone::Secondary);
            ui.label(caption, shown.id(id.child("caption")))?;
            ui.text_field(id, field, &Field::new(words, editor))?;
        }
        let (buttons, _) = rest.split_top(CONTROL, 0.0);
        let add = Text::WidgetsAddThis.get(cx.lang);
        let cancel = Text::WidgetsCancel.get(cx.lang);
        let wide = ui.button_width(add)?;
        let (first, after) = buttons.split_left(wide, SPACE);
        ui.button(ADD, first, Button::new(add).primary())?;
        let narrow = ui.button_width(cancel)?.min(after.width());
        let (second, beside) = after.split_left(narrow, SPACE_WIDE);
        ui.button(CANCEL, second, Button::new(cancel).quiet())?;
        let note = match (&self.error, self.check(cx.lang)) {
            (Some(error), _) => Some((error.clone(), Tone::Negative)),
            (None, Ok(Some(server))) => {
                let asks = Text::WidgetsAsks.get(cx.lang);
                Some((format!("{asks} {server}."), Tone::Secondary))
            }
            _ => None,
        };
        let Some((words, tone)) = note else {
            return Ok(());
        };
        let lines = text::lines(ui, &words, small, beside.width(), 2)?;
        let height = lines as f32 * text::line(ui, small);
        let top = ui.snap(beside.center().y - height / 2.0);
        let place = Rect::new(beside.left(), top, beside.width(), height);
        let shown = Label::new(&words).style(small).tone(tone).lines(lines);
        ui.label(place, shown.id(WIDGETS.child("form-note")))?;
        Ok(())
    }

    /// Asks for the widget when the values make one. Returns whether the
    /// form is done.
    fn submit(&mut self, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        if let Err(why) = self.check(cx.lang) {
            self.error = Some(why);
            return false;
        }
        let values = self
            .values()
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        reply.ask(Effect::Widgets(WidgetsEffect::Add {
            shipped: self.shipped,
            values: Values(values),
        }));
        true
    }

    /// Returns whether the form is done.
    pub(super) fn act(&mut self, id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        match id {
            ADD => self.submit(cx, reply),
            CANCEL => true,
            _ => false,
        }
    }

    pub(super) fn text_of(&self, id: Id) -> Option<&str> {
        let mut fields = self.fields.iter().enumerate();
        let found = fields.find(|(index, _)| FIELD.item(*index as u64) == id);
        found.map(|(_, (_, editor))| editor.text())
    }

    fn editor(&mut self, id: Id) -> Option<&mut Editor> {
        let fields = self.fields.iter_mut().enumerate();
        fields
            .filter(|(index, _)| FIELD.item(*index as u64) == id)
            .map(|(_, (_, editor))| editor)
            .next()
    }

    pub(super) fn point(&mut self, id: Id, pointed: Pointed, reply: &mut Reply<'_>) {
        if let Some(editor) = self.editor(id) {
            reply.point_text(id, editor, pointed);
        }
    }

    /// Returns whether the input was used, and whether the form is done.
    pub(super) fn loose(
        &mut self,
        input: Loose,
        cx: &Context<'_>,
        reply: &mut Reply<'_>,
    ) -> (bool, bool) {
        let focused = reply.kit.interaction().focused();
        match input {
            Loose::Key(stroke) if stroke.key == Key::Escape => (true, true),
            Loose::Key(stroke) => {
                let typed = focused.and_then(|id| {
                    let editor = self.editor(id)?;
                    Some(reply.type_key(id, editor, stroke))
                });
                if typed == Some(true) {
                    self.error = None;
                    (true, false)
                } else if typed.is_some() && stroke.key == Key::Enter {
                    (true, self.submit(cx, reply))
                } else {
                    (typed.is_some(), false)
                }
            }
            Loose::Text(typing) => {
                if let Some(editor) = focused.and_then(|id| self.editor(id)) {
                    typing.enter(editor);
                    self.error = None;
                }
                (true, false)
            }
            Loose::Wheel(_) => (false, false),
        }
    }
}
