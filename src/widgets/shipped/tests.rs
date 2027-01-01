use super::*;
use crate::json;
use crate::net::UrlError;
use crate::storage::testing::TestDir;
use crate::system::battery::{Battery, Flow};
use crate::theme::widgets::FILE_MAX_BYTES;
use crate::widgets::layout::{HitAction, Item, View, layout};
use crate::widgets::local::checklist::{self, Ticks};
use crate::widgets::local::countdown::{self, Moment};
use crate::widgets::local::system::{self, Health, Memory};
use crate::widgets::model::Source;
use crate::widgets::parse::{Reason, widget_text};

const THIRD_PARTY: &str = include_str!("../../../THIRD_PARTY.md");

fn read(id: &str, lang: Lang) -> Widget {
    widget_text(find(id).unwrap().json, lang).unwrap()
}

/// What each shipped widget would be shown with.
fn sample(widget: &Widget) -> Value {
    match widget.id.as_str() {
        "weather" => json::parse(
            r#"{"current":{"temperature_2m":12.34,"apparent_temperature":10.1,
                "relative_humidity_2m":81,"wind_speed_10m":14.2},
                "hourly":{"temperature_2m":[8,7,7,6,6,7,9,11,12,13,14,15,15,14,13,12,11,10,9,9,8,8,7,7]}}"#,
        )
        .unwrap(),
        "github-stars" => {
            json::parse(r#"{"stargazers_count":104321,"forks_count":13950}"#).unwrap()
        }
        "system-health" => system::data(&Health {
            cpu_percent: Some(12.4),
            memory: Some(Memory {
                total_bytes: 16 << 30,
                free_bytes: 6 << 30,
            }),
            battery: Some(Battery {
                percent: 80,
                flow: Flow::Charging,
                minutes_left: None,
            }),
        }),
        "countdown" => {
            let Some(Source::Countdown(countdown)) = &widget.source else {
                panic!("a countdown expected");
            };
            countdown::data(countdown, Moment::parse("2027-06-01T08:30").unwrap())
        }
        "checklist" => checklist::data(widget, &Ticks::of(&["water"])),
        other => panic!("no sample for {other}"),
    }
}

fn texts(widget: &Widget, data: &Value, lang: Lang) -> Vec<String> {
    let ticks = Ticks::default();
    let view = View {
        data: Some(data),
        ticks: &ticks,
        lang,
        fahrenheit: false,
    };
    layout(widget, &view)
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text(run) => Some(match &run.unit {
                Some(unit) => format!("{} {unit}", run.text),
                None => run.text.clone(),
            }),
            _ => None,
        })
        .collect()
}

#[test]
fn the_five_widgets_ship() {
    let ids: Vec<&str> = ALL.iter().map(|shipped| shipped.id).collect();
    assert_eq!(
        ids,
        [
            "weather",
            "countdown",
            "checklist",
            "github-stars",
            "system-health"
        ]
    );
    assert!(find("weather").is_some());
    assert!(find("Weather").is_none());
    assert!(find("../weather").is_none());
}

#[test]
fn every_shipped_widget_passes_the_validator_in_both_languages() {
    for shipped in ALL {
        assert!(shipped.json.len() <= FILE_MAX_BYTES);
        for lang in Lang::ALL {
            let widget = widget_text(shipped.json, lang)
                .unwrap_or_else(|problem| panic!("{}: {}", shipped.id, problem.sentence(lang)));
            assert_eq!(widget.id.as_str(), shipped.id);
            let network = widget.source.as_ref().is_some_and(Source::is_network);
            assert_eq!(network, shipped.network, "{}", shipped.id);
        }
    }
}

#[test]
fn every_shipped_widget_fits_its_card() {
    for shipped in ALL {
        for lang in Lang::ALL {
            let widget = read(shipped.id, lang);
            let data = sample(&widget);
            let ticks = Ticks::default();
            for data in [None, Some(&data)] {
                let view = View {
                    data,
                    ticks: &ticks,
                    lang,
                    fahrenheit: false,
                };
                let layout = layout(&widget, &view);
                assert_eq!(layout.hidden, 0, "{} hides something", shipped.id);
                let missing = layout.items.iter().any(|item| match item {
                    Item::Text(run) => run.missing,
                    _ => false,
                });
                // With its data every value is there; without, the
                // placeholders stand in, unless the widget needs no data.
                if data.is_some() {
                    assert!(!missing, "{} misses a value", shipped.id);
                }
            }
        }
    }
}

