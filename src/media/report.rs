//! What media sessions report: the words the platform and the model share.

use std::fmt;

use super::controls::{Controls, Repeat};
use super::timeline::TimelineReading;

/// Names a session for as long as it exists. The platform hands these out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SessionId(pub u64);

/// Names one album picture. A new id means the picture may be another
/// one; the bytes are read only when the panel wants to show them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ArtworkId(pub u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Closed,
    Opened,
    /// Between two tracks.
    Changing,
    Stopped,
    Playing,
    Paused,
}

/// What kind of thing a session plays, when it says so.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Unknown,
    Music,
    Video,
    Image,
}

/// What plays, as the session describes it. Any field can be empty.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork: Option<ArtworkId>,
}

/// Says which words are there, never what they are: what somebody
/// listens to is not for logs.
impl fmt::Debug for Track {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Track")
            .field("title", &!self.title.is_empty())
            .field("artist", &!self.artist.is_empty())
            .field("album", &!self.album.is_empty())
            .field("artwork", &self.artwork)
            .finish()
    }
}

impl Track {
    /// Whether the session gave no words at all, as most do for a moment
    /// between two tracks.
    pub fn is_blank(&self) -> bool {
        self.title.is_empty() && self.artist.is_empty() && self.album.is_empty()
    }

    /// Whether both describe the same piece. A picture that arrives late
    /// does not make it another one, and neither does an album name that
    /// is filled in afterwards.
    pub fn same_piece(&self, other: &Self) -> bool {
        let albums_agree =
            self.album == other.album || self.album.is_empty() || other.album.is_empty();
        self.title == other.title && self.artist == other.artist && albums_agree
    }
}

/// How a session plays right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playback {
    pub status: Status,
    pub kind: Kind,
    pub controls: Controls,
    /// Playback speed, where 1 is normal.
    pub rate: f64,
    /// `None` when the session does not say.
    pub shuffle: Option<bool>,
    pub repeat: Option<Repeat>,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            status: Status::default(),
            kind: Kind::default(),
            controls: Controls::NONE,
            rate: 1.0,
            shuffle: None,
            repeat: None,
        }
    }
}

/// Everything about one session, read in one go.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub id: SessionId,
    /// The app the session belongs to, as Windows names it.
    pub app_id: String,
    pub track: Track,
    pub playback: Playback,
    pub timeline: Option<TimelineReading>,
}

/// Something the sessions reported.
#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    /// A session appeared. Sent again for a known session, it brings
    /// everything known about it up to date.
    Added(Box<Snapshot>),
    Removed(SessionId),
    Track {
        id: SessionId,
        track: Track,
    },
    Playback {
        id: SessionId,
        playback: Playback,
    },
    Timeline {
        id: SessionId,
        timeline: TimelineReading,
    },
    /// The session Windows itself would show. Only a tie-breaker here.
    SystemCurrent(Option<SessionId>),
}

impl Update {
    /// The session an update is about.
    pub fn session(&self) -> Option<SessionId> {
        match self {
            Self::Added(snapshot) => Some(snapshot.id),
            Self::Removed(id)
            | Self::Track { id, .. }
            | Self::Playback { id, .. }
            | Self::Timeline { id, .. } => Some(*id),
            Self::SystemCurrent(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str, artist: &str, album: &str) -> Track {
        Track {
            title: title.to_owned(),
            artist: artist.to_owned(),
            album: album.to_owned(),
            artwork: None,
        }
    }

    #[test]
    fn a_track_in_a_log_says_nothing_of_what_plays() {
        let secret = track("a title", "an artist", "");
        let shown = format!("{secret:?}");
        assert_eq!(
            shown,
            "Track { title: true, artist: true, album: false, artwork: None }"
        );
        let update = Update::Track {
            id: SessionId(4),
            track: secret,
        };
        let shown = format!("{update:?}");
        assert!(!shown.contains("a title") && !shown.contains("an artist"));
    }

    #[test]
    fn a_track_without_words_is_blank() {
        assert!(Track::default().is_blank());
        let only_picture = Track {
            artwork: Some(ArtworkId(1)),
            ..Track::default()
        };
        assert!(only_picture.is_blank());
        assert!(!track("Song", "", "").is_blank());
        assert!(!track("", "Band", "").is_blank());
        assert!(!track("", "", "Album").is_blank());
    }

    #[test]
    fn a_late_picture_or_album_name_is_still_the_same_piece() {
        let first = track("Song", "Band", "");
        let with_album = track("Song", "Band", "Album");
        let with_picture = Track {
            artwork: Some(ArtworkId(7)),
            ..with_album.clone()
        };
        assert!(first.same_piece(&with_album));
        assert!(with_album.same_piece(&first));
        assert!(with_album.same_piece(&with_picture));
    }

    #[test]
    fn another_title_artist_or_album_is_another_piece() {
        let piece = track("Song", "Band", "Album");
        assert!(!piece.same_piece(&track("Other", "Band", "Album")));
        assert!(!piece.same_piece(&track("Song", "Others", "Album")));
        assert!(!piece.same_piece(&track("Song", "Band", "Live")));
        assert!(!piece.same_piece(&Track::default()));
    }

    #[test]
    fn every_update_but_the_system_pick_names_its_session() {
        let id = SessionId(4);
        let snapshot = Snapshot {
            id,
            app_id: "player.exe".to_owned(),
            track: Track::default(),
            playback: Playback::default(),
            timeline: None,
        };
        let timeline = TimelineReading {
            start_ms: 0,
            end_ms: 1,
            min_seek_ms: 0,
            max_seek_ms: 1,
            position_ms: 0,
            age_ms: 0,
        };
        let updates = [
            Update::Added(Box::new(snapshot)),
            Update::Removed(id),
            Update::Track {
                id,
                track: Track::default(),
            },
            Update::Playback {
                id,
                playback: Playback::default(),
            },
            Update::Timeline { id, timeline },
        ];
        for update in updates {
            assert_eq!(update.session(), Some(id), "{update:?}");
        }
        assert_eq!(Update::SystemCurrent(Some(id)).session(), None);
    }

    #[test]
    fn playback_starts_closed_at_normal_speed() {
        let playback = Playback::default();
        assert_eq!(playback.status, Status::Closed);
        assert_eq!(playback.kind, Kind::Unknown);
        assert_eq!(playback.rate, 1.0);
        assert_eq!(playback.controls, Controls::NONE);
        assert_eq!((playback.shuffle, playback.repeat), (None, None));
    }
}
