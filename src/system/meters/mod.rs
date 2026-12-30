//! What the PC says about itself: its power, its processor, its memory.
//!
//! Windows sits behind [`Meters`]. A test profile gets the fake, so what
//! a test draws never depends on the PC it runs on.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemMeters;

use super::battery::{Power, Reading};
use crate::strings::{Lang, Text};
use crate::widgets::local::system::{CpuMeter, CpuTimes, Health, Memory};

/// The power state could not be read or followed. Holds the code Windows
/// gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unread(pub i32);

impl Unread {
    /// A short sentence for the user.
    pub fn sentence(self, lang: Lang) -> String {
        Text::BatteryUnread.with_code(lang, Some(self.0))
    }
}

/// What the app asks of the PC about itself. Every question only looks.
pub trait Meters {
    /// The power state now.
    fn power(&self) -> Result<Reading, Unread>;
    /// Has Windows send a message to the service window whenever the plug,
    /// the level or battery saver changes, and once right away. The host
    /// takes a new reading then; nothing polls.
    fn listen(&mut self) -> Result<(), Unread>;
    /// Processor time since Windows started. `None` when Windows will not
    /// say.
    fn processor(&self) -> Option<CpuTimes>;
    fn memory(&self) -> Option<Memory>;
}

/// One look at the computer, for a widget. `meter` remembers the reading
/// before, which the processor load is measured against, so the first
/// look has no load. What cannot be read is left out.
pub fn health(meters: &dyn Meters, meter: &mut CpuMeter) -> Health {
    let power = meters.power().ok();
    Health {
        cpu_percent: meters.processor().and_then(|times| meter.load(times)),
        memory: meters.memory(),
        battery: power.and_then(|reading| Power::from_reading(&reading).battery),
    }
}

#[cfg(test)]
mod tests {
    use super::fake::FakeMeters;
    use super::*;
    use crate::system::battery::Flow;

    const CHARGING: Reading = Reading {
        ac_line: 1,
        battery_flag: 8,
        percent: 64,
        status_flag: 0,
        seconds_left: u32::MAX,
    };

    const fn times(idle: u64, total: u64) -> Option<CpuTimes> {
        Some(CpuTimes { idle, total })
    }

    #[test]
    fn a_look_gathers_what_is_known() {
        let scene = FakeMeters::new();
        let meters: Box<dyn Meters> = Box::new(scene.clone());
        let mut meter = CpuMeter::new();
        scene.put_processor(times(100, 200));
        scene.put_power(Ok(CHARGING));
        let first = health(&*meters, &mut meter);
        assert_eq!(first.cpu_percent, None);
        assert_eq!(first.memory, None);
        let battery = first.battery.unwrap();
        assert_eq!((battery.percent, battery.flow), (64, Flow::Charging));

        let memory = Memory {
            total_bytes: 8,
            free_bytes: 2,
        };
        scene.put_processor(times(150, 300));
        scene.put_memory(Some(memory));
        let second = health(&*meters, &mut meter);
        assert_eq!(second.cpu_percent, Some(50.0));
        assert_eq!(second.memory, Some(memory));
    }

    #[test]
    fn a_power_state_that_cannot_be_read_is_said_and_left_out() {
        let scene = FakeMeters::new();
        let mut meters = scene.clone();
        // A PC without a battery, which is no failure.
        assert!(meters.power().is_ok());
        assert_eq!(health(&meters, &mut CpuMeter::new()).battery, None);

        scene.put_power(Err(Unread(-2_147_024_891)));
        assert_eq!(health(&meters, &mut CpuMeter::new()).battery, None);
        let failure = meters.listen().unwrap_err();
        assert!(!scene.is_listening());
        for lang in Lang::ALL {
            let sentence = failure.sentence(lang);
            assert!(sentence.ends_with("(0x80070005)"), "{sentence}");
        }
        scene.put_power(Ok(CHARGING));
        meters.listen().unwrap();
        assert!(scene.is_listening());
    }
}
