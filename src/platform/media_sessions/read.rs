//! Reads what a media session reports into the words of the model, and
//! passes commands on to it.

use std::time::{SystemTime, UNIX_EPOCH};

use windows::Foundation::IReference;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionPlaybackControls as SessionControls,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as SessionStatus,
};
use windows::Media::{MediaPlaybackAutoRepeatMode, MediaPlaybackType};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::core::{Error, HRESULT, Result, RuntimeType};

use crate::media::{
    Command, Control, Controls, Kind, Playback, Repeat, Status, TimelineReading, Track,
};
use crate::theme::media::ARTWORK_MAX_BYTES;

/// Windows counts time in steps of 100 nanoseconds.
const TICKS_PER_MS: i64 = 10_000;
/// Milliseconds from the start of the Windows calendar, in 1601, to the
/// start of the Unix one.
const WINDOWS_TO_UNIX_MS: i64 = 11_644_473_600_000;
/// `E_BOUNDS`: the value asked for is out of range.
const TOO_LARGE: HRESULT = HRESULT(0x8000_000B_u32 as i32);

/// The app a session belongs to. Empty when Windows will not say.
pub(super) fn app_id(session: &Session) -> String {
    session
        .SourceAppUserModelId()
        .map(|id| id.to_string_lossy())
        .unwrap_or_default()
}

/// What a session says about its track, and where its picture can be
/// read from.
pub(super) struct Properties {
    /// Without a picture: the caller names it.
    pub track: Track,
    pub thumbnail: Option<IRandomAccessStreamReference>,
}

/// Asks the session's app for its track. Waits for the answer.
pub(super) fn properties(session: &Session) -> Result<Properties> {
    let properties = session.TryGetMediaPropertiesAsync()?.get()?;
    let text = |field: Result<windows::core::HSTRING>| {
        field.map(|text| text.to_string_lossy()).unwrap_or_default()
    };
    Ok(Properties {
        track: Track {
            title: text(properties.Title()),
            artist: text(properties.Artist()),
            album: text(properties.AlbumTitle()),
            artwork: None,
        },
        thumbnail: properties.Thumbnail().ok(),
    })
}

pub(super) fn playback(session: &Session) -> Result<Playback> {
    let info = session.GetPlaybackInfo()?;
    Ok(Playback {
        status: status(info.PlaybackStatus()?),
        kind: value(info.PlaybackType()).map_or(Kind::Unknown, kind),
        controls: info
            .Controls()
            .map(|controls| supported(&controls))
            .unwrap_or_default(),
        rate: value(info.PlaybackRate()).unwrap_or(1.0),
        shuffle: value(info.IsShuffleActive()),
        repeat: value(info.AutoRepeatMode()).and_then(repeat),
    })
}

pub(super) fn timeline(session: &Session) -> Result<TimelineReading> {
    let timeline = session.GetTimelineProperties()?;
    Ok(TimelineReading {
        start_ms: ticks_to_ms(timeline.StartTime()?.Duration),
        end_ms: ticks_to_ms(timeline.EndTime()?.Duration),
        min_seek_ms: ticks_to_ms(timeline.MinSeekTime()?.Duration),
        max_seek_ms: ticks_to_ms(timeline.MaxSeekTime()?.Duration),
        position_ms: ticks_to_ms(timeline.Position()?.Duration),
        age_ms: age_ms(timeline.LastUpdatedTime()?.UniversalTime, now_ticks()),
    })
}

/// Reads a picture into memory. Waits for the app that holds it.
pub(super) fn thumbnail_bytes(reference: &IRandomAccessStreamReference) -> Result<Vec<u8>> {
    let stream = reference.OpenReadAsync()?.get()?;
    let size = stream.Size()?;
    if size > ARTWORK_MAX_BYTES {
        return Err(Error::from_hresult(TOO_LARGE));
    }
    // The size limit above keeps this well inside 32 bits.
    let length = size as u32;
    let reader = DataReader::CreateDataReader(&stream)?;
    let loaded = reader.LoadAsync(length)?.get()?;
    let mut bytes = vec![0_u8; loaded.min(length) as usize];
    let read = reader.ReadBytes(&mut bytes);
    // Closing the reader closes the stream under it as well.
    let _ = reader.Close();
    read.map(|()| bytes)
}

