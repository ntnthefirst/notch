//! Turns sound into a calm waveform: a few bars, one per band of pitch,
//! each following how loud its band is.
//!
//! Real audio only. Silence in gives nothing out, and the bars never move
//! by themselves. Quiet and loud music look alike, because everything is
//! measured against what the song itself did of late. Each bar moves within
//! the range its own band had, so a steady loud sound settles around the
//! middle and beats stand out, and a quiet passage looks quiet.

use std::f64::consts::TAU;

use crate::theme::media as tuning;

#[cfg(test)]
mod tests;

/// How one sample is stored. All little-endian, as Windows delivers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleFormat {
    Float32,
    Int16,
    Int24,
    Int32,
}

impl SampleFormat {
    pub const fn bytes(self) -> usize {
        match self {
            Self::Int16 => 2,
            Self::Int24 => 3,
            Self::Float32 | Self::Int32 => 4,
        }
    }

    /// One sample as a number where full scale is 1. `None` when `bytes`
    /// is not exactly one sample.
    fn decode(self, bytes: &[u8]) -> Option<f64> {
        let value = match (self, bytes) {
            (Self::Float32, &[a, b, c, d]) => {
                let value = f64::from(f32::from_le_bytes([a, b, c, d]));
                // Mixed float audio can overshoot a little; anything wild
                // or not a number is a glitch.
                if value.is_finite() {
                    value.clamp(-4.0, 4.0)
                } else {
                    0.0
                }
            }
            (Self::Int16, &[a, b]) => f64::from(i16::from_le_bytes([a, b])) / 32_768.0,
            (Self::Int24, &[a, b, c]) => {
                f64::from(i32::from_le_bytes([0, a, b, c]) >> 8) / 8_388_608.0
            }
            (Self::Int32, &[a, b, c, d]) => {
                f64::from(i32::from_le_bytes([a, b, c, d])) / 2_147_483_648.0
            }
            _ => return None,
        };
        Some(value)
    }
}

/// The shape of a stream of PCM frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PcmFormat {
    pub sample_rate: u32,
    pub channels: u16,
    pub sample: SampleFormat,
}

impl PcmFormat {
    /// Bytes in one frame: one sample for every channel.
    pub const fn frame_bytes(&self) -> usize {
        self.channels as usize * self.sample.bytes()
    }
}

