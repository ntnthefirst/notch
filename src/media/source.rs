//! The app behind a session: what people call it, and which open window
//! is the one that plays.
//!
//! A session only carries an identifier. For a program it is the name of
//! its file or one the program made up, for a packaged app the family of
//! the package. One table says what the known ones are; the others are
//! called by what can be read from the identifier.

use super::{Kind, Session};
use crate::calls::{OpenWindow, WindowId};
use crate::smart::app;

struct Known {
    /// How the identifier starts, lowercase, without `.exe`. A letter or
    /// a digit after it makes it another app.
    ids: &'static [&'static str],
    name: &'static str,
    /// The program that owns the windows, as a lowercase file name
    /// without `.exe`.
    program: &'static str,
    plays: Plays,
}

/// What an app is for, as far as a live picture of it goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Plays {
    /// A browser or a video player: its window is worth watching.
    Video,
    /// Its window shows a list of songs.
    Music,
}

const fn known(
    ids: &'static [&'static str],
    name: &'static str,
    program: &'static str,
    plays: Plays,
) -> Known {
    Known {
        ids,
        name,
        program,
        plays,
    }
}

const APPS: &[Known] = &[
    known(
        &["msedge", "microsoft.microsoftedge"],
        "Microsoft Edge",
        "msedge",
        Plays::Video,
    ),
    known(
        &["chrome", "google.chrome"],
        "Google Chrome",
        "chrome",
        Plays::Video,
    ),
    // Firefox goes by a number that is made from the folder it is in.
    // This is the one of the folder its installer proposes.
    known(
        &["308046b0af4a39cb", "firefox", "mozilla.firefox"],
        "Firefox",
        "firefox",
        Plays::Video,
    ),
    known(&["brave"], "Brave", "brave", Plays::Video),
    known(&["vivaldi"], "Vivaldi", "vivaldi", Plays::Video),
    known(&["opera", "operasoftware"], "Opera", "opera", Plays::Video),
    known(&["vlc", "videolan"], "VLC", "vlc", Plays::Video),
    known(&["mpc-hc64", "mpc-hc"], "MPC-HC", "mpc-hc64", Plays::Video),
    known(&["mpc-be64", "mpc-be"], "MPC-BE", "mpc-be64", Plays::Video),
    known(
        &["4df9e0f8.netflix"],
        "Netflix",
        "applicationframehost",
        Plays::Video,
    ),
    known(
        &["spotify", "spotifyab.spotifymusic"],
        "Spotify",
        "spotify",
        Plays::Music,
    ),
    known(
        &["microsoft.zunemusic"],
        "Media Player",
        "microsoft.media.player",
        Plays::Music,
    ),
    known(
        &["appleinc.applemusic"],
        "Apple Music",
        "applemusic",
        Plays::Music,
    ),
    known(&["foobar2000"], "foobar2000", "foobar2000", Plays::Music),
    known(&["aimp"], "AIMP", "aimp", Plays::Music),
    known(&["musicbee"], "MusicBee", "musicbee", Plays::Music),
    known(&["tidal"], "TIDAL", "tidal", Plays::Music),
    known(&["deezer"], "Deezer", "deezer", Plays::Music),
];

fn find(app_id: &str) -> Option<&'static Known> {
    let id = app::stem(app_id).to_lowercase();
    APPS.iter().find(|known| {
        known.ids.iter().any(|start| {
            id.strip_prefix(start)
                .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
        })
    })
}

/// The program that owns the windows of a known app, as a lowercase file
/// name without `.exe`.
pub fn program(app_id: &str) -> Option<&'static str> {
    find(app_id).map(|known| known.program)
}

/// What people call the app with this identifier.
pub fn name(app_id: &str) -> String {
    if let Some(known) = find(app_id) {
        return known.name.to_owned();
    }
    let stem = app::stem(app_id);
    // A package: `Publisher.Name_code!Entry`.
    let family = stem.split(['!', '_']).next().unwrap_or(stem);
    let is_package = family.len() < stem.len();
    let word = if is_package {
        family.rsplit('.').next().unwrap_or(family)
    } else {
        stem
    };
    let mut letters = word.trim().chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => app_id.trim().to_owned(),
    }
}

/// The program that plays something to look at in `session`, as a
/// lowercase file name without `.exe`. `None` when it plays music.
fn video_program(session: &Session) -> Option<String> {
    let known = find(session.app_id());
    let plays_video = match session.playback().kind {
        Kind::Video => true,
        Kind::Image => false,
        // Browsers call nearly everything music.
        Kind::Music | Kind::Unknown => known.is_some_and(|known| known.plays == Plays::Video),
    };
    if !plays_video {
        return None;
    }
    let own_program = app::key(session.app_id());
    known.map(|known| known.program.to_owned()).or(own_program)
}

