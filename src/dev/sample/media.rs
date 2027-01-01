//! Media: what plays, with a cover for each piece and the bars of the
//! sound. The songs, the bands and the talks are made up.

use std::f32::consts::TAU;

use super::pictures::cover;
use super::{Content, Moment, State, Words};
use crate::media::{
    ArtworkId, Control, Kind, Media, PcmFormat, Playback, SampleFormat, SessionId, Snapshot,
    Status, TimelineReading, Track, Update, Waveform,
};
use crate::platform::bitmap::Pixels;
use crate::strings::Lang;
use crate::theme::media::WAVE_BANDS;
use crate::theme::sample::COVER_SIDE;

/// No error to show: a player that fails just goes away.
pub const STATES: &[State] = &[State::Full, State::Empty, State::Waiting, State::Busy];

const MS_PER_SECOND: u64 = 1_000;
/// The sound the bars are made from: half a second of a few tones.
const SOUND: PcmFormat = PcmFormat {
    sample_rate: 48_000,
    channels: 1,
    sample: SampleFormat::Float32,
};
const SOUND_FRAMES: u32 = 24_000;
/// The tones, each with its pitch in Hz and how loud it is.
const TONES: [(f32, f32); 4] = [(110.0, 0.5), (440.0, 0.3), (1_760.0, 0.25), (5_200.0, 0.1)];
/// How many times as loud each tone is in the beat that ends the sound.
const BEAT: [f32; 4] = [1.6, 0.1, 1.4, 0.3];

/// One player and what it has loaded.
struct Piece {
    app: &'static str,
    title: Words,
    artist: Words,
    album: Words,
    /// Which cover it has, if any.
    cover: Option<usize>,
    status: Status,
    kind: Kind,
    /// How long it is and how far it is, in seconds.
    length: u64,
    at: u64,
    rate: f64,
}

const SONG: Piece = Piece {
    app: "Spotify.exe",
    title: Words::same("Avondrood"),
    artist: Words::same("Kelp Parade"),
    album: Words::same("Lage Zon"),
    cover: Some(0),
    status: Status::Playing,
    kind: Kind::Music,
    length: 228,
    at: 72,
    rate: 1.0,
};

const TALK: Piece = Piece {
    app: "MSEdge",
    title: Words::new(
        "Toegankelijke formulieren bouwen",
        "Building accessible forms",
    ),
    artist: Words::same("Webdag 2026"),
    album: Words::same(""),
    cover: None,
    status: Status::Paused,
    kind: Kind::Video,
    length: 1_860,
    at: 431,
    rate: 1.0,
};

/// What a long evening leaves open: titles that do not fit, a podcast at
/// speed, a player that stopped.
const MORE: [Piece; 4] = [
    Piece {
        app: "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic",
        title: Words::new(
            "Trage Vloed (lange nachtversie, opnieuw gemixt voor de laatste trein naar huis)",
            "Slow Tide (long night version, mixed again for the last train home)",
        ),
        artist: Words::new(
            "Polder Static met Mirte & de Golven en het Koor van de Havenstraat",
            "Polder Static with Mirte & de Golven and the Harbour Street Choir",
        ),
        album: Words::same("Getijden"),
        cover: Some(1),
        status: Status::Paused,
        kind: Kind::Music,
        length: 544,
        at: 12,
        rate: 1.0,
    },
    Piece {
        app: "firefox.exe",
        title: Words::new(
            "Aflevering 48: waarom elke planning uitloopt en wat je daar als klein team aan doet",
            "Episode 48: why every schedule slips and what a small team can do about it",
        ),
        artist: Words::new("De Koffiepauze", "The Coffee Break"),
        album: Words::same(""),
        cover: Some(3),
        status: Status::Paused,
        kind: Kind::Music,
        length: 3_125,
        at: 1_904,
        rate: 1.5,
    },
    Piece {
        app: "vlc.exe",
        title: Words::same("Kamer 12"),
        artist: Words::same("Nachtbus 14"),
        album: Words::same("Dienstregeling"),
        cover: Some(4),
        status: Status::Stopped,
        kind: Kind::Music,
        length: 197,
        at: 0,
        rate: 1.0,
    },
    Piece {
        app: "foobar2000.exe",
        title: Words::same("Northern Platform"),
        artist: Words::same("The Quiet Motors"),
        album: Words::same("Idle Hours"),
        cover: Some(2),
        status: Status::Paused,
        kind: Kind::Music,
        length: 263,
        at: 140,
        rate: 1.0,
    },
];

