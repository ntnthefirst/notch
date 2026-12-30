use super::*;
use crate::strings::Lang;

/// A laptop on battery, without an estimate of the time left.
fn draining(percent: u8) -> Reading {
    Reading {
        ac_line: 0,
        battery_flag: 0,
        percent,
        status_flag: 0,
        seconds_left: UNKNOWN_SECONDS,
    }
}

fn plugged(percent: u8, flag: u8) -> Reading {
    Reading {
        ac_line: 1,
        battery_flag: flag,
        ..draining(percent)
    }
}

fn battery_of(reading: Reading) -> Option<Battery> {
    Power::from_reading(&reading).battery
}

#[test]
fn a_desktop_pc_has_no_battery_and_that_is_fine() {
    let desktop = Reading {
        ac_line: 1,
        battery_flag: FLAG_NO_BATTERY,
        percent: UNKNOWN,
        status_flag: 0,
        seconds_left: UNKNOWN_SECONDS,
    };
    let power = Power::from_reading(&desktop);
    assert_eq!(power.battery, None);
    assert!(!power.saver);
    for lang in Lang::ALL {
        assert!(NO_BATTERY.get(lang).ends_with('.'));
    }
}

#[test]
fn a_reading_windows_knows_nothing_about_shows_no_battery() {
    let unknown = Reading {
        ac_line: UNKNOWN,
        battery_flag: UNKNOWN,
        percent: UNKNOWN,
        status_flag: 0,
        seconds_left: UNKNOWN_SECONDS,
    };
    assert_eq!(battery_of(unknown), None);
    // A battery is there, but its level is not known or makes no sense.
    assert_eq!(battery_of(draining(UNKNOWN)), None);
    assert_eq!(battery_of(draining(101)), None);
}

#[test]
fn the_flow_follows_the_plug_and_the_charging_bit() {
    let cases = [
        (draining(55), Flow::Draining),
        (plugged(55, FLAG_CHARGING), Flow::Charging),
        (plugged(100, 0), Flow::PluggedIn),
        // Held at 80% by battery care: plugged in, not charging.
        (plugged(80, 1), Flow::PluggedIn),
        // The other flag bits (high, low, critical) do not matter.
        (plugged(7, FLAG_CHARGING | 4), Flow::Charging),
        // Charging says enough, whatever is said about the plug.
        (
            Reading {
                battery_flag: FLAG_CHARGING,
                ..draining(30)
            },
            Flow::Charging,
        ),
        // An unknown plug state with a battery that is not charging.
        (
            Reading {
                ac_line: UNKNOWN,
                ..draining(40)
            },
            Flow::Draining,
        ),
    ];
    for (reading, flow) in cases {
        assert_eq!(
            battery_of(reading).map(|b| b.flow),
            Some(flow),
            "{reading:?}"
        );
    }
}

#[test]
fn a_battery_that_charges_is_plugged_in() {
    let asked = |reading| battery_of(reading).map(|b| (b.is_charging(), b.is_plugged_in()));
    assert_eq!(asked(plugged(50, FLAG_CHARGING)), Some((true, true)));
    assert_eq!(asked(plugged(50, 0)), Some((false, true)));
    assert_eq!(asked(draining(50)), Some((false, false)));
}

#[test]
fn time_left_is_only_given_while_draining_and_known() {
    let with_time = |reading: Reading, seconds_left| Reading {
        seconds_left,
        ..reading
    };
    let minutes = |reading| battery_of(reading).and_then(|b| b.minutes_left);
    assert_eq!(minutes(draining(50)), None);
    assert_eq!(minutes(with_time(draining(50), 0)), Some(0));
    assert_eq!(minutes(with_time(draining(50), 1)), Some(1));
    assert_eq!(minutes(with_time(draining(50), 60)), Some(1));
    assert_eq!(minutes(with_time(draining(50), 8_100)), Some(135));
    assert_eq!(
        minutes(with_time(draining(50), u32::MAX - 1)),
        Some(71_582_789)
    );
    // Windows sometimes leaves an old estimate standing after the plug
    // went in. It means nothing then.
    assert_eq!(minutes(with_time(plugged(50, FLAG_CHARGING), 8_100)), None);
    assert_eq!(minutes(with_time(plugged(100, 0), 8_100)), None);
}