/// Whether `session` plays something to look at in the program `process`
/// at this moment.
pub fn plays_video_in(session: &Session, process: &str) -> bool {
    session.is_playing()
        && video_program(session).is_some_and(|program| app::key(process) == Some(program))
}

/// The window in which `session` plays something to look at, among
/// `windows`, which come front to back. `None` when it plays music, or
/// when no window of the app is there.
pub fn window_of(session: &Session, windows: &[OpenWindow]) -> Option<WindowId> {
    let program = video_program(session)?;
    let title = session.track().title.to_lowercase();
    let mut own = windows
        .iter()
        .filter(|window| app::key(&window.process).as_ref() == Some(&program))
        // A window without a title is a part of the app, not its face.
        .filter(|window| !window.title.trim().is_empty());
    let mut first = None;
    let titled = own.find(|window| {
        first = first.or(Some(window.id));
        !title.is_empty() && window.title.to_lowercase().contains(&title)
    });
    // The tab that plays is not always the one that shows. The window
    // that was in front last is the best guess then.
    titled.map(|window| window.id).or(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::{Media, Playback, SessionId, Snapshot, Track, Update};

    fn window(id: isize, process: &str, title: &str) -> OpenWindow {
        OpenWindow {
            id: WindowId(id),
            process: process.to_owned(),
            title: title.to_owned(),
            class: "Sample".to_owned(),
        }
    }

    fn media(app_id: &str, title: &str, kind: Kind) -> Media {
        let mut media = Media::new();
        let snapshot = Snapshot {
            id: SessionId(1),
            app_id: app_id.to_owned(),
            track: Track {
                title: title.to_owned(),
                ..Track::default()
            },
            playback: Playback {
                kind,
                ..Playback::default()
            },
            timeline: None,
        };
        media.apply(Update::Added(Box::new(snapshot)), 0);
        media
    }

    fn found(app_id: &str, title: &str, kind: Kind, windows: &[OpenWindow]) -> Option<isize> {
        let media = media(app_id, title, kind);
        window_of(&media.sessions()[0], windows).map(|id| id.0)
    }

    #[test]
    fn known_apps_go_by_the_name_people_use() {
        let cases = [
            ("Spotify.exe", "Spotify"),
            ("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "Spotify"),
            ("MSEdge", "Microsoft Edge"),
            ("Chrome.UserData.Profile1", "Google Chrome"),
            ("308046B0AF4A39CB", "Firefox"),
            (
                "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic",
                "Media Player",
            ),
            (r"C:\Apps\vlc.exe", "VLC"),
        ];
        for (id, expected) in cases {
            assert_eq!(name(id), expected, "{id}");
        }
    }

    #[test]
    fn other_apps_go_by_what_their_identifier_says() {
        let cases = [
            ("winamp.exe", "Winamp"),
            ("Contoso.RadioHour_1abc2def3ghij!App", "RadioHour"),
            ("spotifyfan.exe", "Spotifyfan"),
            ("", ""),
        ];
        for (id, expected) in cases {
            assert_eq!(name(id), expected, "{id}");
        }
    }

    #[test]
    fn the_window_with_the_title_of_the_video_is_the_one() {
        let windows = [
            window(1, "msedge.exe", "Inbox - Edge"),
            window(2, "msedge.exe", "Building Forms - Edge"),
            window(3, "chrome.exe", "Building forms - Chrome"),
        ];
        assert_eq!(
            found("MSEdge", "Building forms", Kind::Music, &windows),
            Some(2)
        );
        // The tab that plays is behind another one.
        assert_eq!(
            found("MSEdge", "Something else", Kind::Video, &windows),
            Some(1)
        );
        assert_eq!(found("MSEdge", "", Kind::Unknown, &windows), Some(1));
        assert_eq!(
            found("Brave", "Building forms", Kind::Video, &windows),
            None
        );
    }

    #[test]
    fn music_has_no_window_to_watch() {
        let windows = [
            window(1, "Spotify.exe", "Kelp Parade - Avondrood"),
            window(2, "clips.exe", "Holiday"),
            window(3, "vlc.exe", ""),
        ];
        assert_eq!(
            found("Spotify.exe", "Avondrood", Kind::Music, &windows),
            None
        );
        // An app nobody knows says itself that it plays a video.
        assert_eq!(
            found("clips.exe", "Holiday", Kind::Video, &windows),
            Some(2)
        );
        assert_eq!(found("clips.exe", "Holiday", Kind::Music, &windows), None);
        assert_eq!(found("vlc.exe", "", Kind::Video, &windows), None);
    }
}
