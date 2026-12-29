//! Who uses the microphone and the camera, read from where Windows keeps
//! track of it for the privacy settings.
//!
//! Below `CapabilityAccessManager\ConsentStore` of the signed-in user,
//! each device has a key per app: packaged apps by their package family
//! name, other programs below `NonPackaged` by the path of their
//! executable with `#` for every backslash. Each holds the last time the
//! app started and stopped using the device; the stop time is zero while
//! it is in use.
//!
//! A crash or a power cut can leave a record saying "in use" forever.
//! Nothing keeps a device across a restart of Windows, so such a record
//! is handed over as stopped, see [`close_if_left_open`].
//!
//! Read-only: nothing here writes to the registry.

use std::sync::Arc;
use std::thread::{self, JoinHandle};

use windows::core::Result;

use super::event::{Event, Woken, wait_any};
use super::registry::Key;
use super::time::{filetime_to_unix_ms, started_unix_ms};
use crate::calls::{AppRef, Device, Usage};
use crate::theme::calls as limits;

const STORE: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
const NON_PACKAGED: &str = "NonPackaged";
const STARTED: &str = "LastUsedTimeStart";
const STOPPED: &str = "LastUsedTimeStop";

const DEVICES: [Device; 2] = [Device::Microphone, Device::Webcam];

fn open(device: Device) -> Result<Key> {
    let name = match device {
        Device::Microphone => "microphone",
        Device::Webcam => "webcam",
    };
    Key::open_user(&format!(r"{STORE}\{name}"))
}

/// Every record of microphone and camera use. A device that has no
/// records, as on a PC without a camera, simply adds none; it is an error
/// only when neither can be read.
pub fn read() -> Result<Vec<Usage>> {
    let mut records = Vec::new();
    let mut failure = None;
    for device in DEVICES {
        match open(device) {
            Ok(key) => read_device(device, &key, &mut records),
            Err(error) => failure = Some(error),
        }
    }
    let windows_started = started_unix_ms();
    for record in &mut records {
        close_if_left_open(record, windows_started);
    }
    match failure {
        Some(error) if records.is_empty() => Err(error),
        _ => Ok(records),
    }
}

fn read_device(device: Device, key: &Key, records: &mut Vec<Usage>) {
    let packaged = key
        .subkeys(limits::USAGE_RECORDS_MAX)
        .into_iter()
        .filter(|name| !name.eq_ignore_ascii_case(NON_PACKAGED));
    for name in packaged {
        records.extend(record(device, key, &name, AppRef::Packaged(name.clone())));
    }
    if let Ok(programs) = key.open_child(NON_PACKAGED) {
        for name in programs.subkeys(limits::USAGE_RECORDS_MAX) {
            let app = AppRef::Program(program_path(&name));
            records.extend(record(device, &programs, &name, app));
        }
    }
}

/// The record of one app. `None` for an app that never used the device:
/// it has a key for its permission, but no times.
fn record(device: Device, parent: &Key, name: &str, app: AppRef) -> Option<Usage> {
    let started = parent.qword(name, STARTED)?;
    let stopped = parent.qword(name, STOPPED).unwrap_or(0);
    Some(Usage {
        device,
        app,
        started_unix_ms: filetime_to_unix_ms(started),
        // Only a real zero means "in use". A stop time is never so old
        // that it becomes zero by itself, but if one were, the device
        // would wrongly count as in use.
        stopped_unix_ms: if stopped == 0 {
            0
        } else {
            filetime_to_unix_ms(stopped).max(1)
        },
    })
}

/// Closes a record that says "in use" since clearly before Windows
/// started. Its app cannot still hold the device; it stopped at the latest
/// when Windows started.
fn close_if_left_open(record: &mut Usage, windows_started_unix_ms: u64) {
    let latest_start = windows_started_unix_ms.saturating_sub(limits::RESTART_MARGIN_MS);
    if record.in_use() && record.started_unix_ms < latest_start {
        record.stopped_unix_ms = windows_started_unix_ms.max(1);
    }
}

/// The path of a program from the name of its key, where every backslash
/// was written as `#`.
fn program_path(key_name: &str) -> String {
    key_name.replace('#', "\\")
}

/// Tells when the records change, without polling: its thread sleeps
/// until Windows signals a change. Dropping it stops the thread and waits
/// for it.
pub struct Watcher {
    stop: Arc<Event>,
    thread: Option<JoinHandle<()>>,
}

/// One device key with the event Windows sets when it changes.
struct Watched {
    key: Key,
    changed: Event,
}

