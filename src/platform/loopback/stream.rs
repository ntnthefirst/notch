//! The WASAPI side of the capture: a loopback stream on the default
//! output, woken by Windows whenever there is sound to read.

use std::slice;

use windows::Win32::Foundation::{
    CloseHandle, E_NOTIMPL, HANDLE, WAIT_EVENT, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    AUDCLNT_STREAMFLAGS_LOOPBACK, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
    MMDeviceEnumerator, WAVEFORMATEX, WAVEFORMATEXTENSIBLE, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects};
use windows::core::{Error, GUID, Result};

use crate::media::{PcmFormat, SampleFormat, Waveform};
use crate::theme::media::WAVE_BUFFER_MS;

/// Windows counts stream time in steps of 100 nanoseconds.
const TICKS_PER_MS: i64 = 10_000;

/// Whole numbers (`WAVE_FORMAT_PCM`).
const TAG_PCM: u16 = 1;
/// Floating point (`WAVE_FORMAT_IEEE_FLOAT`).
const TAG_FLOAT: u16 = 3;
/// The real kind is in the longer form of the format
/// (`WAVE_FORMAT_EXTENSIBLE`).
const TAG_EXTENSIBLE: u16 = 0xFFFE;
/// How many bytes the longer form adds to the short one.
const EXTENSION_BYTES: u16 = 22;
/// `KSDATAFORMAT_SUBTYPE_PCM`.
const SUBTYPE_PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
/// `KSDATAFORMAT_SUBTYPE_IEEE_FLOAT`.
const SUBTYPE_FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);

/// A Windows event: something a thread can sleep on until another thread
/// or Windows itself sets it. It resets itself when a sleeper wakes.
pub(super) struct Event(HANDLE);

// SAFETY: an event handle is a number the kernel hands out. Setting it
// and waiting on it are allowed from any thread at any time.
unsafe impl Send for Event {}
// SAFETY: as above; the kernel does the locking.
unsafe impl Sync for Event {}

impl Event {
    pub(super) fn new() -> Result<Self> {
        // SAFETY: no attributes and no name, so no pointers are passed.
        // The handle is closed in Drop.
        unsafe { CreateEventW(None, false, false, None) }.map(Self)
    }

    pub(super) fn set(&self) {
        // SAFETY: the handle is open for as long as `self` lives.
        // Setting an open event does not fail in a way worth handling.
        let _ = unsafe { SetEvent(self.0) };
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateEventW and is closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Why a wait ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Woken {
    /// The owner wants the capture to end.
    Stop,
    /// Windows has sound ready.
    Sound,
    /// Nothing happened for as long as was asked.
    Timeout,
}

/// A running loopback stream. Stopped when dropped.
pub(super) struct Stream {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    sound: Event,
    format: PcmFormat,
}

impl Stream {
    /// Opens a stream on the output that plays music now and starts it.
    /// Reading it makes no sound and changes nothing for other apps.
    pub(super) fn start() -> Result<Self> {
        let sound = Event::new()?;
        // SAFETY: plain COM calls with valid arguments. The mix format
        // is only read while its owner below is alive, and the event
        // handle outlives the client, which is declared before it.
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let mix = MixFormat(client.GetMixFormat()?);
            let format = read_format(mix.0).ok_or_else(|| Error::from(E_NOTIMPL))?;
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                i64::from(WAVE_BUFFER_MS) * TICKS_PER_MS,
                0,
                mix.0,
                None,
            )?;
            client.SetEventHandle(sound.0)?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Self {
                client,
                capture,
                sound,
                format,
            })
        }
    }

    pub(super) const fn format(&self) -> PcmFormat {
        self.format
    }

    /// Sleeps until there is sound, `stop` is set, or the time is up.
    pub(super) fn wait(&self, stop: &Event, timeout_ms: u32) -> Result<Woken> {
        // SAFETY: both handles are open for the length of the call.
        let woken = unsafe { WaitForMultipleObjects(&[stop.0, self.sound.0], false, timeout_ms) };
        woken_by(woken)
    }

    /// Feeds everything Windows has ready to the waveform.
    pub(super) fn drain(&self, waveform: &mut Waveform) -> Result<()> {
        let frame_bytes = self.format.frame_bytes();
        loop {
            // SAFETY: plain COM call on a live object.
            if unsafe { self.capture.GetNextPacketSize()? } == 0 {
                return Ok(());
            }
            let mut data = std::ptr::null_mut();
            let mut frames = 0_u32;
            let mut flags = 0_u32;
            // SAFETY: the three pointers are to locals that live through
            // the call. The packet is given back below, before the next
            // one is asked for.
            unsafe {
                self.capture
                    .GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
            }
            let count = frames as usize;
            if data.is_null() || flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                waveform.push_silence(count);
            } else {
                // SAFETY: Windows hands out `frames` whole frames of the
                // format the stream was opened with, readable until the
                // packet is given back.
                waveform.push(unsafe { slice::from_raw_parts(data, count * frame_bytes) });
            }
            // SAFETY: gives back the packet taken above, in full.
            unsafe { self.capture.ReleaseBuffer(frames)? };
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: plain COM call on a live object.
        // A device that is gone has stopped already.
        let _ = unsafe { self.client.Stop() };
    }
}

