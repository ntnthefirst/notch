//! Checks that go out on the internet. They are not part of the test run:
//! they are marked `ignore` and only run when a person asks for them by
//! name, as `docs/manual-checks.md` describes.

use std::fs;

use super::WinHttpFetcher;
use crate::platform::scratch::Scratch;
use crate::strings::Lang;
use crate::updates::fetch::{bring, look};
use crate::widgets::layout::{Item, View, layout};
use crate::widgets::local::checklist::Ticks;
use crate::widgets::model::Source;
use crate::widgets::parse::widget_text;
use crate::widgets::shipped;
use crate::widgets::source::fetch;

/// Asks the services of the shipped widgets for their data, over real
/// HTTPS, and checks that the widgets find every value they show in it.
#[test]
#[ignore = "sends requests to the internet; run it by hand"]
fn the_shipped_sources_answer() {
    for shipped in shipped::ALL.iter().filter(|shipped| shipped.network) {
        let widget = widget_text(shipped.json, Lang::En).unwrap();
        let Some(Source::Https(url)) = &widget.source else {
            panic!("{} has no https source", shipped.id);
        };
        let data = fetch(&WinHttpFetcher, url)
            .unwrap_or_else(|error| panic!("{}: {}", shipped.id, error.sentence(Lang::En)));
        let ticks = Ticks::default();
        let view = View {
            data: Some(&data),
            ticks: &ticks,
            lang: Lang::En,
            fahrenheit: false,
        };
        for item in layout(&widget, &view).items {
            if let Item::Text(run) = item {
                assert!(!run.missing, "{} misses a value", shipped.id);
            }
        }
    }
}

/// Goes the whole way of an update with the last release on GitHub, next to
/// a file that stands for the program. Nothing of it is ever started.
#[test]
#[ignore = "fetches the last release from the internet; run it by hand"]
fn the_last_release_can_take_the_place_of_a_program() {
    let folder = Scratch::new("online-update");
    let program = folder.path().join("notch.exe");
    fs::write(&program, b"old").unwrap();
    let release = look(&WinHttpFetcher).unwrap();
    let asset = release.program.unwrap();
    let mut heard = 0;
    let ready = bring(&WinHttpFetcher, &program, &asset, &mut |so_far| {
        heard = so_far;
        true
    });
    let placed = ready.unwrap().place().unwrap();
    assert_eq!(heard, asset.size);
    assert_eq!(fs::metadata(&program).unwrap().len(), asset.size);
    println!("{:?}, {} bytes", release.version, asset.size);
    assert!(placed.undo());
    assert_eq!(fs::read(&program).unwrap(), b"old");
}
