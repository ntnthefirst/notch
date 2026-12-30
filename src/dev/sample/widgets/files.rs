//! The parameters of the shipped widgets, the answers of their sources,
//! and the widget files that were written for the samples.

use super::super::Words;

/// Where the weather is asked for.
pub(super) const PLACE: [(&str, &str); 3] = [
    ("place", "Utrecht"),
    ("latitude", "52.09"),
    ("longitude", "5.12"),
];
/// A repository that does not exist.
pub(super) const REPOSITORY: [(&str, &str); 2] =
    [("owner", "kraanvogel-studio"), ("repo", "zeewind")];
/// What is counted down to: the delivery on the Friday of the week.
pub(super) const DELIVERY: Words = Words::new("de oplevering", "the delivery");
pub(super) const DELIVERY_DATE: &str = "2026-11-13";
/// The items of the checklist that are done.
pub(super) const TICKED: [&str; 2] = ["water", "inbox"];

/// A grey day in November, hour by hour.
pub(super) const WEATHER: &str = r#"{
  "current": {
    "temperature_2m": 9.4,
    "apparent_temperature": 7.1,
    "relative_humidity_2m": 82,
    "wind_speed_10m": 14.2
  },
  "hourly": {
    "temperature_2m": [
      6.1, 5.8, 5.6, 5.3, 5.2, 5.4, 5.9, 6.6, 7.5, 8.4, 9.1, 9.8,
      10.4, 10.9, 11.1, 10.8, 10.2, 9.5, 8.9, 8.3, 7.8, 7.4, 7.0, 6.7
    ]
  }
}"#;

pub(super) const STARS: &str = r#"{ "stargazers_count": 1284, "forks_count": 96 }"#;

/// A widget without a source that fills a large card to the brim: a long
/// text, a bar and a list of twelve.
pub(super) const SPRINT: &str = r#"{
  "version": 1,
  "id": "sprint",
  "title": {
    "nl": "Sprint 23 van Zeewind: stand van zaken",
    "en": "Zeewind sprint 23: where things stand"
  },
  "size": "large",
  "accent": "purple",
  "elements": [
    {
      "type": "text",
      "lines": 4,
      "text": {
        "nl": "We ronden deze week de testronde af, verwerken de laatste opmerkingen op het instelscherm en leveren vrijdag op. Alles wat daarna nog binnenkomt schuift door naar Kompas, tenzij het de oplevering tegenhoudt.",
        "en": "This week we finish the test round, work in the last comments on the settings screen and deliver on Friday. Everything that comes in after that moves on to Kompas, unless it holds up the delivery."
      }
    },
    {
      "type": "progress",
      "label": {
        "nl": "Afgerond",
        "en": "Done"
      },
      "text": "16/25",
      "value": 16,
      "max": 25
    },
    {
      "type": "list",
      "items": [
        {
          "label": {
            "nl": "Instelscherm: sneltoetsen kiezen en opslaan",
            "en": "Settings screen: choose and save shortcuts"
          },
          "value": "Sanne"
        },
        {
          "label": {
            "nl": "Export naar PDF met alle pagina's",
            "en": "Export to PDF with all pages"
          },
          "value": "Daan"
        },
        {
          "label": {
            "nl": "Vertalingen nalopen",
            "en": "Go over the translations"
          },
          "value": "Priya"
        },
        {
          "label": {
            "nl": "Contrast van de exportknop",
            "en": "Contrast of the export button"
          },
          "value": "Mateo"
        },
        {
          "label": {
            "nl": "Weekstrook op een klein scherm",
            "en": "Week strip on a small screen"
          },
          "value": "Sanne"
        },
        {
          "label": {
            "nl": "Zoekbalk: lege uitkomst",
            "en": "Search bar: empty result"
          },
          "value": "Daan"
        },
        {
          "label": {
            "nl": "Meldingenpaneel: lange teksten afbreken",
            "en": "Notifications panel: cut long texts"
          },
          "value": "Priya"
        },
        {
          "label": {
            "nl": "Inlogscherm: foutmelding",
            "en": "Sign-in screen: error message"
          },
          "value": "Mateo"
        },
        {
          "label": {
            "nl": "Handleiding bijwerken",
            "en": "Update the manual"
          },
          "value": "Sanne"
        },
        {
          "label": {
            "nl": "Testronde twee",
            "en": "Test round two"
          },
          "value": {
            "nl": "iedereen",
            "en": "everyone"
          }
        },
        {
          "label": {
            "nl": "Demo voorbereiden",
            "en": "Prepare the demo"
          },
          "value": "Daan"
        },
        {
          "label": {
            "nl": "Verslag schrijven",
            "en": "Write the report"
          },
          "value": "Priya"
        }
      ]
    }
  ]
}"#;

/// A small widget with a source on the network and a button that
/// reports an action.
pub(super) const BUILD: &str = r#"{
  "version": 1,
  "id": "build",
  "title": {
    "nl": "Build van Zeewind",
    "en": "Zeewind build"
  },
  "accent": "red",
  "source": {
    "type": "https",
    "url": "https://example.com/zeewind/build.json"
  },
  "refresh": 600,
  "elements": [
    {
      "type": "stat",
      "label": {
        "nl": "Laatste build",
        "en": "Last build"
      },
      "value": "{{minutes}}",
      "unit": {
        "nl": "min geleden",
        "en": "min ago"
      }
    },
    {
      "type": "text",
      "style": "caption",
      "text": "{{branch}}"
    },
    {
      "type": "button",
      "label": {
        "nl": "Opnieuw bouwen",
        "en": "Build again"
      },
      "action": "rebuild"
    }
  ]
}"#;

pub(super) const BUILD_ANSWER: &str = r#"{ "minutes": 7, "branch": "instelscherm-sneltoetsen" }"#;

/// A file in the folder of the widgets that is not a widget: it has no
/// elements.
pub(super) const BROKEN: &str = r#"{ "version": 1, "id": "notities", "title": "Notities" }"#;
pub(super) const BROKEN_NAME: &str = "notities.json";