pub struct Sample {
    pub media: Media,
    /// The cover of every piece that has one.
    pub covers: Vec<(ArtworkId, Pixels)>,
    /// The bars of the sound, each from 0 to 1, low pitch first.
    pub levels: Vec<f32>,
}

impl Sample {
    /// What the players are asked for "now".
    pub fn now_ms(&self) -> u64 {
        Moment::unix_ms()
    }

    pub fn cover(&self, id: ArtworkId) -> Option<&Pixels> {
        let found = self.covers.iter().find(|(known, _)| *known == id);
        found.map(|(_, cover)| cover)
    }
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let sessions = self.media.sessions().iter();
        sessions
            .flat_map(|session| {
                let track = session.track();
                [
                    session.app_id().to_owned(),
                    track.title.clone(),
                    track.artist.clone(),
                    track.album.clone(),
                ]
            })
            .collect()
    }

    fn pictures(&self) -> Vec<&Pixels> {
        self.covers.iter().map(|(_, cover)| cover).collect()
    }
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let pieces: Vec<&Piece> = match state {
        State::Full => vec![&SONG, &TALK],
        State::Busy => [&SONG, &TALK].into_iter().chain(&MORE).collect(),
        State::Empty | State::Waiting => Vec::new(),
        State::Failing => return None,
    };
    let mut sample = Sample {
        media: Media::new(),
        covers: Vec::new(),
        levels: vec![0.0; WAVE_BANDS],
    };
    for (index, piece) in pieces.iter().enumerate() {
        let id = index as u64 + 1;
        if let Some(number) = piece.cover {
            let cover = cover(number, COVER_SIDE)?;
            sample.covers.push((ArtworkId(id), cover));
        }
        // The older a player, the longer ago it was added.
        let added = Moment::minutes_ago((pieces.len() - index) as u64);
        let update = Update::Added(Box::new(snapshot(piece, id, lang)));
        sample.media.apply(update, added);
    }
    if state == State::Waiting {
        sample.media.apply(loading(), Moment::seconds_ago(1));
    }
    if sample
        .media
        .current()
        .is_some_and(|session| session.is_playing())
    {
        sample.levels = levels(WAVE_BANDS);
    }
    Some(sample)
}

fn snapshot(piece: &Piece, id: u64, lang: Lang) -> Snapshot {
    let music = [
        Control::Next,
        Control::Previous,
        Control::Shuffle,
        Control::Repeat,
    ];
    let video = [Control::FastForward, Control::Rewind, Control::Rate];
    let own: &[Control] = if piece.kind == Kind::Video {
        &video
    } else {
        &music
    };
    let shared = [
        Control::Play,
        Control::Pause,
        Control::TogglePlayPause,
        Control::Seek,
    ];
    let length = piece.length * MS_PER_SECOND;
    Snapshot {
        id: SessionId(id),
        app_id: piece.app.to_owned(),
        track: Track {
            title: piece.title.get(lang).to_owned(),
            artist: piece.artist.get(lang).to_owned(),
            album: piece.album.get(lang).to_owned(),
            artwork: piece.cover.map(|_| ArtworkId(id)),
        },
        playback: Playback {
            status: piece.status,
            kind: piece.kind,
            controls: shared.iter().chain(own).copied().collect(),
            rate: piece.rate,
            shuffle: (piece.kind == Kind::Music).then_some(true),
            ..Playback::default()
        },
        timeline: Some(TimelineReading {
            start_ms: 0,
            end_ms: length,
            min_seek_ms: 0,
            max_seek_ms: length,
            position_ms: piece.at * MS_PER_SECOND,
            age_ms: 0,
        }),
    }
}