/// Passes a command to the session. Waits for the app to answer; `false`
/// means it refused.
pub(super) fn send(session: &Session, command: Command) -> Result<bool> {
    let asked = match command {
        Command::Play => session.TryPlayAsync(),
        Command::Pause => session.TryPauseAsync(),
        Command::Stop => session.TryStopAsync(),
        Command::TogglePlayPause => session.TryTogglePlayPauseAsync(),
        Command::Next => session.TrySkipNextAsync(),
        Command::Previous => session.TrySkipPreviousAsync(),
        Command::FastForward => session.TryFastForwardAsync(),
        Command::Rewind => session.TryRewindAsync(),
        Command::Seek { position_ms } => {
            session.TryChangePlaybackPositionAsync(ms_to_ticks(position_ms))
        }
        Command::Shuffle(on) => session.TryChangeShuffleActiveAsync(on),
        Command::Repeat(mode) => session.TryChangeAutoRepeatModeAsync(repeat_mode(mode)),
        Command::Rate(rate) => session.TryChangePlaybackRateAsync(rate),
    };
    asked?.get()
}

/// The value of an optional field. Windows hands out no object at all
/// when the app left the field empty.
fn value<T: RuntimeType + 'static>(field: Result<IReference<T>>) -> Option<T> {
    field.and_then(|reference| reference.Value()).ok()
}

fn supported(controls: &SessionControls) -> Controls {
    let flags = [
        (Control::Play, controls.IsPlayEnabled()),
        (Control::Pause, controls.IsPauseEnabled()),
        (Control::Stop, controls.IsStopEnabled()),
        (
            Control::TogglePlayPause,
            controls.IsPlayPauseToggleEnabled(),
        ),
        (Control::Next, controls.IsNextEnabled()),
        (Control::Previous, controls.IsPreviousEnabled()),
        (Control::FastForward, controls.IsFastForwardEnabled()),
        (Control::Rewind, controls.IsRewindEnabled()),
        (Control::Seek, controls.IsPlaybackPositionEnabled()),
        (Control::Shuffle, controls.IsShuffleEnabled()),
        (Control::Repeat, controls.IsRepeatEnabled()),
        (Control::Rate, controls.IsPlaybackRateEnabled()),
    ];
    flags
        .into_iter()
        .filter(|(_, enabled)| matches!(enabled, Ok(true)))
        .map(|(control, _)| control)
        .collect()
}

fn status(status: SessionStatus) -> Status {
    match status {
        SessionStatus::Opened => Status::Opened,
        SessionStatus::Changing => Status::Changing,
        SessionStatus::Stopped => Status::Stopped,
        SessionStatus::Playing => Status::Playing,
        SessionStatus::Paused => Status::Paused,
        _ => Status::Closed,
    }
}

fn kind(kind: MediaPlaybackType) -> Kind {
    match kind {
        MediaPlaybackType::Music => Kind::Music,
        MediaPlaybackType::Video => Kind::Video,
        MediaPlaybackType::Image => Kind::Image,
        _ => Kind::Unknown,
    }
}

fn repeat(mode: MediaPlaybackAutoRepeatMode) -> Option<Repeat> {
    match mode {
        MediaPlaybackAutoRepeatMode::None => Some(Repeat::Off),
        MediaPlaybackAutoRepeatMode::Track => Some(Repeat::Track),
        MediaPlaybackAutoRepeatMode::List => Some(Repeat::List),
        _ => None,
    }
}

fn repeat_mode(repeat: Repeat) -> MediaPlaybackAutoRepeatMode {
    match repeat {
        Repeat::Off => MediaPlaybackAutoRepeatMode::None,
        Repeat::Track => MediaPlaybackAutoRepeatMode::Track,
        Repeat::List => MediaPlaybackAutoRepeatMode::List,
    }
}

