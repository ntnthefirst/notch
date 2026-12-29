//! Read-only: these tests look at the sound devices of this machine and
//! change nothing on them. No volume, no mute and no default device is
//! ever set, and no settings page is opened. They pass on a machine with
//! no devices at all, and they never print a device name.

use super::*;
use crate::platform::com::{Apartment, Threading};

#[test]
fn the_outputs_are_listed_with_at_most_one_default() {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let devices = Devices::open().unwrap();
    let outputs = devices.outputs().unwrap();
    for (index, output) in outputs.iter().enumerate() {
        assert!(!output.id.is_empty());
        let earlier = &outputs[..index];
        assert!(earlier.iter().all(|other| other.id != output.id));
    }
    let defaults = outputs.iter().filter(|output| output.is_default).count();
    assert!(defaults <= 1);
    if outputs.is_empty() {
        assert_eq!(defaults, 0);
    }
}

#[test]
fn the_volume_of_the_default_output_can_be_read() {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let devices = Devices::open().unwrap();
    let Some(output) = devices.default_output().unwrap() else {
        // No output on this machine.
        return;
    };
    let volume = output.volume().unwrap();
    assert!((0.0..=1.0).contains(&volume));
    let muted = output.is_muted().unwrap();
    // Reading twice changes nothing.
    assert_eq!(output.is_muted().unwrap(), muted);
}

#[test]
fn the_mute_of_the_microphones_can_be_read() {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let devices = Devices::open().unwrap();
    // None on a machine without a microphone, never more than the two
    // roles that are read.
    let microphones = devices.default_microphones().unwrap();
    assert!(microphones.len() <= 2);
    for microphone in &microphones {
        let muted = microphone.is_muted().unwrap();
        assert_eq!(microphone.is_muted().unwrap(), muted);
    }
}

#[test]
fn watchers_go_on_and_come_off_again() {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let devices = Devices::open().unwrap();
    // Listening changes nothing on a device.
    let device_watch = devices.watch(|_| {}).unwrap();
    if let Some(output) = devices.default_output().unwrap() {
        let volume_watch = output.watch(|_| {}).unwrap();
        drop(volume_watch);
        // The device is still readable after its watcher is gone.
        output.volume().unwrap();
    }
    drop(device_watch);
    devices.outputs().unwrap();
}
