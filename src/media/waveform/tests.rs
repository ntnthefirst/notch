use super::*;

const RATE: u32 = 48_000;
const MONO: PcmFormat = PcmFormat {
    sample_rate: RATE,
    channels: 1,
    sample: SampleFormat::Float32,
};

/// A pure tone, as samples.
fn tone(hz: f64, loudness: f64, seconds: f64, rate: u32) -> Vec<f64> {
    let count = (seconds * f64::from(rate)) as usize;
    (0..count)
        .map(|index| loudness * (TAU * hz * index as f64 / f64::from(rate)).sin())
        .collect()
}

/// Samples as frames in a format, every channel carrying the same sound.
fn frames(samples: &[f64], format: PcmFormat) -> Vec<u8> {
    let mut bytes = Vec::new();
    for sample in samples {
        for _ in 0..format.channels {
            match format.sample {
                SampleFormat::Float32 => bytes.extend((*sample as f32).to_le_bytes()),
                SampleFormat::Int16 => bytes.extend(((sample * 32_767.0) as i16).to_le_bytes()),
                SampleFormat::Int24 => {
                    let value = (sample * 8_388_607.0) as i32;
                    bytes.extend(&value.to_le_bytes()[..3]);
                }
                SampleFormat::Int32 => {
                    bytes.extend(((sample * 2_147_483_647.0) as i32).to_le_bytes());
                }
            }
        }
    }
    bytes
}

/// The bars after a tone has played for a while.
fn after_tone(hz: f64, loudness: f64, seconds: f64) -> Waveform {
    let mut waveform = Waveform::new(MONO, tuning::WAVE_BANDS);
    waveform.push(&frames(&tone(hz, loudness, seconds, RATE), MONO));
    waveform
}

fn tallest(waveform: &Waveform) -> usize {
    let levels = waveform.levels();
    (0..levels.len())
        .max_by(|a, b| levels[*a].total_cmp(&levels[*b]))
        .unwrap()
}

fn close(a: &[f32], b: &[f32], within: f32) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() <= within)
}

#[test]
fn before_any_sound_every_bar_is_down() {
    let waveform = Waveform::new(MONO, tuning::WAVE_BANDS);
    assert_eq!(waveform.levels(), [0.0; tuning::WAVE_BANDS]);
    assert!(waveform.is_quiet());
}

#[test]
fn silence_moves_nothing() {
    let mut waveform = Waveform::new(MONO, tuning::WAVE_BANDS);
    waveform.push(&frames(&vec![0.0; RATE as usize], MONO));
    assert!(waveform.is_quiet());
    waveform.push_silence(RATE as usize);
    assert_eq!(waveform.levels(), [0.0; tuning::WAVE_BANDS]);
}

#[test]
fn each_pitch_lifts_its_own_bar() {
    let last = tuning::WAVE_BANDS - 1;
    assert_eq!(tallest(&after_tone(tuning::WAVE_LOW_HZ, 0.3, 1.0)), 0);
    assert_eq!(tallest(&after_tone(tuning::WAVE_HIGH_HZ, 0.3, 1.0)), last);
    let middle = tallest(&after_tone(1_200.0, 0.3, 1.0));
    assert!(middle > 0 && middle < last, "bar {middle}");
    // Higher pitch, bar further to the right.
    let bars: Vec<_> = [100.0, 300.0, 1_000.0, 3_000.0, 6_500.0]
        .into_iter()
        .map(|hz| tallest(&after_tone(hz, 0.3, 1.0)))
        .collect();
    assert!(bars.windows(2).all(|pair| pair[0] <= pair[1]), "{bars:?}");
    assert!(bars[0] < bars[4]);
}

#[test]
fn a_steady_tone_fills_its_bar() {
    let waveform = after_tone(1_228.0, 0.3, 2.0);
    let bar = tallest(&waveform);
    assert!(waveform.levels()[bar] > 0.9, "{:?}", waveform.levels());
}

#[test]
fn bars_stay_between_nothing_and_full() {
    let mut waveform = Waveform::new(MONO, tuning::WAVE_BANDS);
    // Far too loud, with every pitch in it.
    let harsh: Vec<f64> = (0..RATE as usize)
        .map(|index| if (index / 37) % 2 == 0 { 3.5 } else { -3.5 })
        .collect();
    for piece in frames(&harsh, MONO).chunks(4 * 480) {
        waveform.push(piece);
        for level in waveform.levels() {
            assert!((0.0..=1.0).contains(level), "{level}");
        }
    }
    assert!(!waveform.is_quiet());
}