fn woken_by(woken: WAIT_EVENT) -> Result<Woken> {
    if woken == WAIT_OBJECT_0 {
        Ok(Woken::Stop)
    } else if woken.0 == WAIT_OBJECT_0.0 + 1 {
        Ok(Woken::Sound)
    } else if woken == WAIT_TIMEOUT {
        Ok(Woken::Timeout)
    } else if woken == WAIT_FAILED {
        Err(Error::from_win32())
    } else {
        // Only events are waited on, so nothing else is expected.
        Err(Error::from(E_NOTIMPL))
    }
}

/// The format Windows mixes all sound of a device in. Windows allocates
/// it; it is freed when this is dropped.
struct MixFormat(*mut WAVEFORMATEX);

impl Drop for MixFormat {
    fn drop(&mut self) {
        // SAFETY: the pointer came from GetMixFormat, which asks for it
        // to be freed this way, once.
        unsafe { CoTaskMemFree(Some(self.0.cast_const().cast())) };
    }
}

/// Reads a format as Windows describes it. `None` for a null pointer
/// and for formats the waveform cannot read.
///
/// # Safety
/// A pointer that is not null must point to a readable `WAVEFORMATEX`,
/// followed by as many more bytes as its `cbSize` says.
unsafe fn read_format(format: *const WAVEFORMATEX) -> Option<PcmFormat> {
    if format.is_null() {
        return None;
    }
    // SAFETY: by the contract above. The record is packed, so it is
    // copied out rather than referenced.
    let wave = unsafe { format.read_unaligned() };
    let extensible = wave.wFormatTag == TAG_EXTENSIBLE && wave.cbSize >= EXTENSION_BYTES;
    let subtype = extensible.then(|| {
        // SAFETY: the tag and the size together say that the longer
        // form is there to read.
        unsafe { format.cast::<WAVEFORMATEXTENSIBLE>().read_unaligned() }.SubFormat
    });
    pcm_format(
        wave.wFormatTag,
        subtype,
        wave.nSamplesPerSec,
        wave.nChannels,
        wave.wBitsPerSample,
    )
}

/// Which sample format a description stands for, if the waveform can
/// read it.
fn pcm_format(
    tag: u16,
    subtype: Option<GUID>,
    sample_rate: u32,
    channels: u16,
    bits: u16,
) -> Option<PcmFormat> {
    let float = match (tag, subtype) {
        (TAG_PCM, _) => false,
        (TAG_FLOAT, _) => true,
        (TAG_EXTENSIBLE, Some(subtype)) if subtype == SUBTYPE_PCM => false,
        (TAG_EXTENSIBLE, Some(subtype)) if subtype == SUBTYPE_FLOAT => true,
        _ => return None,
    };
    let sample = match (float, bits) {
        (true, 32) => SampleFormat::Float32,
        (false, 16) => SampleFormat::Int16,
        (false, 24) => SampleFormat::Int24,
        (false, 32) => SampleFormat::Int32,
        _ => return None,
    };
    (sample_rate > 0 && channels > 0).then_some(PcmFormat {
        sample_rate,
        channels,
        sample,
    })
}

#[cfg(test)]
mod tests {
    use windows::Win32::Media::Audio::WAVEFORMATEXTENSIBLE_0;

    use super::*;

    fn stereo(sample: SampleFormat) -> Option<PcmFormat> {
        Some(PcmFormat {
            sample_rate: 48_000,
            channels: 2,
            sample,
        })
    }