/// A time span in milliseconds. Apps that report a negative one mean
/// nothing by it.
fn ticks_to_ms(ticks: i64) -> u64 {
    u64::try_from(ticks / TICKS_PER_MS).unwrap_or(0)
}

fn ms_to_ticks(ms: u64) -> i64 {
    i64::try_from(ms)
        .unwrap_or(i64::MAX)
        .saturating_mul(TICKS_PER_MS)
}

/// How long ago a session stamped its timeline. An app that never filled
/// the stamp in, or stamped it in the future, counts as just now.
fn age_ms(updated_ticks: i64, now_ticks: i64) -> u64 {
    if updated_ticks <= 0 {
        return 0;
    }
    ticks_to_ms(now_ticks.saturating_sub(updated_ticks))
}

/// The time of day as Windows stamps it: ticks since 1601, in UTC.
fn now_ticks() -> i64 {
    let unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        });
    unix_ms
        .saturating_add(WINDOWS_TO_UNIX_MS)
        .saturating_mul(TICKS_PER_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_spans_become_milliseconds() {
        assert_eq!(ticks_to_ms(0), 0);
        assert_eq!(ticks_to_ms(9_999), 0);
        assert_eq!(ticks_to_ms(10_000), 1);
        assert_eq!(ticks_to_ms(1_805_000_000), 180_500);
        assert_eq!(ticks_to_ms(-50_000), 0);
        assert_eq!(ticks_to_ms(i64::MIN), 0);
        assert_eq!(ticks_to_ms(i64::MAX), 922_337_203_685_477);
    }

    #[test]
    fn positions_become_ticks_without_overflow() {
        assert_eq!(ms_to_ticks(0), 0);
        assert_eq!(ms_to_ticks(180_500), 1_805_000_000);
        assert_eq!(ms_to_ticks(u64::MAX), i64::MAX);
        assert_eq!(ticks_to_ms(ms_to_ticks(61_234)), 61_234);
    }

    #[test]
    fn the_age_of_a_stamp_is_the_time_since() {
        let now = 133_000_000_000_000_000;
        assert_eq!(age_ms(now, now), 0);
        assert_eq!(age_ms(now - 450_000_000, now), 45_000);
        // Never filled in, or ahead of the clock: as good as now.
        assert_eq!(age_ms(0, now), 0);
        assert_eq!(age_ms(-5, now), 0);
        assert_eq!(age_ms(now + 450_000_000, now), 0);
    }

    #[test]
    fn the_clock_reads_in_the_calendar_of_windows() {
        // 2020 and 2100 as Windows counts them.
        let year_2020 = 132_223_104_000_000_000;
        let year_2100 = 157_469_184_000_000_000;
        let now = now_ticks();
        assert!(now > year_2020 && now < year_2100, "{now}");
    }

    #[test]
    fn every_status_kind_and_repeat_mode_has_its_word() {
        let statuses = [
            (SessionStatus::Closed, Status::Closed),
            (SessionStatus::Opened, Status::Opened),
            (SessionStatus::Changing, Status::Changing),
            (SessionStatus::Stopped, Status::Stopped),
            (SessionStatus::Playing, Status::Playing),
            (SessionStatus::Paused, Status::Paused),
            (SessionStatus(99), Status::Closed),
        ];
        for (from, to) in statuses {
            assert_eq!(status(from), to);
        }
        assert_eq!(kind(MediaPlaybackType::Music), Kind::Music);
        assert_eq!(kind(MediaPlaybackType::Video), Kind::Video);
        assert_eq!(kind(MediaPlaybackType::Image), Kind::Image);
        assert_eq!(kind(MediaPlaybackType::Unknown), Kind::Unknown);
        assert_eq!(kind(MediaPlaybackType(42)), Kind::Unknown);
        for mode in [Repeat::Off, Repeat::Track, Repeat::List] {
            assert_eq!(repeat(repeat_mode(mode)), Some(mode));
        }
        assert_eq!(repeat(MediaPlaybackAutoRepeatMode(42)), None);
    }
}