#[test]
fn the_shipped_widgets_show_what_they_promise() {
    let weather = read("weather", Lang::Nl);
    assert_eq!(
        texts(&weather, &sample(&weather), Lang::Nl),
        [
            "Weer in Brussel",
            "Nu",
            "12,3 \u{b0}C",
            "10\u{b0}",
            "Voelt als",
            "14 km/u",
            "Wind",
            "81%",
            "Vocht"
        ]
    );
    let stars = read("github-stars", Lang::En);
    assert_eq!(
        texts(&stars, &sample(&stars), Lang::En),
        ["rust-lang/rust", "Stars", "104k", "14k", "Forks", "Open"]
    );
    let health = read("system-health", Lang::En);
    assert_eq!(
        texts(&health, &sample(&health), Lang::En),
        [
            "This PC",
            "12%",
            "Processor",
            "63%",
            "Memory",
            "80%",
            "Battery",
            "10.0 of 16 GB in use"
        ]
    );
    let countdown = read("countdown", Lang::En);
    assert_eq!(
        texts(&countdown, &sample(&countdown), Lang::En),
        ["Countdown to 2028", "To go", "213 days", "15 h and 30 min"]
    );
    let list = read("checklist", Lang::Nl);
    assert_eq!(
        texts(&list, &sample(&list), Lang::Nl),
        [
            "Vandaag",
            "1/3",
            "Water drinken",
            "Even bewegen",
            "Inbox leegmaken"
        ]
    );
}

