use super::*;

fn open(id: isize, process: &str, title: &str) -> OpenWindow {
    OpenWindow {
        id: WindowId(id),
        process: process.to_owned(),
        title: title.to_owned(),
        class: String::new(),
    }
}

fn found(app_id: &str, title: &str, windows: &[OpenWindow]) -> Option<isize> {
    window(&AppTarget::titled(app_id, title), windows).map(|window| window.0)
}

#[test]
fn the_window_that_names_the_song_wins_over_the_front_one() {
    let windows = [
        open(1, "chrome.exe", "Nieuws"),
        open(2, "msedge.exe", "Postvak - Microsoft Edge"),
        open(3, "msedge.exe", "Blue Train - Microsoft Edge"),
    ];
    assert_eq!(found("MSEdge", "blue train", &windows), Some(3));
    assert_eq!(found("MSEdge", "", &windows), Some(2));
    assert_eq!(found("MSEdge", "Iets anders", &windows), Some(2));
    assert_eq!(found("Spotify.exe", "", &windows), None);
}

#[test]
fn a_program_is_found_by_its_id_its_package_or_its_path() {
    let windows = [
        open(1, r"C:\Apps\Spotify.exe", "Spotify Premium"),
        open(2, "WindowsTerminal.exe", "PowerShell"),
        open(3, "slack.exe", "Slack"),
        open(4, "notepad.exe", "Kladblok"),
        open(5, "ApplicationFrameHost.exe", "Calculator"),
    ];
    let spotify = "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify";
    assert_eq!(found(spotify, "", &windows), Some(1));
    let terminal = "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App";
    assert_eq!(found(terminal, "", &windows), Some(2));
    assert_eq!(found("com.squirrel.slack.slack", "", &windows), Some(3));
    assert_eq!(found(r"C:\Windows\notepad.exe", "", &windows), Some(4));
    let calculator = "Microsoft.Calculator_8wekyb3d8bbwe!App";
    assert_eq!(found(calculator, "", &windows), Some(5));
}

#[test]
fn a_window_without_a_title_is_not_gone_to() {
    let windows = [open(1, "spotify.exe", "  ")];
    assert_eq!(found("Spotify.exe", "", &windows), None);
}

#[test]
fn without_a_window_only_an_app_id_leads_to_the_app() {
    assert!(openable("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"));
    assert!(openable("MSEdge"));
    assert!(openable(
        r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\notepad.exe"
    ));
    for id in ["", "Spotify.exe", r"C:\Apps\tool.EXE", "a\"b"] {
        assert!(!openable(id), "{id}");
        assert!(!reachable(id, &[]), "{id}");
    }
    let windows = [open(1, "spotify.exe", "Spotify")];
    assert!(reachable("Spotify.exe", &windows));
}

#[test]
fn a_target_is_formatted_without_what_it_holds() {
    let target = AppTarget::titled(r"C:\Users\x\app.exe", "geheim");
    assert_eq!(format!("{target:?}"), "AppTarget(..)");
}
