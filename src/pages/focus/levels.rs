//! The left zone of the system view: the volume, a slider for every screen
//! that can be dimmed, and the battery under them.

use super::super::context::{Context, Sound};
use super::super::effect::{Effect, Reply};
use super::super::text;
use super::parts::{self, caption, duration};
use super::{FOCUS, FocusEffect, SystemBoard};
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::system::battery::{Alert, Battery};
use crate::system::brightness::{Percent, Screen, Title};
use crate::theme::clock::MINUTE_MS;
use crate::theme::focus::{
    LEVEL_GAP, LEVEL_LABEL, LEVEL_ROW, LEVEL_TRAIL, MARK, MARK_GAP, NOTE_LINES,
};
use crate::theme::kit::{ICON_BUTTON, SPACE_TIGHT};
use crate::ui::{Action, Button, Id, Label, Scroll, Slider, Symbol, Tone, Ui};

const LEVELS: Id = FOCUS.child("levels");
pub(super) const VOLUME: Id = LEVELS.child("volume");
pub(super) const MUTE: Id = LEVELS.child("mute");
pub(super) const SCREEN: Id = LEVELS.child("screen");
const LIST: Id = LEVELS.child("list");
const LABEL: Id = LEVELS.child("label");
const NOTE: Id = LEVELS.child("note");
pub(super) const BATTERY: Id = LEVELS.child("battery");
const NOTHING: Id = LEVELS.child("nothing");

/// The brightness a key press moves by.
const BRIGHTNESS_STEP: f32 = 5.0;

/// One line with a slider.
enum Level<'a> {
    Volume(Sound),
    /// The screen at this place in the list of the model.
    Screen(usize, &'a Screen, Percent),
}

/// The lines there are: nothing for what this PC does not have or cannot
/// set.
fn lines<'a>(cx: &Context<'a>) -> Vec<Level<'a>> {
    let volume = cx.models.sound.map(Level::Volume);
    let screens = cx.models.system.map(|board| board.screens.iter());
    let dimmed = screens
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(at, screen)| {
            let percent = screen.brightness.ok()?;
            Some(Level::Screen(at, screen, percent))
        });
    volume.into_iter().chain(dimmed).collect()
}

pub(super) fn draw(
    ui: &mut Ui<'_>,
    zone: Rect,
    cx: &Context<'_>,
    scroll: &mut Scroll,
) -> Result<()> {
    let board = cx.models.system;
    let battery = board.and_then(|board| board.battery);
    let small = text::line(ui, parts::style(ui));
    let mut rest = zone;
    if let Some(battery) = battery {
        let (above, line) = rest.split_bottom(small.max(MARK), SPACE_TIGHT);
        battery_line(ui, line, cx.lang, &battery, board)?;
        rest = above;
    }
    if let Some(note) = board.and_then(|board| board.level_note.as_deref()) {
        let count = text::lines(ui, note, parts::style(ui), rest.width(), NOTE_LINES)?;
        let (above, lines) = rest.split_bottom(count as f32 * small, SPACE_TIGHT);
        parts::sentence(ui, lines, note, Tone::Warning, NOTE)?;
        rest = above;
    }
    let lines = lines(cx);
    if lines.is_empty() {
        let (first, _) = rest.split_top(small, 0.0);
        let words = Text::SystemNothing.get(cx.lang);
        return caption(ui, first, words, Tone::Tertiary, NOTHING);
    }
    let dimmed = lines
        .iter()
        .filter(|line| matches!(line, Level::Screen(..)))
        .count();
    let length = lines.len() as f32 * LEVEL_ROW;
    let name = Text::SystemBrightness.get(cx.lang);
    // Whole rows only, so no slider is cut in two at rest.
    let shown = (rest.height() / LEVEL_ROW).floor().max(1.0) * LEVEL_ROW;
    let view = Rect::new(rest.left(), rest.top(), rest.width(), shown.min(length));
    ui.scroll_area(LIST, view, name, scroll, length, |ui, content| {
        for (index, line) in lines.iter().enumerate() {
            let top = content.top() + index as f32 * LEVEL_ROW;
            let row = Rect::new(content.left(), top, content.width(), LEVEL_ROW);
            level(ui, row, cx.lang, line, dimmed)?;
        }
        Ok(())
    })
}

