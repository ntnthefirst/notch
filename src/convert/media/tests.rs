//! The engine for sound and video against clips of a second, written
//! here and never played.

use std::fs;

use super::*;
use crate::platform::scratch::Scratch;
use crate::platform::transcode::encoders;
use crate::platform::transcode::testing::{Clip, seen};

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn frame(width: u32, height: u32, rate: f64) -> Frame {
    Frame {
        width,
        height,
        rate,
    }
}

#[test]
fn a_video_keeps_its_size_up_to_what_the_quality_allows() {
    let same = picture(frame(1_280, 720, 30.0), Quality::Normal);
    assert_eq!((same.width, same.height), (1_280, 720));
    assert_eq!(same.rate, (30_000, 1_000));

    let large = picture(frame(3_840, 2_160, 30.0), Quality::Normal);
    assert_eq!((large.width, large.height), (1_920, 1_080));
    let kept = picture(frame(3_840, 2_160, 30.0), Quality::Best);
    assert_eq!((kept.width, kept.height), (3_840, 2_160));
    let small = picture(frame(1_920, 1_080, 30.0), Quality::Small);
    assert_eq!((small.width, small.height), (854, 480));
}

#[test]
fn an_upright_video_stays_upright() {
    let upright = picture(frame(1_080, 1_920, 30.0), Quality::Normal);
    assert_eq!((upright.width, upright.height), (1_080, 1_920));
    let shrunk = picture(frame(2_160, 3_840, 30.0), Quality::Normal);
    assert_eq!((shrunk.width, shrunk.height), (1_080, 1_920));
    let small = picture(frame(1_080, 1_920, 30.0), Quality::Small);
    assert_eq!((small.width, small.height), (480, 854));
}

#[test]
fn sizes_are_even_and_never_vanish() {
    let odd = picture(frame(1_279, 719, 30.0), Quality::Normal);
    assert_eq!((odd.width, odd.height), (1_280, 720));
    // A tiny video grows until an encoder takes it, in its own shape.
    let tiny = picture(frame(20, 10, 30.0), Quality::Normal);
    assert_eq!((tiny.width, tiny.height), (64, 32));
    let wide = picture(frame(5_000, 20, 30.0), Quality::Normal);
    assert_eq!((wide.width, wide.height), (1_920, 32));
    let nothing = picture(frame(0, 0, 30.0), Quality::Normal);
    assert_eq!((nothing.width, nothing.height), (32, 32));
}

#[test]
fn bits_follow_size_speed_and_quality_within_limits() {
    let normal = picture(frame(1_920, 1_080, 30.0), Quality::Normal);
    assert_eq!(normal.bitrate, 6_220_800);
    let best = picture(frame(1_920, 1_080, 30.0), Quality::Best);
    assert!(best.bitrate > normal.bitrate);
    let fast = picture(frame(1_920, 1_080, 60.0), Quality::Normal);
    assert_eq!(fast.bitrate, 2 * normal.bitrate);
    let little = picture(frame(64, 48, 10.0), Quality::Small);
    assert_eq!(little.bitrate, VIDEO_BITRATE_MIN);
    let huge = picture(frame(3_840, 2_160, 60.0), Quality::Best);
    assert_eq!(huge.bitrate, VIDEO_BITRATE_MAX);
}

#[test]
fn a_speed_that_is_missing_or_absurd_becomes_a_sound_one() {
    for rate in [0.0, f64::NAN, -5.0, 0.2] {
        assert_eq!(
            picture(frame(640, 480, rate), Quality::Normal).rate.0,
            30_000
        );
    }
    let slow_motion = picture(frame(640, 480, 240.0), Quality::Normal);
    assert_eq!(slow_motion.rate, (60_000, 1_000));
    let television = picture(frame(640, 480, 29.97), Quality::Normal);
    assert_eq!(television.rate, (29_970, 1_000));
}

