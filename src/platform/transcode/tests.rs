//! The transcoder of Windows against clips of a second, written here and
//! never played. What this PC has no encoder for is expected to be
//! refused, not to work.

use std::fs;
use std::time::Duration;

use super::testing::{Clip, SOUND_BITS, flac_duration, seen, write_on_its_side};
use super::*;
use crate::platform::com::{Apartment, Threading};
use crate::platform::scratch::Scratch;

/// How far the length of a result may be off: encoders pad sound to
/// whole blocks, and a video ends on a whole frame.
const SLACK: Duration = Duration::from_millis(250);

fn close_to(found: Duration, wanted: Duration) -> bool {
    found + SLACK >= wanted && found <= wanted + SLACK
}

/// Transcodes into a new, empty file and returns how it went.
fn made(source: &Path, result: &Path, shape: Shape) -> std::result::Result<(), Failure> {
    fs::write(result, b"").unwrap();
    transcode(source, result, shape, &mut |_| true)
}

const PICTURE: Picture = Picture {
    width: 160,
    height: 120,
    bitrate: 400_000,
    rate: (10, 1),
};

#[test]
fn sound_is_written_in_every_format_this_pc_has_an_encoder_for() {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let scratch = Scratch::new("transcode-sound");
    let source = scratch.path().join("tone.wav");
    let clip = Clip::sound();
    clip.write_wav(&source);
    let can = encoders();
    assert!(can.transcoder);

    // Windows has no name for the container of a WAV file.
    let cases = [
        (Sound::Wav, true, "", "PCM"),
        (Sound::M4a(SOUND_BITS), can.aac, "MPEG4", "AAC"),
        (Sound::Mp3(SOUND_BITS), can.mp3, "MP3", "MP3"),
        (Sound::Flac, can.flac, "FLAC", "FLAC"),
    ];
    for (format, possible, container, codec) in cases {
        let result = scratch.path().join(format!("result-{codec}.bin"));
        let outcome = made(&source, &result, Shape::Sound(format));
        if !possible {
            assert!(matches!(outcome, Err(Failure::NoCodec)), "{format:?}");
            continue;
        }
        outcome.unwrap();
        let seen = seen(&result);
        assert_eq!(seen.container, container, "{format:?}");
        assert_eq!(seen.sound.as_deref(), Some(codec), "{format:?}");
        assert_eq!(seen.video, None, "{format:?}");
        let duration = match format {
            Sound::Flac => flac_duration(&result),
            _ => seen.duration,
        };
        assert!(close_to(duration, clip.duration()), "{seen:?}");
    }
    let wav = fs::read(scratch.path().join("result-PCM.bin")).unwrap();
    assert_eq!((&wav[..4], &wav[8..12]), (&b"RIFF"[..], &b"WAVE"[..]));
    // Sound that is not packed keeps the samples it had, after a header
    // of its own.
    let samples = &fs::read(&source).unwrap()[44..];
    assert!(wav.ends_with(samples));

    if can.mp3 {
        let size = |bits: u32| {
            let result = scratch.path().join(format!("{bits}.mp3"));
            made(&source, &result, Shape::Sound(Sound::Mp3(bits))).unwrap();
            fs::metadata(&result).unwrap().len()
        };
        assert!(size(320_000) > size(128_000));
    }
}

#[test]
fn video_becomes_an_mp4_of_the_size_that_was_asked() {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let scratch = Scratch::new("transcode-video");
    let source = scratch.path().join("clip.avi");
    let clip = Clip::video(160, 120);
    clip.write_avi(&source);
    let about = facts(&source).unwrap();
    let frame = about.video.unwrap();
    assert_eq!((frame.width, frame.height), (160, 120));
    assert!((frame.rate - 10.0).abs() < 0.01);
    assert!(about.sound);

    let can = encoders();
    let result = scratch.path().join("clip.mp4.part");
    let outcome = made(&source, &result, Shape::Mp4(PICTURE, SOUND_BITS));
    if !(can.h264 && can.aac) {
        assert!(matches!(outcome, Err(Failure::NoCodec)));
        return;
    }
    outcome.unwrap();
    let seen = seen(&result);
    assert_eq!(seen.container, "MPEG4");
    assert_eq!(seen.video.as_deref(), Some("H264"));
    assert_eq!(seen.sound.as_deref(), Some("AAC"));
    assert_eq!((seen.size, seen.turn), ((160, 120), 0));
    assert!(close_to(seen.duration, clip.duration()), "{seen:?}");

    // The same video much smaller, read back from the MP4.
    let smaller = scratch.path().join("smaller.mp4");
    let small = Picture {
        width: 64,
        height: 48,
        ..PICTURE
    };
    made(&result, &smaller, Shape::Mp4(small, SOUND_BITS)).unwrap();
    assert_eq!(super::testing::seen(&smaller).size, (64, 48));
}