#[test]
fn quiet_and_loud_music_fill_the_same_height() {
    let quiet = after_tone(440.0, 0.02, 1.5);
    let loud = after_tone(440.0, 0.8, 1.5);
    assert!(
        close(quiet.levels(), loud.levels(), 0.01),
        "{:?} {:?}",
        quiet.levels(),
        loud.levels()
    );
}

#[test]
fn a_faint_hiss_stays_small_and_a_fainter_one_shows_nothing() {
    let hiss = after_tone(440.0, 0.000_8, 1.5);
    let bar = tallest(&hiss);
    let height = hiss.levels()[bar];
    assert!(height > 0.0 && height < 0.5, "{height}");

    let nothing = after_tone(440.0, 0.000_01, 1.5);
    assert!(nothing.is_quiet(), "{:?}", nothing.levels());
}

#[test]
fn a_first_note_grows_instead_of_popping() {
    let mut waveform = Waveform::new(MONO, tuning::WAVE_BANDS);
    let sound = frames(&tone(1_228.0, 0.5, 1.0, RATE), MONO);
    let bar = 3;
    let mut heights = Vec::new();
    for block in sound.chunks(4 * 480) {
        waveform.push(block);
        heights.push(waveform.levels()[bar]);
    }
    // Ten milliseconds in, the bar has only begun to rise.
    assert!(heights[0] < 0.4, "{heights:?}");
    assert!(heights.windows(2).all(|pair| pair[1] - pair[0] < 0.25));
    assert!(heights.windows(2).all(|pair| pair[1] >= pair[0] - 0.01));
    assert!(heights[99] > 0.9);
}

#[test]
fn bars_come_down_calmly_when_the_sound_stops() {
    let mut waveform = after_tone(1_228.0, 0.5, 1.0);
    let bar = tallest(&waveform);
    let mut heights = vec![waveform.levels()[bar]];
    for _ in 0..40 {
        waveform.push_silence(480 * 10);
        heights.push(waveform.levels()[bar]);
    }
    // A tenth of a second on, it is still most of the way up.
    assert!(heights[1] > 0.6 * heights[0], "{heights:?}");
    assert!(heights.windows(2).all(|pair| pair[1] <= pair[0]));
    // Within four seconds every bar is down, exactly.
    assert!(waveform.is_quiet(), "{:?}", waveform.levels());
    assert_eq!(heights[40], 0.0);
}

#[test]
fn long_silence_costs_nothing_and_leaves_a_fresh_start() {
    let mut waveform = after_tone(300.0, 0.9, 1.0);
    waveform.push_silence(usize::MAX);
    assert!(waveform.is_quiet());
    // A soft song after a loud one is not held against the loud one.
    waveform.push(&frames(&tone(300.0, 0.01, 1.5, RATE), MONO));
    let fresh = after_tone(300.0, 0.01, 1.5);
    assert!(close(waveform.levels(), fresh.levels(), 0.001));
}

#[test]
fn a_drop_within_a_song_shows_and_then_grows_back() {
    let mut waveform = after_tone(1_228.0, 0.5, 2.0);
    let bar = tallest(&waveform);
    let soft = frames(&tone(1_228.0, 0.05, 1.0, RATE), MONO);
    waveform.push(&soft);
    let dropped = waveform.levels()[bar];
    assert!(dropped > 0.05 && dropped < 0.5, "{dropped}");
    for _ in 0..15 {
        waveform.push(&soft);
    }
    assert!(waveform.levels()[bar] > 0.8, "{:?}", waveform.levels());
}

#[test]
fn every_sample_format_gives_the_same_bars() {
    let samples = tone(700.0, 0.4, 1.0, RATE);
    let bars = |sample: SampleFormat| {
        let format = PcmFormat { sample, ..MONO };
        let mut waveform = Waveform::new(format, tuning::WAVE_BANDS);
        waveform.push(&frames(&samples, format));
        waveform.levels().to_vec()
    };
    let reference = bars(SampleFormat::Float32);
    assert!(reference.iter().any(|level| *level > 0.5));
    for sample in [
        SampleFormat::Int16,
        SampleFormat::Int24,
        SampleFormat::Int32,
    ] {
        assert!(close(&bars(sample), &reference, 0.01), "{sample:?}");
    }
}

#[test]
fn channels_are_mixed_into_one() {
    let samples = tone(700.0, 0.4, 1.0, RATE);
    let mono = after_tone(700.0, 0.4, 1.0);
    for channels in [2, 6] {
        let format = PcmFormat { channels, ..MONO };
        let mut waveform = Waveform::new(format, tuning::WAVE_BANDS);
        waveform.push(&frames(&samples, format));
        assert!(close(waveform.levels(), mono.levels(), 0.001), "{channels}");
    }

    // Opposite channels cancel out, as they do in the air.
    let stereo = PcmFormat {
        channels: 2,
        ..MONO
    };
    let mut waveform = Waveform::new(stereo, tuning::WAVE_BANDS);
    let mut bytes = Vec::new();
    for sample in &samples {
        bytes.extend((*sample as f32).to_le_bytes());
        bytes.extend((-*sample as f32).to_le_bytes());
    }
    waveform.push(&bytes);
    assert!(waveform.is_quiet());
}