#[test]
fn a_video_becomes_an_mp4_beside_the_original() {
    let can = encoders();
    if !(can.h264 && can.aac) {
        return;
    }
    let scratch = Scratch::new("media-video");
    let source = scratch.path().join("holiday clip.avi");
    let clip = Clip::video(64, 48);
    clip.write_avi(&source);
    let before = fs::read(&source).unwrap();

    let task = Task::alone();
    let made = Media::video(vec![source.clone()]).run(&task).unwrap();
    assert_eq!(made, [scratch.path().join("holiday clip.mp4")]);
    assert_eq!(
        names(scratch.path()),
        ["holiday clip.avi", "holiday clip.mp4"]
    );
    assert_eq!(fs::read(&source).unwrap(), before);
    assert_eq!(task.reached(), 1.0);
    assert_eq!(crate::convert::kind_of(&made[0]), Kind::Video);

    let _com = Apartment::enter(Threading::Multi).unwrap();
    let seen = seen(&made[0]);
    assert_eq!(seen.video.as_deref(), Some("H264"));
    assert_eq!(seen.sound.as_deref(), Some("AAC"));
    assert_eq!(seen.size, (64, 48));

    // A second time the name is taken, so the result gets a number.
    let again = Media::video(vec![source]).run(&Task::alone()).unwrap();
    assert_eq!(again, [scratch.path().join("holiday clip (2).mp4")]);
}

#[test]
fn sound_changes_format_and_its_own_format_is_left_out() {
    let scratch = Scratch::new("media-sound");
    let tone = scratch.path().join("tone.wav");
    let clip = scratch.path().join("clip.avi");
    Clip::sound().write_wav(&tone);
    Clip::video(64, 48).write_avi(&clip);

    let same = Media::sound(vec![tone.clone()], AudioFormat::Wav).run(&Task::alone());
    assert_eq!(same, Err(Stop::Failed(Text::ConvertNothing)));

    // Of the two, only the video is not a WAV yet.
    let inputs = vec![tone.clone(), clip];
    let made = Media::sound(inputs.clone(), AudioFormat::Wav)
        .quality(Quality::Best)
        .run(&Task::alone())
        .unwrap();
    assert_eq!(made, [scratch.path().join("clip.wav")]);
    assert_eq!(
        crate::convert::kind_of(&made[0]),
        Kind::Audio(Some(AudioFormat::Wav))
    );

    if encoders().aac {
        let made = Media::sound(inputs, AudioFormat::M4a)
            .run(&Task::alone())
            .unwrap();
        let expected = ["clip.m4a", "tone.m4a"].map(|name| scratch.path().join(name));
        assert_eq!(made, [expected[1].clone(), expected[0].clone()]);
        assert_eq!(
            crate::convert::kind_of(&made[0]),
            Kind::Audio(Some(AudioFormat::M4a))
        );
    }
}

#[test]
fn a_failure_leaves_nothing_behind() {
    let scratch = Scratch::new("media-failure");
    let silent = scratch.path().join("silent.avi");
    let tone = scratch.path().join("tone.wav");
    let text = scratch.path().join("text.mp4");
    Clip::video(64, 48).silent().write_avi(&silent);
    Clip::sound().write_wav(&tone);
    fs::write(&text, "not a video at all").unwrap();
    let before = names(scratch.path());

    // The first file works, the second has no sound to take.
    let run = |inputs: Vec<PathBuf>| Media::sound(inputs, AudioFormat::Flac).run(&Task::alone());
    let no_sound =
        Media::sound(vec![tone.clone(), silent.clone()], AudioFormat::Wav).run(&Task::alone());
    // The tone is a WAV already, so only the silent video is tried.
    assert_eq!(no_sound, Err(Stop::Failed(Text::ConvertNoSound)));
    if encoders().flac {
        let halfway = run(vec![tone.clone(), silent]);
        assert_eq!(halfway, Err(Stop::Failed(Text::ConvertNoSound)));
    }
    let unknown = Media::video(vec![text]).run(&Task::alone());
    assert!(matches!(unknown, Err(Stop::Failed(_))), "{unknown:?}");
    let missing = Media::video(vec![scratch.path().join("gone.mp4")]).run(&Task::alone());
    assert_eq!(missing, Err(Stop::Failed(Text::ConvertCannotRead)));
    assert_eq!(
        Media::video(Vec::new()).run(&Task::alone()),
        Err(Stop::Failed(Text::ConvertNothing))
    );
    assert_eq!(names(scratch.path()), before);
}

#[test]
fn a_cancelled_job_makes_nothing() {
    let scratch = Scratch::new("media-cancel");
    let tone = scratch.path().join("tone.wav");
    Clip::sound().write_wav(&tone);
    let task = Task::alone();
    task.cancel();
    let outcome = Media::sound(vec![tone], AudioFormat::Flac).run(&task);
    assert_eq!(outcome, Err(Stop::Cancelled));
    assert_eq!(names(scratch.path()), ["tone.wav"]);
}