/// A player that has just opened and has not said yet what it plays.
fn loading() -> Update {
    Update::Added(Box::new(Snapshot {
        id: SessionId(1),
        app_id: SONG.app.to_owned(),
        track: Track::default(),
        playback: Playback {
            status: Status::Changing,
            ..Playback::default()
        },
        timeline: None,
    }))
}

/// The bars of a moment of sound, from the same code that draws them for
/// real sound.
pub fn levels(bands: usize) -> Vec<f32> {
    let mut wave = Waveform::new(SOUND, bands);
    let rate = SOUND.sample_rate as f32;
    let sound: Vec<u8> = (0..SOUND_FRAMES)
        .flat_map(|frame| {
            let time = frame as f32 / rate;
            let tones = TONES.iter();
            let level: f32 = tones
                .map(|(pitch, loud)| loud * (time * pitch * TAU).sin())
                .sum();
            level.to_le_bytes()
        })
        .collect();
    wave.push(&sound);
    // A beat on top, so the bars stand apart as they do with music.
    let beat: Vec<u8> = (0..SOUND_FRAMES / 4)
        .flat_map(|frame| {
            let time = frame as f32 / rate;
            let tones = TONES.iter().zip(BEAT);
            let level: f32 = tones
                .map(|((pitch, loud), times)| loud * times * (time * pitch * TAU).sin())
                .sum();
            level.to_le_bytes()
        })
        .collect();
    wave.push(&beat);
    wave.levels().to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_plays_with_its_cover_and_moving_bars() {
        for lang in Lang::ALL {
            let sample = sample(State::Full, lang).unwrap();
            let current = sample.media.current().unwrap();
            assert!(current.is_playing());
            assert_eq!(current.track().title, SONG.title.get(lang));
            let cover = current.track().artwork.and_then(|id| sample.cover(id));
            assert_eq!(cover.unwrap().width(), COVER_SIDE);
            let position = current.position_ms(sample.now_ms()).unwrap();
            assert!(position > SONG.at * MS_PER_SECOND && position < SONG.length * MS_PER_SECOND);
            assert_eq!(sample.levels.len(), WAVE_BANDS);
            assert!(sample.levels.iter().any(|level| *level > 0.2));
            assert!(
                sample
                    .levels
                    .iter()
                    .all(|level| (0.0..=1.0).contains(level))
            );
        }
    }

    #[test]
    fn a_video_waits_without_a_cover() {
        let sample = sample(State::Full, Lang::En).unwrap();
        let talk = &sample.media.sessions()[1];
        assert_eq!(talk.playback().kind, Kind::Video);
        assert!(!talk.is_playing() && talk.track().artwork.is_none());
        assert_eq!(sample.pictures().len(), 1);
    }

    #[test]
    fn the_other_states_show_what_they_are_named_for() {
        let empty = sample(State::Empty, Lang::Nl).unwrap();
        assert!(empty.media.current().is_none());
        assert!(empty.levels.iter().all(|level| *level == 0.0));

        let waiting = sample(State::Waiting, Lang::Nl).unwrap();
        let opened = waiting.media.current().unwrap();
        assert!(opened.track().is_blank() && opened.timeline().is_none());

        let busy = sample(State::Busy, Lang::En).unwrap();
        assert_eq!(busy.media.sessions().len(), 2 + MORE.len());
        assert_eq!(busy.pictures().len(), 5);
        assert!(busy.texts().iter().any(|text| text.chars().count() > 60));
        assert!(busy.media.current().unwrap().is_playing());
        assert!(sample(State::Failing, Lang::Nl).is_none());
    }
}
