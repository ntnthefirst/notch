//! A made-up tune for measuring what the waveform costs. It is worked out
//! from the same kind of sound, at the same pace and on a thread of its own,
//! as the real ear does. Nothing is played and nothing is heard.

use std::f64::consts::TAU;
use std::io;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Instant;

use crate::media::listening::{Capture, Deaf, Listening, Notify};
use crate::media::{PcmFormat, SampleFormat, Waveform};
use crate::platform::event::{Event, Woken, wait_any};
use crate::theme::clock::SECOND_MS;
use crate::theme::media::WAVE_FRAME_MS;

/// How Windows mixes sound on most PCs.
const FORMAT: PcmFormat = PcmFormat {
    sample_rate: 48_000,
    channels: 2,
    sample: SampleFormat::Float32,
};
/// How often Windows hands over sound, in milliseconds.
const PACKET_MS: u32 = 10;
/// The tones, and how many times a second each swells. All whole numbers,
/// so a second of it can be repeated without a click.
const TONES: [(f64, f64); 6] = [
    (100.0, 2.0),
    (240.0, 3.0),
    (560.0, 1.0),
    (1_300.0, 4.0),
    (3_000.0, 3.0),
    (6_500.0, 5.0),
];

/// Hears the tune for as long as somebody listens.
#[derive(Default)]
pub struct Hum {
    playing: Option<Playing>,
}

struct Playing {
    stop: Arc<Event>,
    thread: Option<JoinHandle<()>>,
}

impl Playing {
    fn start(bands: usize, notify: Notify) -> io::Result<Self> {
        let stop = Arc::new(Event::new()?);
        let for_thread = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("hum".to_owned())
            .spawn(move || play(&for_thread, bands, notify))?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        // Setting an open event does not fail in a way worth handling.
        let _ = self.stop.set();
        if let Some(thread) = self.thread.take() {
            // A thread that panicked has nothing left to clean up.
            let _ = thread.join();
        }
    }
}

impl Listening for Hum {
    fn start(&mut self, bands: usize, notify: Notify) -> Result<(), Deaf> {
        self.stop();
        let playing = Playing::start(bands, notify);
        self.playing = Some(playing.map_err(|error| Deaf(error.raw_os_error().unwrap_or(0)))?);
        Ok(())
    }

    fn stop(&mut self) {
        self.playing = None;
    }
}

/// One second of the tune, as Windows would hand it over.
fn second() -> Vec<u8> {
    let mut bytes = Vec::with_capacity(FORMAT.sample_rate as usize * FORMAT.frame_bytes());
    for frame in 0..FORMAT.sample_rate {
        let at = f64::from(frame) / f64::from(FORMAT.sample_rate);
        let sum: f64 = TONES
            .iter()
            .map(|(pitch, swell)| (TAU * pitch * at).sin() * (0.5 + 0.5 * (TAU * swell * at).sin()))
            .sum();
        let sample = (sum / TONES.len() as f64) as f32;
        for _ in 0..FORMAT.channels {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
    }
    bytes
}

/// Hands over the sound of the time that passed, a packet at a time, and
/// tells of the bars as often as the real ear does.
fn play(stop: &Event, bands: usize, mut notify: Notify) {
    let sound = second();
    let frame_bytes = FORMAT.frame_bytes();
    let mut waveform = Waveform::new(FORMAT, bands);
    let started = Instant::now();
    let (mut handed, mut told_ms) = (0, 0);
    while matches!(wait_any(&[stop], Some(PACKET_MS)), Ok(Woken::TimedOut)) {
        let passed_ms = started.elapsed().as_millis() as u64;
        let due = (passed_ms * u64::from(FORMAT.sample_rate) / SECOND_MS) as usize;
        while handed < due {
            let from = handed * frame_bytes % sound.len();
            let to = (from + (due - handed) * frame_bytes).min(sound.len());
            waveform.push(&sound[from..to]);
            handed += (to - from) / frame_bytes;
        }
        if passed_ms - told_ms >= u64::from(WAVE_FRAME_MS) {
            told_ms = passed_ms;
            notify(Capture::Levels(waveform.levels()));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_bars_keep_moving_until_nobody_listens() {
        let (sender, heard) = mpsc::channel();
        let mut hum = Hum::default();
        let notify = move |capture: Capture<'_>| {
            if let Capture::Levels(levels) = capture {
                let _ = sender.send(levels.to_vec());
            }
        };
        hum.start(6, Box::new(notify)).unwrap();
        let bars: Vec<_> = (0..5)
            .map(|_| heard.recv_timeout(Duration::from_secs(10)).unwrap())
            .collect();
        hum.stop();
        assert!(bars.iter().all(|levels| levels.len() == 6));
        assert!(bars.windows(2).all(|pair| pair[0] != pair[1]));
        // The thread is gone, and its end of the channel with it.
        assert!(heard.iter().count() < 100);
    }
}
