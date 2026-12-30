//! Test clips written byte by byte, and results read back through the
//! file properties of Windows, so a mistake in the code under test cannot
//! hide itself. The clips are a second long at most and never played.

use std::fs;
use std::path::Path;
use std::time::Duration;

use windows::Foundation::PropertyValue;
use windows::Media::Core::MediaSource;
use windows::Media::MediaProperties::MediaEncodingProfile;
use windows::Media::Transcoding::MediaTranscoder;
use windows::Storage::StorageFile;
use windows::core::{GUID, HSTRING};

use super::{Picture, Shape};

/// A clip to write for a test: plain sound, and plain pictures when it
/// has a size.
pub struct Clip {
    /// Width and height in pixels, both a multiple of four.
    pub picture: Option<(u32, u32)>,
    pub frames_per_second: u32,
    pub sound: bool,
    pub tenths_of_a_second: u32,
}

/// Samples per second of the sound in a clip, in two channels of 16 bits.
pub const SAMPLE_RATE: u32 = 44_100;
const CHANNELS: u32 = 2;
const BLOCK: u32 = CHANNELS * 2;

impl Clip {
    /// Half a second of sound.
    pub fn sound() -> Self {
        Self {
            picture: None,
            frames_per_second: 10,
            sound: true,
            tenths_of_a_second: 5,
        }
    }

    /// A second of small video with sound.
    pub fn video(width: u32, height: u32) -> Self {
        Self {
            picture: Some((width, height)),
            frames_per_second: 10,
            sound: true,
            tenths_of_a_second: 10,
        }
    }

    pub fn silent(mut self) -> Self {
        self.sound = false;
        self
    }

    pub fn duration(&self) -> Duration {
        Duration::from_millis(u64::from(self.tenths_of_a_second) * 100)
    }

    fn samples(&self) -> u32 {
        SAMPLE_RATE * self.tenths_of_a_second / 10
    }

    fn frames(&self) -> u32 {
        self.frames_per_second * self.tenths_of_a_second / 10
    }

    /// A soft tone, so that an encoder has something to pack.
    fn pcm(&self, from: u32, count: u32) -> Vec<u8> {
        let sample = |index: u32| {
            let phase = f64::from(index) * 440.0 * std::f64::consts::TAU / f64::from(SAMPLE_RATE);
            (phase.sin() * 4_000.0) as i16
        };
        (from..from + count)
            .flat_map(|index| [sample(index); CHANNELS as usize])
            .flat_map(i16::to_le_bytes)
            .collect()
    }

    /// Writes the sound as a WAV file.
    pub fn write_wav(&self, path: &Path) {
        let data = self.pcm(0, self.samples());
        let mut file = b"RIFF".to_vec();
        push_u32(&mut file, 36 + data.len() as u32);
        file.extend(b"WAVE");
        chunk(&mut file, b"fmt ", &wave_format());
        chunk(&mut file, b"data", &data);
        fs::write(path, file).unwrap();
    }

    /// Writes the clip as an AVI file with pictures that are not packed:
    /// the left half red and the right half blue.
    pub fn write_avi(&self, path: &Path) {
        let (width, height) = self.picture.unwrap();
        let frame = frame(width, height);
        let per_frame = SAMPLE_RATE / self.frames_per_second;
        let mut movie = b"movi".to_vec();
        let mut index = Vec::new();
        for number in 0..self.frames() {
            entry(&mut index, b"00db", movie.len(), frame.len());
            chunk(&mut movie, b"00db", &frame);
            if self.sound {
                let sound = self.pcm(number * per_frame, per_frame);
                entry(&mut index, b"01wb", movie.len(), sound.len());
                chunk(&mut movie, b"01wb", &sound);
            }
        }
        let mut body = b"AVI ".to_vec();
        chunk(&mut body, b"LIST", &self.headers(frame.len() as u32));
        chunk(&mut body, b"LIST", &movie);
        chunk(&mut body, b"idx1", &index);
        let mut file = Vec::new();
        chunk(&mut file, b"RIFF", &body);
        fs::write(path, file).unwrap();
    }