#[test]
fn a_video_stored_on_its_side_comes_out_upright() {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let can = encoders();
    if !(can.h264 && can.aac) {
        return;
    }
    let scratch = Scratch::new("transcode-turned");
    let source = scratch.path().join("clip.avi");
    Clip::video(160, 120).write_avi(&source);
    let phone = scratch.path().join("phone.mp4");
    write_on_its_side(&source, &phone, PICTURE);
    let stored = seen(&phone);
    assert_eq!((stored.size, stored.turn), ((160, 120), 90));
    let frame = facts(&phone).unwrap().video.unwrap();
    assert_eq!((frame.width, frame.height), (160, 120));

    // Asked for in the size it is stored in, it is turned by Windows:
    // the result is upright and needs no turning by a player.
    let result = scratch.path().join("upright.mp4");
    made(&phone, &result, Shape::Mp4(PICTURE, SOUND_BITS)).unwrap();
    let upright = seen(&result);
    assert_eq!((upright.size, upright.turn), ((120, 160), 0));
}

#[test]
fn the_sound_of_a_video_is_taken_out_and_a_silent_one_has_none() {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let scratch = Scratch::new("transcode-extract");
    let source = scratch.path().join("clip.avi");
    let clip = Clip::video(160, 120);
    clip.write_avi(&source);
    let result = scratch.path().join("sound.wav");
    made(&source, &result, Shape::Sound(Sound::Wav)).unwrap();
    let seen = seen(&result);
    assert_eq!(seen.sound.as_deref(), Some("PCM"));
    assert_eq!(seen.video, None);
    assert!(close_to(seen.duration, clip.duration()), "{seen:?}");

    let silent = scratch.path().join("silent.avi");
    Clip::video(160, 120).silent().write_avi(&silent);
    let about = facts(&silent).unwrap();
    assert!(about.video.is_some());
    assert!(!about.sound);

    // A silent video becomes an MP4 all the same, one without sound.
    let can = encoders();
    if can.h264 && can.aac {
        let result = scratch.path().join("silent.mp4");
        made(&silent, &result, Shape::Mp4(PICTURE, SOUND_BITS)).unwrap();
        let seen = super::testing::seen(&result);
        assert_eq!(seen.video.as_deref(), Some("H264"));
        assert_eq!(seen.sound, None);
    }
}

#[test]
fn stopping_ends_the_work_and_frees_the_result() {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let scratch = Scratch::new("transcode-stop");
    let source = scratch.path().join("tone.wav");
    Clip::sound().write_wav(&source);
    let result = scratch.path().join("stopped.wav");
    fs::write(&result, b"").unwrap();
    let mut asked = 0;
    let outcome = transcode(&source, &result, Shape::Sound(Sound::Wav), &mut |_| {
        asked += 1;
        false
    });
    // A clip this short may be done before the first look at it.
    assert!(
        matches!(outcome, Err(Failure::Stopped) | Ok(())),
        "{outcome:?}"
    );
    assert!(asked <= 1);
    fs::remove_file(&result).unwrap();
}

#[test]
fn a_file_that_is_no_sound_or_video_is_refused() {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let scratch = Scratch::new("transcode-garbage");
    let source = scratch.path().join("notes.wav");
    fs::write(&source, "this is text, whatever its name says").unwrap();
    assert!(facts(&source).is_err());
    let result = scratch.path().join("result.m4a");
    let outcome = made(&source, &result, Shape::Sound(Sound::Wav));
    assert!(outcome.is_err());
    assert!(facts(&scratch.path().join("missing.mp4")).is_err());
}

#[test]
fn the_codes_for_a_missing_codec_are_told_apart() {
    assert!(is_codec_missing(HRESULT(0xc00d_36c4_u32 as i32)));
    assert!(!is_codec_missing(HRESULT(0x8007_0005_u32 as i32)));
    let full = Error::from(ERROR_DISK_FULL.to_hresult());
    assert!(matches!(Failure::from(full), Failure::DiskFull));
    let other = Error::from(HRESULT(0x8000_4005_u32 as i32));
    assert!(matches!(Failure::from(other), Failure::Windows(_)));
}