fn level(ui: &mut Ui<'_>, row: Rect, lang: Lang, level: &Level<'_>, dimmed: usize) -> Result<()> {
    let (label, rest) = row.split_left(LEVEL_LABEL, LEVEL_GAP);
    let (slide, trail) = rest.split_right(LEVEL_TRAIL, LEVEL_GAP);
    let height = text::line(ui, parts::style(ui));
    let words = label.centered(Size::new(label.width(), height));
    let (title, id) = match level {
        Level::Volume(_) => (Text::SmallVolume.get(lang), LABEL),
        Level::Screen(at, screen, _) => {
            // With one screen the word says more than its name.
            let title = match screen.title() {
                _ if dimmed == 1 => Text::SystemBrightness.get(lang),
                Title::Name(name) => name,
                Title::Text(text) => text.get(lang),
            };
            (title, LABEL.item(*at as u64))
        }
    };
    caption(ui, words, title, Tone::Secondary, id)?;
    match level {
        Level::Volume(sound) => {
            let value = sound.volume.clamp(0.0, 1.0);
            ui.slider(VOLUME, slide, Slider::new(title, value))?;
            mute(ui, trail, lang, *sound)
        }
        Level::Screen(at, _, percent) => {
            let slider = Slider::new(title, f32::from(percent.get()))
                .range(0.0, 100.0)
                .step(BRIGHTNESS_STEP);
            ui.slider(SCREEN.item(*at as u64), slide, slider)
        }
    }
}

fn mute(ui: &mut Ui<'_>, place: Rect, lang: Lang, sound: Sound) -> Result<()> {
    let square = place.centered(Size::new(ICON_BUTTON, ICON_BUTTON));
    let (name, icon) = if sound.muted {
        (Text::SystemUnmute, Icon::VolumeMute)
    } else {
        (Text::SystemMute, Icon::VolumeHigh)
    };
    let button = Button::new(name.get(lang)).toggled(sound.muted);
    ui.icon_button(MUTE, square, button, Symbol::Icon(icon))
}

/// "64% · Op batterij · 3 u 12 min", after a battery as full as it is.
fn battery_line(
    ui: &mut Ui<'_>,
    rect: Rect,
    lang: Lang,
    battery: &Battery,
    board: Option<&SystemBoard>,
) -> Result<()> {
    let (mark, words) = rect.split_left(MARK, MARK_GAP);
    let (icon, tone) = (battery_icon(battery), battery_tone(battery));
    ui.icon(
        mark.centered(Size::new(MARK, MARK)),
        icon,
        Style::Outline,
        tone,
    )?;
    let saver = board.is_some_and(|board| board.saver);
    let state = if saver {
        Text::BatterySaver
    } else {
        battery.label()
    };
    let percent = format!("{}%", battery.percent);
    let left = battery
        .minutes_left
        .map(|minutes| duration(lang, u64::from(minutes) * MINUTE_MS));
    let style = parts::style(ui);
    let words = words.centered(Size::new(words.width(), text::line(ui, style)));
    let mut line = join(&[Some(&percent), Some(state.get(lang)), left.as_deref()]);
    // With large text the word for the state goes before the figures do.
    if text::width(ui, &line, style)? > words.width() {
        line = join(&[Some(&percent), left.as_deref()]);
    }
    let label = Label::new(&line).style(style).tone(tone).id(BATTERY);
    ui.label(words, label)?;
    Ok(())
}

/// The battery drawn as full as it is.
pub(in crate::pages) fn battery_icon(battery: &Battery) -> Icon {
    if battery.is_charging() {
        return Icon::BatteryCharging;
    }
    match battery.percent {
        0..=10 => Icon::BatteryEmpty,
        11..=35 => Icon::BatteryLow,
        36..=75 => Icon::BatteryMedium,
        _ => Icon::BatteryFull,
    }
}

/// How loud the level of the battery is.
pub(in crate::pages) fn battery_tone(battery: &Battery) -> Tone {
    match battery.alert() {
        Alert::None => Tone::Secondary,
        Alert::Low => Tone::Warning,
        Alert::Critical => Tone::Negative,
    }
}

fn join(parts: &[Option<&str>]) -> String {
    let there: Vec<&str> = parts.iter().flatten().copied().collect();
    there.join(" \u{b7} ")
}

/// A control of this zone was used. Returns whether `action` was for it.
pub(super) fn act(action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
    match action {
        Action::Activate(MUTE) => {
            if let Some(sound) = cx.models.sound {
                reply.ask(Effect::SetMuted(!sound.muted));
            }
            true
        }
        Action::Adjust {
            id: VOLUME, value, ..
        } => {
            if cx.models.sound.is_some() {
                reply.ask(Effect::SetVolume(value.clamp(0.0, 1.0)));
            }
            true
        }
        Action::Adjust { id, value, .. } => {
            let screens = cx.models.system.map(|board| board.screens.as_slice());
            let moved = screens.into_iter().flatten().enumerate();
            let mut moved = moved.filter(|(at, _)| id == SCREEN.item(*at as u64));
            let Some((screen, known)) = moved.next() else {
                return false;
            };
            if known.brightness.is_ok() {
                let percent = Percent::new(value.round().max(0.0) as u32);
                let wish = FocusEffect::SetBrightness { screen, percent };
                reply.ask(Effect::Focus(wish));
            }
            true
        }
        _ => false,
    }
}
