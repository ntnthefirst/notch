//! A check that goes out on the internet. It is not part of the test run:
//! it is marked `ignore` and only runs when a person asks for it by name,
//! as `docs/manual-checks.md` describes.

use super::WinHttpFetcher;
use crate::strings::Lang;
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
