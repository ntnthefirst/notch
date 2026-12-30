//! Listens to what the default output plays (WASAPI loopback) and turns
//! it into the bars of the waveform.
//!
//! The capture exists only while its owner holds it: starting it opens
//! the stream, dropping it closes the stream and ends its thread. While
//! nothing plays, Windows sends nothing and the thread sleeps. The sound
//! itself never leaves the thread; only the heights of the bars do.

use std::io;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::Win32::System::Threading::INFINITE;
use windows::core::{Error, Result};

use crate::media::Waveform;
use crate::platform::com::{Apartment, Threading};
use crate::platform::event::Event;
use crate::theme::clock::SECOND_MS;
use crate::theme::media::WAVE_FRAME_MS;

mod stream;
#[cfg(test)]
mod tests;

use stream::{Stream, Woken};

/// What a capture tells its owner.
#[derive(Debug)]
pub enum Capture<'a> {
    /// New heights for the bars, each from 0 to 1, low pitch first. Sent
    /// only when they changed, at most once per frame of the waveform.
    Levels(&'a [f32]),
    /// The capture ended on its own: there is no output device, or the
    /// one it listened to went away. Nothing more will come.
    Lost(Error),
}

/// Listens to the default output for as long as it lives.
///
/// It stays with the device that was the default when it started. When
/// the default changes, drop it and start a new one.
pub struct Loopback {
    stop: Arc<Event>,
    thread: Option<JoinHandle<()>>,
}

impl Loopback {
    /// Starts listening, with `bands` bars. `notify` is called on the
    /// capture's own thread; it must hand the bars on quickly and never
    /// wait for the thread that owns the capture.
    ///
    /// Fails only when no thread can be started. A device that cannot be
    /// listened to is reported through [`Capture::Lost`].
    pub fn start(
        bands: usize,
        mut notify: impl FnMut(Capture<'_>) + Send + 'static,
    ) -> io::Result<Self> {
        let stop = Arc::new(Event::new()?);
        let for_thread = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("loopback".to_owned())
            .spawn(move || {
                if let Err(error) = capture(&for_thread, bands, &mut notify) {
                    notify(Capture::Lost(error));
                }
            })?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        // Setting an open event does not fail in a way worth handling.
        let _ = self.stop.set();
        if let Some(thread) = self.thread.take() {
            // A thread that panicked has nothing left to clean up.
            let _ = thread.join();
        }
    }
}

/// Runs until `stop` is set or the device fails.
fn capture(stop: &Event, bands: usize, notify: &mut impl FnMut(Capture<'_>)) -> Result<()> {
    // Declared first, so it outlives every Windows object below.
    let _apartment = Apartment::enter(Threading::Multi)?;
    let stream = Stream::start()?;
    let format = stream.format();
    let mut waveform = Waveform::new(format, bands);
    let mut bars = Bars::new(waveform.levels().len());
    loop {
        // With every bar down there is nothing to bring down, so the
        // thread sleeps until Windows has sound again.
        let patience = if waveform.is_quiet() {
            INFINITE
        } else {
            WAVE_FRAME_MS
        };
        match stream.wait(stop, patience)? {
            Woken::Stop => return Ok(()),
            Woken::Sound => stream.drain(&mut waveform)?,
            // Windows sends nothing when nothing plays. The bars still
            // have to come down, so the gap counts as silence.
            Woken::Timeout => waveform.push_silence(frames_in(format.sample_rate, WAVE_FRAME_MS)),
        }
        if let Some(levels) = bars.changed(waveform.levels(), Instant::now()) {
            notify(Capture::Levels(levels));
        }
    }
}

/// How many frames of sound fit in a stretch of time.
fn frames_in(sample_rate: u32, ms: u32) -> usize {
    let frames = u64::from(sample_rate) * u64::from(ms) / SECOND_MS;
    usize::try_from(frames).unwrap_or(usize::MAX)
}

/// The bars as the owner last saw them, so it is told only of changes
/// and no more often than it can draw.
struct Bars {
    shown: Vec<f32>,
    shown_at: Option<Instant>,
}

impl Bars {
    fn new(count: usize) -> Self {
        Self {
            shown: vec![0.0; count],
            shown_at: None,
        }
    }

    /// The bars to show now, when there is something new to show.
    fn changed(&mut self, levels: &[f32], now: Instant) -> Option<&[f32]> {
        if levels == self.shown.as_slice() {
            return None;
        }
        let frame = Duration::from_millis(u64::from(WAVE_FRAME_MS));
        let rested = self
            .shown_at
            .is_none_or(|at| now.saturating_duration_since(at) >= frame);
        // The last frame of a fade is never held back: after it the
        // thread sleeps, and the bars must not hang in the air.
        let down = levels.iter().all(|level| *level == 0.0);
        if !(rested || down) {
            return None;
        }
        self.shown.clear();
        self.shown.extend_from_slice(levels);
        self.shown_at = Some(now);
        Some(&self.shown)
    }
}