/// Calls `on_change` on a thread of its own every time an app starts or
/// stops using the microphone or the camera, and when an app uses one for
/// the first time. Read the records again in answer to it. Fails when
/// Windows cannot watch either device.
pub fn watch(on_change: impl FnMut() + Send + 'static) -> Result<Watcher> {
    let mut watched = Vec::new();
    let mut failure = None;
    for device in DEVICES {
        match watch_device(device) {
            Ok(entry) => watched.push(entry),
            Err(error) => failure = Some(error),
        }
    }
    if let (true, Some(error)) = (watched.is_empty(), failure) {
        return Err(error);
    }
    let stop = Arc::new(Event::new()?);
    let stopper = Arc::clone(&stop);
    let thread = thread::Builder::new()
        .name("device use".to_owned())
        .spawn(move || run(&stopper, &watched, on_change))?;
    Ok(Watcher {
        stop,
        thread: Some(thread),
    })
}

fn watch_device(device: Device) -> Result<Watched> {
    let watched = Watched {
        key: open(device)?,
        changed: Event::new()?,
    };
    watched.key.notify_once(&watched.changed)?;
    Ok(watched)
}

fn run(stop: &Event, watched: &[Watched], mut on_change: impl FnMut()) {
    let mut events = vec![stop];
    events.extend(watched.iter().map(|entry| &entry.changed));
    // Position zero is the request to stop; so is any failure to wait.
    while let Ok(Woken::By(position @ 1..)) = wait_any(&events, None) {
        let settled = wait_any(&[stop], Some(limits::USAGE_SETTLE_MS));
        if !matches!(settled, Ok(Woken::TimedOut)) {
            return;
        }
        // Asked again before the host reads, so a change that comes in
        // between is not lost: it sets the event for the next round.
        let rearmed = watched
            .get(position - 1)
            .map(|entry| entry.key.notify_once(&entry.changed));
        on_change();
        if !matches!(rearmed, Some(Ok(()))) {
            return;
        }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        // If the event cannot be set the thread cannot be woken; leaving
        // it asleep is better than waiting for it forever.
        if self.stop.set().is_ok()
            && let Some(thread) = self.thread.take()
        {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use super::*;

    #[test]
    fn key_names_turn_back_into_paths() {
        assert_eq!(
            program_path("C:#Program Files#Zoom#bin#Zoom.exe"),
            r"C:\Program Files\Zoom\bin\Zoom.exe"
        );
        assert_eq!(program_path("plain"), "plain");
    }

    #[test]
    fn a_record_left_open_before_a_restart_is_closed() {
        const STARTED: u64 = 1_750_000_000_000;
        let record = |started, stopped| Usage {
            device: Device::Microphone,
            app: AppRef::Packaged("MSTeams_8wekyb3d8bbwe".to_owned()),
            started_unix_ms: started,
            stopped_unix_ms: stopped,
        };
        let closed = |mut usage: Usage| {
            close_if_left_open(&mut usage, STARTED);
            usage
        };

        // Left open by a crash, days before Windows started.
        let stale = closed(record(STARTED - 86_400_000, 0));
        assert!(!stale.in_use());
        assert_eq!(stale.stopped_unix_ms, STARTED);

        // In use since Windows started: a call that is going on.
        let live = record(STARTED + 60_000, 0);
        assert_eq!(closed(live.clone()), live);
        // Too close to the start to be sure: left alone.
        let close = record(STARTED - limits::RESTART_MARGIN_MS, 0);
        assert_eq!(closed(close.clone()), close);
        // Already stopped, whenever: left alone.
        let old = record(STARTED - 86_400_000, STARTED - 86_000_000);
        assert_eq!(closed(old.clone()), old);
    }

    /// Reads the real records of this PC. Tolerant: a PC may have none.
    /// Prints counts only, never which apps.
    #[test]
    fn the_records_of_this_pc_make_sense() {
        let Ok(records) = read() else {
            println!("device use: not readable on this PC");
            return;
        };
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let soon = (now + Duration::from_secs(86_400)).as_millis() as u64;
        for device in DEVICES {
            let of_device = records.iter().filter(|record| record.device == device);
            let in_use = of_device.clone().filter(|record| record.in_use()).count();
            println!("{device:?}: {} records, {in_use} in use", of_device.count());
        }
        for record in &records {
            let name = match &record.app {
                AppRef::Packaged(name) | AppRef::Program(name) => name,
            };
            assert!(!name.is_empty());
            assert!(!name.contains('#') || matches!(record.app, AppRef::Packaged(_)));
            assert!(record.started_unix_ms > 0);
            assert!(record.started_unix_ms < soon);
            assert!(record.stopped_unix_ms < soon);
        }
    }

    #[test]
    fn the_watcher_starts_and_stops_without_a_change() {
        let (changes, seen) = mpsc::channel();
        let Ok(watcher) = watch(move || {
            let _ = changes.send(());
        }) else {
            println!("device use: cannot be watched on this PC");
            return;
        };
        drop(watcher);
        // The thread is gone, and its end of the channel with it. Whether
        // an app happened to touch a device meanwhile does not matter.
        while seen.recv_timeout(Duration::from_secs(20)).is_ok() {}
    }
}
