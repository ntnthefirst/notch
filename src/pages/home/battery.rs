//! The battery on the home page: how full it is, which way that goes,
//! and how long it still lasts.

use super::super::context::Context;
use super::super::focus::{battery_icon, battery_tone, duration};
use super::card::widget_id;
use super::dial::{self, Dial};
use super::facts;
use crate::geometry::Rect;
use crate::icons::Icon;
use crate::render::Result;
use crate::settings::home::Widget;
use crate::strings::Text;
use crate::system::battery::{Alert, Battery};
use crate::theme::clock::MINUTE_MS;
use crate::theme::home::DIAL_BESIDE_FROM;
use crate::ui::{Status, Tone, Ui};

/// What a full battery is, in the figure it has.
const FULL: f32 = 100.0;

/// The colour of the ring: that of power that comes in or is enough,
/// unless it runs out.
fn tone(battery: &Battery) -> Tone {
    match battery.alert() {
        Alert::None => Tone::Positive,
        Alert::Low | Alert::Critical => battery_tone(battery),
    }
}

pub(super) fn draw(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>) -> Result<()> {
    let lang = cx.lang;
    let Some(battery) = facts::battery(cx) else {
        let status = Status::empty(Text::BatteryNone.get(lang), "");
        let status = status.icon(Icon::BatteryEmpty, Tone::Tertiary);
        return ui.status(widget_id(Widget::Battery).child("none"), zone, status);
    };
    let saves = cx.models.system.is_some_and(|board| board.saver);
    let state = if saves {
        Text::BatterySaver
    } else {
        battery.label()
    };
    let minutes = battery.minutes_left.map(u64::from);
    let left = minutes.map(|minutes| duration(lang, minutes * MINUTE_MS));
    let is_wide = zone.width() >= DIAL_BESIDE_FROM;
    let line = match &left {
        Some(left) if is_wide => format!("{} \u{b7} {left}", state.get(lang)),
        Some(left) => left.clone(),
        None if is_wide => state.get(lang).to_owned(),
        None => String::new(),
    };
    let dial = Dial {
        widget: Widget::Battery,
        name: Text::HomeBattery.get(lang),
        done: f32::from(battery.percent) / FULL,
        tone: tone(&battery),
        mark: (battery_icon(&battery), battery_tone(&battery)),
        figure: &format!("{}%", battery.percent),
        title: Text::HomeBattery.get(lang),
        line: &line,
    };
    let row = dial::draw(ui, zone, &dial)?;
    if is_wide {
        return Ok(());
    }
    dial::under(ui, Widget::Battery, row, state.get(lang))
}
