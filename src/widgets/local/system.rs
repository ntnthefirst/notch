//! System health: processor load, memory and battery as widget data.
//!
//! The readings come from small wrappers in `platform`; everything here is
//! arithmetic on them, so it can be tested with made-up readings. The
//! battery is the one of the system page.

use crate::json::{Number, Object, Value};
use crate::system::battery::Battery;

const BYTES_PER_GB: f64 = 1024.0 * 1024.0 * 1024.0;

/// Processor time since the computer started, over all processors, in
/// whatever unit the system counts. Only differences between two readings
/// mean something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuTimes {
    pub idle: u64,
    /// Idle and busy time together.
    pub total: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub total_bytes: u64,
    pub free_bytes: u64,
}

/// Turns readings of processor time into a load. The load is what happened
/// between two readings, so the first one gives nothing yet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CpuMeter {
    last: Option<CpuTimes>,
}

impl CpuMeter {
    pub const fn new() -> Self {
        Self { last: None }
    }

    /// The share of time the processors were busy since the reading
    /// before, from 0 to 100. Nothing for the first reading, or when no
    /// time passed, or when the counters ran backwards.
    pub fn load(&mut self, now: CpuTimes) -> Option<f64> {
        let before = self.last.replace(now)?;
        let total = now.total.checked_sub(before.total)?;
        let idle = now.idle.checked_sub(before.idle)?;
        if total == 0 {
            return None;
        }
        let busy = total.saturating_sub(idle);
        Some(busy as f64 / total as f64 * 100.0)
    }
}

/// One look at the computer. A part that could not be read is left out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Health {
    pub cpu_percent: Option<f64>,
    pub memory: Option<Memory>,
    pub battery: Option<Battery>,
}

/// The data a widget with the `system` source sees:
/// `cpu.percent`, `memory.percent`, `memory.used_gb`, `memory.free_gb`,
/// `memory.total_gb`, `battery.percent`, `battery.charging` and
/// `battery.plugged_in`. A part that is not known is not there, and shows
/// as a missing value.
pub fn data(health: &Health) -> Value {
    let mut root = Object::new();
    if let Some(percent) = health.cpu_percent {
        let mut cpu = Object::new();
        put(&mut cpu, "percent", percent.clamp(0.0, 100.0));
        root.insert("cpu", cpu);
    }
    if let Some(memory) = health.memory.filter(|memory| memory.total_bytes > 0) {
        let total = memory.total_bytes as f64;
        let free = memory.free_bytes.min(memory.total_bytes) as f64;
        let mut object = Object::new();
        put(&mut object, "percent", (total - free) / total * 100.0);
        put(&mut object, "used_gb", (total - free) / BYTES_PER_GB);
        put(&mut object, "free_gb", free / BYTES_PER_GB);
        put(&mut object, "total_gb", total / BYTES_PER_GB);
        root.insert("memory", object);
    }
    if let Some(battery) = health.battery {
        let mut object = Object::new();
        put(&mut object, "percent", f64::from(battery.percent.min(100)));
        object.insert("charging", battery.is_charging());
        object.insert("plugged_in", battery.is_plugged_in());
        root.insert("battery", object);
    }
    Value::Object(root)
}