#[test]
fn how_the_sound_is_cut_up_makes_no_difference() {
    let sound = frames(&tone(500.0, 0.3, 0.7, RATE), MONO);
    let mut whole = Waveform::new(MONO, tuning::WAVE_BANDS);
    whole.push(&sound);

    let mut pieces = Waveform::new(MONO, tuning::WAVE_BANDS);
    let mut rest = sound.as_slice();
    for frames in [1, 479, 2, 3_001, 17].into_iter().cycle() {
        let size = 4 * frames;
        if rest.is_empty() {
            break;
        }
        let (piece, later) = rest.split_at(size.min(rest.len()));
        pieces.push(piece);
        rest = later;
    }
    assert_eq!(pieces.levels(), whole.levels());
}

#[test]
fn half_a_frame_at_the_end_is_left_out() {
    let stereo = PcmFormat {
        channels: 2,
        ..MONO
    };
    let sound = frames(&tone(500.0, 0.3, 0.5, RATE), stereo);
    let mut whole = Waveform::new(stereo, tuning::WAVE_BANDS);
    whole.push(&sound);
    let mut ragged = Waveform::new(stereo, tuning::WAVE_BANDS);
    let mut bytes = sound.clone();
    bytes.extend([0x7f; 5]);
    ragged.push(&bytes);
    assert_eq!(ragged.levels(), whole.levels());
    ragged.push(&[1, 2, 3]);
    assert_eq!(ragged.levels(), whole.levels());
}

#[test]
fn samples_that_are_not_numbers_count_as_silence() {
    let mut waveform = Waveform::new(MONO, tuning::WAVE_BANDS);
    let mut bytes = Vec::new();
    for index in 0..RATE {
        let sample = match index % 3 {
            0 => f32::NAN,
            1 => f32::INFINITY,
            _ => f32::NEG_INFINITY,
        };
        bytes.extend(sample.to_le_bytes());
    }
    waveform.push(&bytes);
    assert!(waveform.is_quiet());
    assert!(waveform.levels().iter().all(|level| level.is_finite()));
}

#[test]
fn the_number_of_bars_is_as_asked_up_to_a_limit() {
    for bars in [0, 1, 2, 5, 12, tuning::WAVE_BANDS_MAX] {
        let mut waveform = Waveform::new(MONO, bars);
        waveform.push(&frames(&tone(800.0, 0.3, 0.3, RATE), MONO));
        assert_eq!(waveform.levels().len(), bars);
        assert!(waveform.levels().iter().all(|level| level.is_finite()));
        assert_eq!(waveform.is_quiet(), bars == 0, "{bars}");
    }
    let capped = Waveform::new(MONO, 10_000);
    assert_eq!(capped.levels().len(), tuning::WAVE_BANDS_MAX);
}

#[test]
fn low_sample_rates_keep_every_bar_below_what_they_can_carry() {
    let format = PcmFormat {
        sample_rate: 8_000,
        ..MONO
    };
    let mut waveform = Waveform::new(format, tuning::WAVE_BANDS);
    waveform.push(&frames(&tone(1_000.0, 0.3, 1.0, 8_000), format));
    assert!(waveform.levels().iter().all(|level| level.is_finite()));
    assert!(!waveform.is_quiet());
    assert!(tallest(&waveform) >= tuning::WAVE_BANDS / 2);
}

#[test]
fn a_format_that_cannot_be_real_does_nothing() {
    let sound = frames(&tone(500.0, 0.3, 0.1, RATE), MONO);
    let no_channels = PcmFormat {
        channels: 0,
        ..MONO
    };
    let no_rate = PcmFormat {
        sample_rate: 0,
        ..MONO
    };
    for format in [no_channels, no_rate] {
        let mut waveform = Waveform::new(format, tuning::WAVE_BANDS);
        waveform.push(&sound);
        waveform.push_silence(1_000);
        assert!(waveform.is_quiet(), "{format:?}");
    }
    assert_eq!(no_channels.frame_bytes(), 0);
    assert_eq!(MONO.frame_bytes(), 4);
    let surround = PcmFormat {
        channels: 6,
        sample: SampleFormat::Int24,
        ..MONO
    };
    assert_eq!(surround.frame_bytes(), 18);
}
