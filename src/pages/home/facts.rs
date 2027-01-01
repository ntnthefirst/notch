//! What there is at a moment, read from the models the page is lent.

use super::super::context::{CalendarState, Context};
use super::super::page::PageId;
use super::super::smart::{self, Showing};
use super::choose::{Charge, Facts, Matter};
use super::{media, notes};
use crate::settings::home::Widget;
use crate::system::battery::{Alert, Battery};

/// The battery, on a PC that has one.
pub(super) fn battery(cx: &Context<'_>) -> Option<Battery> {
    cx.models.system?.battery
}

fn charge(cx: &Context<'_>) -> Charge {
    match battery(cx) {
        Some(battery) if battery.alert() != Alert::None => Charge::Low,
        Some(battery) if battery.is_charging() => Charge::Charging,
        _ => Charge::None,
    }
}

const fn matter(showing: &Showing<'_>) -> Matter {
    match showing {
        Showing::Question(_) | Showing::Meeting(_) | Showing::Call(_) | Showing::Job(_) => {
            Matter::Urgent
        }
        Showing::Offers(_) => Matter::Offer,
        // These have a widget of their own, or are no matter at all.
        Showing::Focus(_) | Showing::Timer(_) | Showing::Music(_) | Showing::Clock => Matter::None,
    }
}

fn has_files(cx: &Context<'_>) -> bool {
    let tray = cx.models.tray.as_ref();
    tray.is_some_and(|tray| !tray.shelf.items().is_empty())
}

/// What the page chooses by, while `showing` is what matters most. A page
/// that is switched off is not brought up by what is on it.
pub(super) fn read(cx: &Context<'_>, showing: &Showing<'_>) -> Facts {
    let home = &cx.models.home;
    Facts {
        music: media::playing(cx).is_some(),
        calendar: !matches!(cx.models.calendar, CalendarState::None),
        matter: matter(showing),
        focus: smart::counting(cx).is_some(),
        battery: charge(cx),
        files: home.leads_to(PageId::Tray) && has_files(cx),
        tasks: home.leads_to(PageId::Notes) && notes::has_open_items(cx),
    }
}

/// Whether there still is something for `widget` to show. One that makes
/// way because its source went away has nothing left to fade out with.
pub(super) fn has_source(widget: Widget, cx: &Context<'_>, showing: &Showing<'_>) -> bool {
    match widget {
        Widget::Music => media::playing(cx).is_some(),
        Widget::Focus => smart::counting(cx).is_some(),
        Widget::Tray => has_files(cx),
        Widget::Battery => battery(cx).is_some(),
        Widget::Now => matter(showing) != Matter::None,
        Widget::Calendar | Widget::Clock | Widget::Notes | Widget::Clipboard => true,
    }
}