    fn headers(&self, frame_bytes: u32) -> Vec<u8> {
        let (width, height) = self.picture.unwrap();
        let streams = if self.sound { 2 } else { 1 };
        let mut main = Vec::new();
        let per_second = frame_bytes * self.frames_per_second + SAMPLE_RATE * BLOCK;
        // Microseconds per frame, bytes per second, padding, "has an
        // index", frames, initial frames, streams, buffer, size.
        for value in [
            1_000_000 / self.frames_per_second,
            per_second,
            0,
            0x10,
            self.frames(),
            0,
            streams,
            frame_bytes,
            width,
            height,
            0,
            0,
            0,
            0,
        ] {
            push_u32(&mut main, value);
        }
        let mut headers = b"hdrl".to_vec();
        chunk(&mut headers, b"avih", &main);

        let mut picture = b"strl".to_vec();
        let about = stream_header(*b"vids", 1, self.frames_per_second, self.frames(), 0);
        chunk(&mut picture, b"strh", &about);
        chunk(
            &mut picture,
            b"strf",
            &bitmap_header(width, height, frame_bytes),
        );
        chunk(&mut headers, b"LIST", &picture);
        if self.sound {
            let mut sound = b"strl".to_vec();
            let about = stream_header(*b"auds", BLOCK, SAMPLE_RATE * BLOCK, self.samples(), BLOCK);
            chunk(&mut sound, b"strh", &about);
            chunk(&mut sound, b"strf", &wave_format());
            chunk(&mut headers, b"LIST", &sound);
        }
        headers
    }
}

fn push_u32(to: &mut Vec<u8>, value: u32) {
    to.extend(value.to_le_bytes());
}

/// A named piece of a RIFF file, padded to an even length.
fn chunk(to: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    to.extend(name);
    push_u32(to, data.len() as u32);
    to.extend(data);
    if !data.len().is_multiple_of(2) {
        to.push(0);
    }
}

/// One line of the index: where a piece of the movie is and how long.
fn entry(index: &mut Vec<u8>, name: &[u8; 4], offset: usize, length: usize) {
    index.extend(name);
    // Every piece can be started from.
    push_u32(index, 0x10);
    push_u32(index, offset as u32);
    push_u32(index, length as u32);
}

fn wave_format() -> Vec<u8> {
    let mut format = Vec::new();
    // Plain samples, in this many channels.
    format.extend(1_u16.to_le_bytes());
    format.extend((CHANNELS as u16).to_le_bytes());
    push_u32(&mut format, SAMPLE_RATE);
    push_u32(&mut format, SAMPLE_RATE * BLOCK);
    format.extend((BLOCK as u16).to_le_bytes());
    format.extend(16_u16.to_le_bytes());
    format
}

fn stream_header(kind: [u8; 4], scale: u32, rate: u32, length: u32, sample: u32) -> Vec<u8> {
    let mut header = kind.to_vec();
    // Handler, flags, priority and language, initial frames.
    header.extend([0; 16]);
    for value in [scale, rate, 0, length, 0, u32::MAX, sample] {
        push_u32(&mut header, value);
    }
    // The frame of the stream: left to its own size.
    header.extend([0; 8]);
    header
}

fn bitmap_header(width: u32, height: u32, bytes: u32) -> Vec<u8> {
    let mut header = Vec::new();
    for value in [40, width, height] {
        push_u32(&mut header, value);
    }
    // One plane, 24 bits a pixel, not packed.
    header.extend(1_u16.to_le_bytes());
    header.extend(24_u16.to_le_bytes());
    for value in [0, bytes, 0, 0, 0, 0] {
        push_u32(&mut header, value);
    }
    header
}

/// One picture as blue, green, red: the left half red, the right blue.
fn frame(width: u32, height: u32) -> Vec<u8> {
    assert!(width.is_multiple_of(4) && height.is_multiple_of(4));
    let pixel = |x: u32| {
        if x < width / 2 {
            [0, 0, 220]
        } else {
            [220, 0, 0]
        }
    };
    let row: Vec<u8> = (0..width).flat_map(pixel).collect();
    row.repeat(height as usize)
}

/// Bits per second for packed sound in these tests.
pub const SOUND_BITS: u32 = 128_000;