fn put(object: &mut Object, key: &str, value: f64) {
    if let Some(number) = Number::from_f64(value) {
        object.insert(key, number);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::battery::Flow;

    const fn battery(percent: u8, flow: Flow) -> Battery {
        Battery {
            percent,
            flow,
            minutes_left: None,
        }
    }

    const fn times(idle: u64, total: u64) -> CpuTimes {
        CpuTimes { idle, total }
    }

    fn number(data: &Value, path: &str) -> Option<f64> {
        data.lookup(path).and_then(Value::as_f64)
    }

    #[test]
    fn the_load_is_the_busy_share_between_two_readings() {
        let mut meter = CpuMeter::new();
        assert_eq!(meter.load(times(1000, 2000)), None);
        assert_eq!(meter.load(times(1750, 3000)), Some(25.0));
        assert_eq!(meter.load(times(1750, 4000)), Some(100.0));
        assert_eq!(meter.load(times(2750, 5000)), Some(0.0));
    }

    #[test]
    fn readings_that_make_no_sense_give_no_load() {
        let mut meter = CpuMeter::new();
        meter.load(times(100, 200));
        // No time passed.
        assert_eq!(meter.load(times(100, 200)), None);
        // The counters ran backwards, as after a restart of the counting.
        assert_eq!(meter.load(times(10, 20)), None);
        // The next reading is measured from the new start.
        assert_eq!(meter.load(times(60, 120)), Some(50.0));
        // More idle time than time: never below zero.
        assert_eq!(meter.load(times(500, 220)), Some(0.0));
        let mut meter = CpuMeter::new();
        meter.load(times(0, 0));
        assert_eq!(meter.load(times(u64::MAX, u64::MAX)), Some(0.0));
    }

    #[test]
    fn every_part_that_is_known_becomes_data() {
        let gb = 1024 * 1024 * 1024;
        let data = data(&Health {
            cpu_percent: Some(12.5),
            memory: Some(Memory {
                total_bytes: 16 * gb,
                free_bytes: 4 * gb,
            }),
            battery: Some(battery(80, Flow::PluggedIn)),
        });
        assert_eq!(number(&data, "cpu.percent"), Some(12.5));
        assert_eq!(number(&data, "memory.percent"), Some(75.0));
        assert_eq!(number(&data, "memory.used_gb"), Some(12.0));
        assert_eq!(number(&data, "memory.free_gb"), Some(4.0));
        assert_eq!(number(&data, "memory.total_gb"), Some(16.0));
        assert_eq!(number(&data, "battery.percent"), Some(80.0));
        let flag = |path| data.lookup(path).and_then(Value::as_bool);
        assert_eq!(flag("battery.charging"), Some(false));
        assert_eq!(flag("battery.plugged_in"), Some(true));
    }

    #[test]
    fn a_widget_hears_which_way_the_charge_is_going() {
        for (flow, charging, plugged_in) in [
            (Flow::Charging, true, true),
            (Flow::PluggedIn, false, true),
            (Flow::Draining, false, false),
        ] {
            let data = data(&Health {
                battery: Some(battery(40, flow)),
                ..Health::default()
            });
            let flag = |path| data.lookup(path).and_then(Value::as_bool);
            assert_eq!(flag("battery.charging"), Some(charging), "{flow:?}");
            assert_eq!(flag("battery.plugged_in"), Some(plugged_in), "{flow:?}");
        }
    }

    #[test]
    fn a_part_that_is_not_known_is_left_out() {
        let nothing = data(&Health::default());
        assert_eq!(nothing, Value::Object(Object::new()));

        let no_battery = data(&Health {
            cpu_percent: Some(3.0),
            ..Health::default()
        });
        assert!(no_battery.lookup("battery").is_none());
        assert!(no_battery.lookup("memory.percent").is_none());

        let no_memory = data(&Health {
            memory: Some(Memory {
                total_bytes: 0,
                free_bytes: 0,
            }),
            ..Health::default()
        });
        assert!(no_memory.lookup("memory").is_none());
    }

    #[test]
    fn readings_out_of_range_stay_in_range() {
        let data = data(&Health {
            cpu_percent: Some(140.0),
            memory: Some(Memory {
                total_bytes: 100,
                free_bytes: 500,
            }),
            battery: Some(battery(250, Flow::Draining)),
        });
        assert_eq!(number(&data, "cpu.percent"), Some(100.0));
        assert_eq!(number(&data, "memory.percent"), Some(0.0));
        assert_eq!(number(&data, "battery.percent"), Some(100.0));
        let not_a_number = super::data(&Health {
            cpu_percent: Some(f64::NAN),
            ..Health::default()
        });
        assert!(not_a_number.lookup("cpu.percent").is_none());
    }
}
