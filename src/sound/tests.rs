//! The port, driven through its fake. The real one is a manual check.

use std::sync::mpsc;

use super::fake::{Call, FakeSound};
use super::*;

const QUIET: Level = Level {
    volume: 0.2,
    muted: false,
};

#[test]
fn a_pc_without_devices_says_so_in_a_sentence() {
    let mut sound = FakeSound::new();
    assert_eq!(sound.output(), Ok(None));
    assert_eq!(sound.microphone_muted(), Ok(None));
    assert_eq!(sound.outputs(), Ok(Vec::new()));
    assert_eq!(sound.set_volume(0.5), Err(SoundError::NoOutput));
    assert_eq!(
        sound.set_microphone_muted(true),
        Err(SoundError::NoMicrophone)
    );
    // Asked for all the same.
    let asked = [Call::SetVolume(0.5), Call::SetMicrophoneMuted(true)];
    assert_eq!(sound.calls(), asked);
}

#[test]
fn the_level_goes_where_it_is_set_and_everyone_hears_of_it() {
    let scene = FakeSound::new();
    scene.put_output(Some(QUIET));
    scene.put_microphone(Some(false));
    let mut sound: Box<dyn Sound> = Box::new(scene.clone());
    let (sender, changes) = mpsc::channel();
    let notify = move |change| {
        let _ = sender.send(change);
    };
    sound.watch(Box::new(notify)).unwrap();

    sound.set_volume(0.6).unwrap();
    sound.set_muted(true).unwrap();
    sound.set_microphone_muted(true).unwrap();
    let after = Level {
        volume: 0.6,
        muted: true,
    };
    assert_eq!(sound.output(), Ok(Some(after)));
    assert_eq!(sound.microphone_muted(), Ok(Some(true)));

    // The volume keys, and another output.
    scene.turn(QUIET);
    scene.put_output(None);
    sound.stop_watching();
    scene.turn(QUIET);

    let own: Vec<_> = changes
        .iter()
        .map(|change| match change {
            Change::Output(change) | Change::Microphone(change) => Some(change.own),
            Change::Devices(_) => None,
        })
        .collect();
    assert_eq!(own, [Some(true), Some(true), Some(true), Some(false), None]);
    assert!(!scene.is_watched());
}

#[test]
fn a_failure_is_passed_on_and_changes_nothing() {
    let scene = FakeSound::new();
    scene.put_output(Some(QUIET));
    let mut sound = scene.clone();
    let refused = SoundError::Output(-2_147_024_891);
    scene.fail_with(Some(refused));
    assert_eq!(sound.output(), Err(refused));
    assert_eq!(sound.set_volume(1.0), Err(refused));
    assert_eq!(sound.choose_output(), Err(refused));
    assert_eq!(scene.level(), Some(QUIET));

    scene.fail_with(None);
    assert_eq!(sound.output(), Ok(Some(QUIET)));
}

#[test]
fn every_failure_has_a_sentence_of_its_own() {
    let all = [
        SoundError::NoOutput,
        SoundError::NoMicrophone,
        SoundError::Output(5),
        SoundError::Microphone(5),
        SoundError::Settings(5),
    ];
    for lang in Lang::ALL {
        for (index, error) in all.iter().enumerate() {
            let sentence = error.sentence(lang);
            assert!(sentence.contains('.'), "{sentence}");
            assert!(all[..index].iter().all(|e| e.sentence(lang) != sentence));
        }
        let with_code = SoundError::Output(-2_147_024_891).sentence(lang);
        assert!(with_code.ends_with("(0x80070005)"), "{with_code}");
    }
}
