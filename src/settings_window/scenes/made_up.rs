//! What the made-up user of the window has.

use crate::mail::Failure;
use crate::mail::account::{Entry, Provider, Standing};
use crate::settings::notifications::MutedApp;
use crate::settings_window::{CalendarEntry, LangChoice, Model};
use crate::smart::counters::{AppUsage, Used};
use crate::strings::Lang;

fn entry(id: u32, name: &str, host: &str, stale: bool) -> CalendarEntry {
    CalendarEntry {
        id,
        name: name.to_owned(),
        host: host.to_owned(),
        colour: (id * 2 % 8) as u8,
        stale,
    }
}

fn mailbox(id: u32, provider: Provider, address: &str, standing: Standing) -> Entry {
    Entry {
        id,
        provider,
        address: address.to_owned(),
        standing,
    }
}

/// A made-up world.
pub(super) fn model(lang: Lang) -> Model {
    let mut model = Model {
        windows_lang: LangChoice(lang),
        data_folder: r"C:\Users\Sam\AppData\Local\Notch".to_owned(),
        calendars: vec![
            entry(1, "Werk", "calendar.example.com", false),
            entry(2, "Lessen", "rooster.example.org", true),
        ],
        tools: super::tools::linked(),
        connection: Some(super::tools::connection()),
        waved_away: false,
        habits: vec![AppUsage {
            app: "Visual Studio Code".to_owned(),
            pages: vec![Used {
                name: "clipboard".to_owned(),
                uses: 12,
            }],
            formats: Vec::new(),
        }],
        mail: vec![
            mailbox(1, Provider::Apple, "sam@example.com", Standing::Connected),
            mailbox(
                2,
                Provider::Other,
                "info@example.org",
                Standing::Failed(Failure::Refused),
            ),
        ],
        ..Model::default()
    };
    model.settings.notifications.muted.0 = vec![MutedApp {
        key: "mail".to_owned(),
        name: "Mail".to_owned(),
    }];
    model
}

pub(super) fn lengthen(model: &mut Model) {
    let long = "Lesrooster van de opleiding toegepaste informatica, tweede jaar, groep B";
    model.calendars = vec![entry(
        1,
        long,
        "a-very-long-host-name.calendars.departments.example-university.org",
        true,
    )];
    model.data_folder =
        r"C:\Users\Anne-Sophie van den Broeck\AppData\Local\Notch\profiles\second".to_owned();
}