#[test]
fn the_network_widgets_only_contact_the_services_that_are_named() {
    let hosts: Vec<(String, &str)> = ALL
        .iter()
        .filter(|shipped| shipped.network)
        .map(|shipped| match read(shipped.id, Lang::En).source {
            Some(Source::Https(url)) => (url.host().to_owned(), shipped.id),
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    assert_eq!(
        hosts,
        [
            ("api.open-meteo.com".to_owned(), "weather"),
            ("api.github.com".to_owned(), "github-stars")
        ]
    );
    for (host, id) in hosts {
        assert!(THIRD_PARTY.contains(&host), "{host} is not named");
        assert!(THIRD_PARTY.contains(&format!("assets/widgets/{id}.json")));
    }
    // The only link a shipped button opens.
    let stars = read("github-stars", Lang::En);
    let ticks = Ticks::default();
    let view = View {
        data: None,
        ticks: &ticks,
        lang: Lang::En,
        fahrenheit: false,
    };
    let hits = layout(&stars, &view).hits;
    let [hit] = hits.as_slice() else {
        panic!("one button expected");
    };
    let HitAction::Open(link) = &hit.action else {
        panic!("a link expected");
    };
    assert_eq!(link.as_str(), "https://github.com/rust-lang/rust");
}

#[test]
fn parameters_are_filled_in_and_stay_what_they_are() {
    let weather = find("weather").unwrap();
    assert_eq!(
        weather.params(),
        [
            ("place".to_owned(), "Brussel".to_owned()),
            ("latitude".to_owned(), "50.85".to_owned()),
            ("longitude".to_owned(), "4.35".to_owned())
        ]
    );
    assert!(find("checklist").unwrap().params().is_empty());

    let text = weather
        .with_params(&[
            ("place", "Gent"),
            ("latitude", "51.05"),
            ("longitude", "3.72"),
        ])
        .unwrap();
    assert!(!text.contains("$schema"));
    let widget = widget_text(&text, Lang::Nl).unwrap();
    assert_eq!(widget.title.render(None, Lang::Nl).text, "Weer in Gent");
    let Some(Source::Https(url)) = &widget.source else {
        panic!("an https source expected");
    };
    assert!(url.target().contains("latitude=51.05&longitude=3.72&"));

    assert_eq!(weather.with_params(&[("city", "Gent")]), Err("city"));
    assert_eq!(
        find("checklist").unwrap().with_params(&[("a", "b")]),
        Err("a")
    );
}

#[test]
fn a_parameter_cannot_point_a_widget_somewhere_else() {
    let stars = find("github-stars").unwrap();
    let hostile = [
        ("owner", "../../users"),
        ("repo", "x?access_token=1#"),
        ("owner", "evil.example/"),
        ("repo", "a b"),
        ("owner", "@evil.example"),
    ];
    for (name, value) in hostile {
        let text = stars.with_params(&[(name, value)]).unwrap();
        let widget = widget_text(&text, Lang::En).unwrap();
        let Some(Source::Https(url)) = &widget.source else {
            panic!("an https source expected");
        };
        assert_eq!(url.host(), "api.github.com", "{value}");
        assert!(url.target().starts_with("/repos/"), "{value}");
        assert!(url.target().split('/').all(|part| part != ".."), "{value}");
        assert!(!url.target().contains('?'), "{value}");
    }
    // A parameter that is nothing but dots would climb out of its place.
    for value in ["..", "."] {
        let text = stars.with_params(&[("owner", value)]).unwrap();
        let problem = widget_text(&text, Lang::En).unwrap_err();
        assert_eq!(problem.path, "source.url", "{value}");
        assert_eq!(problem.reason, Reason::Url(UrlError::Dots), "{value}");
    }
    let weather = find("weather").unwrap();
    let text = weather
        .with_params(&[("latitude", "1&longitude=99")])
        .unwrap();
    let Some(Source::Https(url)) = widget_text(&text, Lang::En).unwrap().source else {
        panic!("an https source expected");
    };
    assert!(
        url.target()
            .contains("latitude=1%26longitude%3D99&longitude=4.35&")
    );
}

#[test]
fn enabling_saves_the_widget_like_any_other() {
    let test = TestDir::new("shipped-enable");
    let dir = test.data_dir();
    assert!(store::list(&dir, Lang::En).widgets.is_empty());

    let widget = enable(&dir, "github-stars", &[("repo", "cargo")], Lang::En).unwrap();
    assert_eq!(widget.title.render(None, Lang::En).text, "rust-lang/cargo");
    enable(&dir, "checklist", &[], Lang::Nl).unwrap();
    let listing = store::list(&dir, Lang::En);
    let ids: Vec<&str> = listing.widgets.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, ["checklist", "github-stars"]);
    assert!(listing.skipped.is_empty());

    assert_eq!(
        enable(&dir, "nothing", &[], Lang::En),
        Err(StoreError::NotFound)
    );
    let unknown = enable(&dir, "weather", &[("town", "Gent")], Lang::En).unwrap_err();
    let StoreError::Invalid(problem) = &unknown else {
        panic!("unexpected {unknown:?}");
    };
    assert_eq!(
        (problem.path.as_str(), &problem.reason),
        ("params.town", &Reason::Unknown)
    );
    let empty = enable(&dir, "weather", &[("place", "")], Lang::En).unwrap_err();
    assert!(matches!(empty, StoreError::Invalid(problem) if problem.reason == Reason::Empty));
    let date = enable(&dir, "countdown", &[("date", "soon")], Lang::En).unwrap_err();
    assert!(matches!(date, StoreError::Invalid(problem) if problem.reason == Reason::BadDate));
    assert_eq!(store::list(&dir, Lang::En).widgets.len(), 2);
}

#[test]
fn the_weather_is_in_fahrenheit_where_the_region_has_it() {
    let weather = read("weather", Lang::En);
    let data = sample(&weather);
    let view = View {
        data: Some(&data),
        ticks: &Ticks::default(),
        lang: Lang::En,
        fahrenheit: true,
    };
    let items = layout(&weather, &view).items;
    let stat = items.iter().find_map(|item| match item {
        Item::Text(run) if run.unit.is_some() => Some((run.text.as_str(), run.unit.as_deref())),
        _ => None,
    });
    assert_eq!(stat, Some(("54.2", Some("\u{b0}F"))));
}