    #[test]
    fn the_usual_formats_are_understood() {
        let read = |tag, subtype, bits| pcm_format(tag, subtype, 48_000, 2, bits);
        assert_eq!(read(TAG_FLOAT, None, 32), stereo(SampleFormat::Float32));
        assert_eq!(read(TAG_PCM, None, 16), stereo(SampleFormat::Int16));
        assert_eq!(read(TAG_PCM, None, 24), stereo(SampleFormat::Int24));
        assert_eq!(read(TAG_PCM, None, 32), stereo(SampleFormat::Int32));
        assert_eq!(
            read(TAG_EXTENSIBLE, Some(SUBTYPE_FLOAT), 32),
            stereo(SampleFormat::Float32)
        );
        assert_eq!(
            read(TAG_EXTENSIBLE, Some(SUBTYPE_PCM), 16),
            stereo(SampleFormat::Int16)
        );
    }

    #[test]
    fn formats_the_waveform_cannot_read_are_refused() {
        let read = |tag, subtype, bits| pcm_format(tag, subtype, 48_000, 2, bits);
        // Floats of 64 bits, whole numbers of 8, and kinds nobody knows.
        assert_eq!(read(TAG_FLOAT, None, 64), None);
        assert_eq!(read(TAG_PCM, None, 8), None);
        assert_eq!(read(0x0055, None, 16), None);
        assert_eq!(read(TAG_EXTENSIBLE, None, 32), None);
        assert_eq!(read(TAG_EXTENSIBLE, Some(GUID::from_u128(9)), 32), None);
        assert_eq!(pcm_format(TAG_FLOAT, None, 0, 2, 32), None);
        assert_eq!(pcm_format(TAG_FLOAT, None, 48_000, 0, 32), None);
    }

    #[test]
    fn a_format_is_read_the_way_windows_lays_it_out() {
        let short = WAVEFORMATEX {
            wFormatTag: TAG_PCM,
            nChannels: 2,
            nSamplesPerSec: 44_100,
            nAvgBytesPerSec: 176_400,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let long = WAVEFORMATEXTENSIBLE {
            Format: WAVEFORMATEX {
                wFormatTag: TAG_EXTENSIBLE,
                nChannels: 6,
                nSamplesPerSec: 48_000,
                nAvgBytesPerSec: 1_152_000,
                nBlockAlign: 24,
                wBitsPerSample: 32,
                cbSize: EXTENSION_BYTES,
            },
            Samples: WAVEFORMATEXTENSIBLE_0 {
                wValidBitsPerSample: 32,
            },
            dwChannelMask: 0x3F,
            SubFormat: SUBTYPE_FLOAT,
        };
        // A longer form that says it is too short to hold its kind.
        let mut cut = long;
        cut.Format.cbSize = 0;
        // SAFETY: each pointer is to a whole record of the form its tag
        // and size announce, or is null.
        let (short, long, cut, none) = unsafe {
            (
                read_format(&short),
                read_format((&raw const long).cast()),
                read_format((&raw const cut).cast()),
                read_format(std::ptr::null()),
            )
        };
        assert_eq!(
            short,
            Some(PcmFormat {
                sample_rate: 44_100,
                channels: 2,
                sample: SampleFormat::Int16,
            })
        );
        assert_eq!(
            long,
            Some(PcmFormat {
                sample_rate: 48_000,
                channels: 6,
                sample: SampleFormat::Float32,
            })
        );
        assert_eq!(cut, None);
        assert_eq!(none, None);
    }

    #[test]
    fn a_wait_ends_for_one_of_three_reasons() {
        assert_eq!(woken_by(WAIT_OBJECT_0).unwrap(), Woken::Stop);
        assert_eq!(woken_by(WAIT_EVENT(1)).unwrap(), Woken::Sound);
        assert_eq!(woken_by(WAIT_TIMEOUT).unwrap(), Woken::Timeout);
        assert!(woken_by(WAIT_EVENT(0x80)).is_err());
    }

    #[test]
    fn an_event_wakes_a_sleeper_once() {
        let stop = Event::new().unwrap();
        let other = Event::new().unwrap();
        let wait = |ms| {
            // SAFETY: both handles are open for the length of the call.
            woken_by(unsafe { WaitForMultipleObjects(&[stop.0, other.0], false, ms) }).unwrap()
        };
        assert_eq!(wait(0), Woken::Timeout);
        other.set();
        assert_eq!(wait(0), Woken::Sound);
        assert_eq!(wait(0), Woken::Timeout);
        stop.set();
        other.set();
        // Stopping wins over sound that is waiting.
        assert_eq!(wait(0), Woken::Stop);
    }
}