/// How long a FLAC file says it is in its own header. Windows writes
/// the length there but does not tell it when asked about the file.
pub fn flac_duration(path: &Path) -> Duration {
    let bytes = fs::read(path).unwrap();
    assert_eq!(&bytes[..4], b"fLaC");
    // The first block describes the stream: after ten bytes of sizes
    // come 20 bits of sample rate, 8 of layout and 36 of sample count.
    let info = &bytes[8..42];
    let rate = (u64::from(info[10]) << 12) | (u64::from(info[11]) << 4) | u64::from(info[12] >> 4);
    let low = u32::from_be_bytes([info[14], info[15], info[16], info[17]]);
    let samples = (u64::from(info[13] & 0x0f) << 32) | u64::from(low);
    Duration::from_micros(samples * 1_000_000 / rate)
}

/// Under this name a video says how far it has to be turned to stand
/// upright (`MF_MT_VIDEO_ROTATION`).
const ROTATION: GUID = GUID::from_u128(0xc380465d_2271_428c_9b83_ecea3b4a85c1);

/// Writes `source` as an MP4 that is stored as it is and marked to be
/// turned a quarter when played, the way a phone stores what it films
/// upright.
pub fn write_on_its_side(source: &Path, result: &Path, picture: Picture) {
    fs::write(result, b"").unwrap();
    let profile = super::profile(Shape::Mp4(picture, SOUND_BITS)).unwrap();
    let properties = profile.Video().unwrap().Properties().unwrap();
    let quarter = PropertyValue::CreateUInt32(90).unwrap();
    properties.Insert(ROTATION, &quarter).unwrap();
    let (source, result) = (open(source), open(result));
    // Without the graphics card, like the code under test.
    let transcoder = MediaTranscoder::new().unwrap();
    transcoder.SetHardwareAccelerationEnabled(false).unwrap();
    let prepared = transcoder
        .PrepareFileTranscodeAsync(&source, &result, &profile)
        .unwrap()
        .get()
        .unwrap();
    prepared.TranscodeAsync().unwrap().get().unwrap();
}

fn open(path: &Path) -> StorageFile {
    StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))
        .unwrap()
        .get()
        .unwrap()
}

/// A file of sound or video as Windows itself describes it.
#[derive(Debug)]
pub struct Seen {
    /// The names Windows has for the container and the codecs, such as
    /// `MPEG4`, `H264` and `AAC`. Windows has no name for a WAV file.
    pub container: String,
    pub video: Option<String>,
    pub sound: Option<String>,
    /// Width and height of the picture as stored.
    pub size: (u32, u32),
    /// How many degrees a player has to turn the picture.
    pub turn: i32,
    pub duration: Duration,
}

pub fn seen(path: &Path) -> Seen {
    let file = open(path);
    let profile = MediaEncodingProfile::CreateFromFileAsync(&file)
        .unwrap()
        .get()
        .unwrap();
    let container = profile.Container().unwrap().Subtype().unwrap().to_string();
    let video = profile
        .Video()
        .ok()
        .filter(|video| video.Width().unwrap() > 0);
    let sound = profile
        .Audio()
        .ok()
        .filter(|sound| sound.SampleRate().unwrap() > 0);
    let size = video.as_ref().map_or((0, 0), |video| {
        (video.Width().unwrap(), video.Height().unwrap())
    });
    let turn = if video.is_some() {
        let properties = file.Properties().unwrap().GetVideoPropertiesAsync();
        properties.unwrap().get().unwrap().Orientation().unwrap().0
    } else {
        0
    };
    let source = MediaSource::CreateFromStorageFile(&file).unwrap();
    source.OpenAsync().unwrap().get().unwrap();
    let ticks = source.Duration().unwrap().Value().unwrap().Duration;
    source.Close().unwrap();
    Seen {
        container,
        video: video.map(|video| video.Subtype().unwrap().to_string()),
        sound: sound.map(|sound| sound.Subtype().unwrap().to_string()),
        size,
        turn,
        // A tick is a tenth of a microsecond.
        duration: Duration::from_micros(ticks.max(0) as u64 / 10),
    }
}
