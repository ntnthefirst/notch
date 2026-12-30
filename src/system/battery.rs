//! The battery and battery saver, as the system page shows them.
//!
//! Windows reports power as a handful of loose bytes. [`Reading`] holds
//! them as they came and [`Power`] is what they mean. [`Tracker`] keeps the
//! last state and says what is different after each new reading, so the
//! host redraws only then and switches to its solid look exactly when
//! battery saver goes on or off.
//!
//! Nothing here asks Windows anything. The host takes a reading when
//! Windows says that power changed, never on a timer.

use crate::strings::Text;
use crate::theme::system::{BATTERY_CRITICAL_PERCENT, BATTERY_LOW_PERCENT};

/// Shown instead of a level on a PC without a battery.
pub const NO_BATTERY: Text = Text::BatteryNone;
/// Shown while battery saver is on.
pub const SAVER_ON: Text = Text::BatterySaver;
/// The label before the time a draining battery still lasts.
pub const TIME_LEFT: Text = Text::BatteryRemaining;

/// The value Windows uses in every byte field for "not known".
const UNKNOWN: u8 = 255;
/// The same for the seconds of battery life.
const UNKNOWN_SECONDS: u32 = u32::MAX;
/// Bit of the battery flag: the battery is charging.
const FLAG_CHARGING: u8 = 8;
/// Bit of the battery flag: this PC has no battery.
const FLAG_NO_BATTERY: u8 = 128;
const AC_ONLINE: u8 = 1;
const SECONDS_PER_MINUTE: u32 = 60;

// A critical battery is also a low one, never the other way round.
const _: () = assert!(BATTERY_CRITICAL_PERCENT < BATTERY_LOW_PERCENT);

/// What Windows reported, unjudged: the fields of `SYSTEM_POWER_STATUS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// 0 on battery, 1 plugged in, 255 not known.
    pub ac_line: u8,
    /// Bit flags: 8 charging, 128 no battery. 255 not known.
    pub battery_flag: u8,
    /// 0 to 100, or 255 when not known.
    pub percent: u8,
    /// 1 while battery saver is on.
    pub status_flag: u8,
    /// Seconds of battery life left, or `u32::MAX` when not known.
    pub seconds_left: u32,
}

/// Which way the charge is going.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Charging,
    /// Plugged in without charging: full, or held at a limit by the
    /// maker's battery care.
    PluggedIn,
    Draining,
}

/// How much a draining battery needs attention.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Alert {
    None,
    Low,
    Critical,
}

/// A battery whose level is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    /// 0 to 100.
    pub percent: u8,
    pub flow: Flow,
    /// Whole minutes of use left, when Windows has an estimate. Only ever
    /// present while draining.
    pub minutes_left: Option<u32>,
}

impl Battery {
    pub fn is_charging(&self) -> bool {
        self.flow == Flow::Charging
    }

    /// Whether the charger is connected. A battery that charges is.
    pub fn is_plugged_in(&self) -> bool {
        self.flow != Flow::Draining
    }

    /// The words beside the level.
    pub const fn label(&self) -> Text {
        match self.flow {
            Flow::Charging => Text::BatteryCharging,
            Flow::PluggedIn => Text::BatteryPluggedIn,
            Flow::Draining => Text::BatteryOnBattery,
        }
    }

    /// Whether the level should stand out. A battery that is plugged in
    /// is being taken care of, however empty it is.
    pub fn alert(&self) -> Alert {
        match self.flow {
            Flow::Draining if self.percent <= BATTERY_CRITICAL_PERCENT => Alert::Critical,
            Flow::Draining if self.percent <= BATTERY_LOW_PERCENT => Alert::Low,
            _ => Alert::None,
        }
    }
}

/// The power state of this PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Power {
    /// `None` on a PC without a battery, which is as normal as having one,
    /// and for a battery that will not say how full it is.
    pub battery: Option<Battery>,
    /// Battery saver is on. The panel then draws its solid look.
    pub saver: bool,
}

impl Power {
    pub fn from_reading(reading: &Reading) -> Self {
        Self {
            battery: battery(reading),
            saver: reading.status_flag == 1,
        }
    }
}

fn battery(reading: &Reading) -> Option<Battery> {
    let flag = reading.battery_flag;
    if flag == UNKNOWN || flag & FLAG_NO_BATTERY != 0 || reading.percent > 100 {
        return None;
    }
    let flow = if flag & FLAG_CHARGING != 0 {
        Flow::Charging
    } else if reading.ac_line == AC_ONLINE {
        Flow::PluggedIn
    } else {
        Flow::Draining
    };
    let minutes_left = (flow == Flow::Draining && reading.seconds_left != UNKNOWN_SECONDS)
        .then(|| reading.seconds_left.div_ceil(SECONDS_PER_MINUTE));
    Some(Battery {
        percent: reading.percent,
        flow,
        minutes_left,
    })
}

/// What a new reading changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// Battery saver went on or off, with its new state. This is the
    /// moment to switch between the glass and the solid look.
    pub saver: Option<bool>,
    /// The level, the direction of the charge or the time left differs,
    /// or a battery appeared or went away.
    pub battery: bool,
}

impl Changes {
    pub const fn any(&self) -> bool {
        self.saver.is_some() || self.battery
    }
}

/// Remembers the last power state and reports only what differs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tracker {
    last: Option<Power>,
}

impl Tracker {
    pub const fn new() -> Self {
        Self { last: None }
    }

    /// The state after the last reading; `None` before the first one.
    pub const fn power(&self) -> Option<Power> {
        self.last
    }

    /// Takes in a reading. The first one reports everything as changed,
    /// so the host needs no separate start-up path.
    pub fn update(&mut self, reading: &Reading) -> Changes {
        let now = Power::from_reading(reading);
        let changes = match self.last {
            None => Changes {
                saver: Some(now.saver),
                battery: true,
            },
            Some(before) => Changes {
                saver: (before.saver != now.saver).then_some(now.saver),
                battery: before.battery != now.battery,
            },
        };
        self.last = Some(now);
        changes
    }
}

#[cfg(test)]
mod tests;