#[test]
fn only_a_draining_battery_raises_an_alert() {
    let alert = |reading| battery_of(reading).map(|b| b.alert());
    assert_eq!(alert(draining(100)), Some(Alert::None));
    assert_eq!(alert(draining(BATTERY_LOW_PERCENT + 1)), Some(Alert::None));
    assert_eq!(alert(draining(BATTERY_LOW_PERCENT)), Some(Alert::Low));
    assert_eq!(
        alert(draining(BATTERY_CRITICAL_PERCENT + 1)),
        Some(Alert::Low)
    );
    assert_eq!(
        alert(draining(BATTERY_CRITICAL_PERCENT)),
        Some(Alert::Critical)
    );
    assert_eq!(alert(draining(0)), Some(Alert::Critical));
    assert_eq!(alert(plugged(3, FLAG_CHARGING)), Some(Alert::None));
    assert_eq!(alert(plugged(3, 0)), Some(Alert::None));
}

#[test]
fn every_flow_has_its_own_words() {
    let labels = [
        battery_of(draining(50)),
        battery_of(plugged(50, FLAG_CHARGING)),
        battery_of(plugged(50, 0)),
    ]
    .map(|battery| battery.map(|b| b.label()));
    assert_eq!(labels[0], Some(Text::BatteryOnBattery));
    assert_eq!(labels[1], Some(Text::BatteryCharging));
    assert_eq!(labels[2], Some(Text::BatteryPluggedIn));
    for lang in Lang::ALL {
        assert_ne!(SAVER_ON.get(lang), TIME_LEFT.get(lang));
    }
}

#[test]
fn the_first_reading_reports_everything() {
    let mut tracker = Tracker::new();
    assert_eq!(tracker.power(), None);
    let changes = tracker.update(&draining(50));
    assert_eq!(changes.saver, Some(false));
    assert!(changes.battery);
    assert!(changes.any());
    assert_eq!(tracker.power(), Some(Power::from_reading(&draining(50))));
}

#[test]
fn the_same_reading_again_changes_nothing() {
    let mut tracker = Tracker::new();
    tracker.update(&draining(50));
    let changes = tracker.update(&draining(50));
    assert_eq!(changes, Changes::default());
    assert!(!changes.any());
}

#[test]
fn battery_saver_is_reported_once_each_way() {
    let saving = |on: bool| Reading {
        status_flag: u8::from(on),
        ..draining(18)
    };
    let mut tracker = Tracker::new();
    tracker.update(&saving(false));
    let on = tracker.update(&saving(true));
    assert_eq!(on.saver, Some(true));
    assert!(!on.battery);
    assert_eq!(tracker.update(&saving(true)).saver, None);
    assert_eq!(tracker.update(&saving(false)).saver, Some(false));
    assert_eq!(tracker.update(&saving(false)).saver, None);
}

#[test]
fn a_pc_that_starts_in_battery_saver_says_so_at_once() {
    let mut tracker = Tracker::new();
    let reading = Reading {
        status_flag: 1,
        ..draining(15)
    };
    assert_eq!(tracker.update(&reading).saver, Some(true));
}

#[test]
fn level_flow_and_time_each_count_as_a_battery_change() {
    let mut tracker = Tracker::new();
    tracker.update(&draining(50));
    let steps = [
        draining(49),
        Reading {
            seconds_left: 7_200,
            ..draining(49)
        },
        plugged(49, FLAG_CHARGING),
        plugged(49, 0),
    ];
    for reading in steps {
        let changes = tracker.update(&reading);
        assert!(changes.battery, "{reading:?}");
        assert_eq!(changes.saver, None, "{reading:?}");
    }
}

#[test]
fn a_battery_that_goes_away_or_comes_back_is_a_change() {
    let none = Reading {
        battery_flag: FLAG_NO_BATTERY,
        ..plugged(UNKNOWN, 0)
    };
    let mut tracker = Tracker::new();
    tracker.update(&plugged(90, 0));
    assert!(tracker.update(&none).battery);
    assert!(!tracker.update(&none).battery);
    assert!(tracker.update(&plugged(90, 0)).battery);
}

#[test]
fn seconds_that_do_not_fill_a_minute_change_nothing() {
    let at = |seconds_left| Reading {
        seconds_left,
        ..draining(50)
    };
    let mut tracker = Tracker::new();
    tracker.update(&at(3_600));
    assert!(!tracker.update(&at(3_590)).battery);
    assert!(tracker.update(&at(3_500)).battery);
}