/// A band-pass filter: lets through the pitches around its centre.
#[derive(Clone, Copy, Debug)]
struct BandPass {
    b0: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BandPass {
    /// `sharpness` is the centre pitch divided by the width of the band.
    fn new(centre_hz: f64, sharpness: f64, sample_rate: f64) -> Self {
        let turn = TAU * centre_hz / sample_rate;
        let alpha = turn.sin() / (2.0 * sharpness);
        let scale = 1.0 + alpha;
        Self {
            b0: alpha / scale,
            a1: -2.0 * turn.cos() / scale,
            a2: (1.0 - alpha) / scale,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn run(&mut self, input: f64) -> f64 {
        let output = self.b0 * input + self.z1;
        self.z1 = self.z2 - self.a1 * output;
        self.z2 = -self.b0 * input - self.a2 * output;
        output
    }
}

#[derive(Clone, Debug)]
struct Band {
    filter: BandPass,
    /// Makes up for music being softer in its high notes.
    lift: f64,
    /// Sum of squares of what came through in the current block.
    energy: f64,
    /// How loud the band is, smoothed.
    envelope: f64,
    /// The quietest and loudest it was of late, in decibels. `None` until
    /// it is heard.
    range: Option<(f64, f64)>,
}

/// The bars of a waveform, fed with sound as it plays.
#[derive(Clone, Debug)]
pub struct Waveform {
    format: PcmFormat,
    bands: Vec<Band>,
    levels: Vec<f32>,
    /// Frames in one block, and how many of them the current one has.
    block: usize,
    filled: usize,
    /// Share of the way an envelope moves per block, up and down.
    attack: f64,
    release: f64,
    /// The loudest block of late, fading by `ceiling_fade` per block.
    ceiling: f64,
    ceiling_fade: f64,
    /// Share of the way a range moves per block: out to a new top or
    /// bottom, and back for each of the two.
    reach: f64,
    floor_rise: f64,
    ceiling_fall: f64,
}

impl Waveform {
    /// A waveform of `bands` bars, low pitch first, for sound in `format`.
    /// No more than [`tuning::WAVE_BANDS_MAX`] bars are made.
    pub fn new(format: PcmFormat, bands: usize) -> Self {
        let count = bands.min(tuning::WAVE_BANDS_MAX);
        let rate = f64::from(format.sample_rate.max(1));
        let block = ((rate * tuning::WAVE_BLOCK_MS / 1_000.0).round() as usize).max(1);
        let block_ms = block as f64 / rate * 1_000.0;
        let per_block = |time_ms: f64| 1.0 - (-block_ms / time_ms).exp();
        Self {
            format,
            bands: layout(count, rate),
            levels: vec![0.0; count],
            block,
            filled: 0,
            attack: per_block(tuning::WAVE_ATTACK_MS),
            release: per_block(tuning::WAVE_RELEASE_MS),
            ceiling: 0.0,
            ceiling_fade: 1.0 - per_block(tuning::WAVE_GAIN_RELEASE_MS),
            reach: per_block(tuning::WAVE_RANGE_REACH_MS),
            floor_rise: per_block(tuning::WAVE_FLOOR_RISE_MS),
            ceiling_fall: per_block(tuning::WAVE_CEILING_FALL_MS),
        }
    }

    /// Bar heights from 0 to 1, low pitch first.
    pub fn levels(&self) -> &[f32] {
        &self.levels
    }

    /// Whether every bar is down.
    pub fn is_quiet(&self) -> bool {
        self.levels.iter().all(|level| *level == 0.0)
    }

    /// Takes in sound: whole frames in the format given at the start. An
    /// incomplete frame at the end is left out.
    pub fn push(&mut self, bytes: &[u8]) {
        let frame_bytes = self.format.frame_bytes();
        if frame_bytes == 0 || self.format.sample_rate == 0 {
            return;
        }
        let sample = self.format.sample;
        let channels = f64::from(self.format.channels);
        for frame in bytes.chunks_exact(frame_bytes) {
            let sum: f64 = frame
                .chunks_exact(sample.bytes())
                .filter_map(|bytes| sample.decode(bytes))
                .sum();
            self.feed(sum / channels);
        }
    }

    /// Takes in a stretch without sound, so the bars come down. Once they
    /// are all down, more silence costs nothing.
    pub fn push_silence(&mut self, frames: usize) {
        for _ in 0..frames {
            if self.feed(0.0) && self.is_quiet() {
                self.rest();
                return;
            }
        }
    }

    /// Takes in one frame, mixed down to one channel. Returns whether it
    /// completed a block.
    fn feed(&mut self, input: f64) -> bool {
        for band in &mut self.bands {
            let output = band.filter.run(input);
            band.energy += output * output;
        }
        self.filled += 1;
        if self.filled < self.block {
            return false;
        }
        self.finish_block();
        true
    }

    fn finish_block(&mut self) {
        let frames = self.filled as f64;
        self.filled = 0;
        let mut loudest = 0.0_f64;
        for band in &mut self.bands {
            let loudness = (band.energy / frames).sqrt() * band.lift;
            band.energy = 0.0;
            if loudness < QUIET {
                // A filter left ringing ever more faintly slows the
                // processor down to no purpose.
                band.filter.z1 = 0.0;
                band.filter.z2 = 0.0;
            }
            let pull = if loudness > band.envelope {
                self.attack
            } else {
                self.release
            };
            band.envelope += (loudness - band.envelope) * pull;
            loudest = loudest.max(loudness);
        }
        // The ceiling jumps up with the sound itself and the bars follow
        // at their own pace, so a first note grows instead of popping.
        self.ceiling = (self.ceiling * self.ceiling_fade).max(loudest);
        self.shape();
    }

    /// Works out the bars from the envelopes.
    fn shape(&mut self) {
        let mut top = 0.0_f64;
        for band in &self.bands {
            top = top.max(band.envelope);
        }
        let top_db = decibels(top);
        // How loud this moment is against the loudest of the song.
        let below = top_db - decibels(self.ceiling.max(tuning::WAVE_FLOOR));
        let loudness = (1.0 + below / tuning::WAVE_LOUDNESS_DB).clamp(0.0, 1.0);
        let mut heights = [0.0_f64; tuning::WAVE_BANDS_MAX];
        let (reach, rise, fall) = (self.reach, self.floor_rise, self.ceiling_fall);
        for (band, height) in self.bands.iter_mut().zip(&mut heights) {
            let now = decibels(band.envelope);
            let heard = ((now - tuning::WAVE_SILENT_DB)
                / (tuning::WAVE_AUDIBLE_DB - tuning::WAVE_SILENT_DB))
                .clamp(0.0, 1.0);
            if heard <= 0.0 {
                band.range = None;
                continue;
            }
            let (floor, ceiling) = band.range.get_or_insert((now, now));
            *floor += (now - *floor) * if now < *floor { reach } else { rise };
            *ceiling += (now - *ceiling) * if now > *ceiling { reach } else { fall };
            let span = (*ceiling - *floor).max(tuning::WAVE_RANGE_MIN_DB);
            let place = (0.5 + (now - (*floor + *ceiling) / 2.0) / span).clamp(0.0, 1.0);
            let share = (1.0 + (now - top_db) / tuning::WAVE_SHARE_DB).clamp(0.0, 1.0);
            *height = (tuning::WAVE_LOW + (1.0 - tuning::WAVE_LOW) * place) * share * heard;
        }
        let last = self.levels.len().saturating_sub(1);
        for (index, level) in self.levels.iter_mut().enumerate() {
            let beside = heights[index.saturating_sub(1)] + heights[(index + 1).min(last)];
            let height =
                (1.0 - 2.0 * tuning::WAVE_SPREAD) * heights[index] + tuning::WAVE_SPREAD * beside;
            let height = height * loudness;
            *level = if height < tuning::WAVE_LEVEL_MIN {
                0.0
            } else {
                height.min(1.0) as f32
            };
        }
    }

    /// Forgets everything, as before the first sound.
    fn rest(&mut self) {
        for band in &mut self.bands {
            band.filter.z1 = 0.0;
            band.filter.z2 = 0.0;
            band.energy = 0.0;
            band.envelope = 0.0;
            band.range = None;
        }
        self.filled = 0;
        self.ceiling = 0.0;
    }
}

/// A level as a share of full scale, in decibels. Nothing at all is far
/// below anything that can be heard.
fn decibels(level: f64) -> f64 {
    20.0 * level.max(1e-6).log10()
}

/// Loudness below which a band holds nothing worth keeping.
const QUIET: f64 = 1e-9;

/// The bands for `count` bars: centres spread evenly by pitch, each as
/// wide as the distance to its neighbour.
fn layout(count: usize, sample_rate: f64) -> Vec<Band> {
    // A filter cannot sit at or above half the sample rate.
    let high = tuning::WAVE_HIGH_HZ.min(sample_rate * 0.4);
    let low = tuning::WAVE_LOW_HZ.min(high);
    let span = high / low;
    let (first, step) = if count > 1 {
        (low, span.powf(1.0 / (count - 1) as f64))
    } else {
        ((low * high).sqrt(), span)
    };
    let sharpness = if step > 1.0 {
        (step.sqrt() / (step - 1.0)).clamp(0.5, 8.0)
    } else {
        8.0
    };
    (0..count)
        .map(|index| {
            let centre = first * step.powi(index as i32);
            Band {
                filter: BandPass::new(centre, sharpness, sample_rate),
                lift: (centre / low).powf(tuning::WAVE_TILT),
                energy: 0.0,
                envelope: 0.0,
                range: None,
            }
        })
        .collect()
}
