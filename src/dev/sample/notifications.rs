//! Notifications: a morning of messages from colleagues and friends,
//! grouped by the app they came from.

use super::{Content, Moment, State, Words};
use crate::notifications::{Access, Center, Content as Said, Focus, Lines, Notification};
use crate::strings::Lang;

/// Waiting is the time before the user was asked whether notifications
/// may be read, failing the time after a no.
pub const STATES: &[State] = &State::ALL;

/// How many notifications a busy morning leaves.
pub const BUSY_COUNT: usize = 30;

/// An app that sends notifications: what Windows calls it, and its name.
#[derive(Clone, Copy)]
struct App {
    id: &'static str,
    name: &'static str,
}

const TEAMS: App = App {
    id: "MSTeams_8wekyb3d8bbwe!MSTeams",
    name: "Microsoft Teams",
};
const OUTLOOK: App = App {
    id: "Microsoft.OutlookForWindows_8wekyb3d8bbwe!Microsoft.OutlookforWindows",
    name: "Outlook",
};
const WHATSAPP: App = App {
    id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App",
    name: "WhatsApp",
};
const SLACK: App = App {
    id: "com.squirrel.slack.slack",
    name: "Slack",
};

/// A notification: who it is from and what it says.
struct Message {
    app: App,
    title: Words,
    body: Words,
    minutes_ago: u64,
}

const fn message(app: App, title: Words, body: Words, minutes_ago: u64) -> Message {
    Message {
        app,
        title,
        body,
        minutes_ago,
    }
}

/// The oldest first.
const MORNING: &[Message] = &[
    message(
        WHATSAPP,
        Words::same("Mila"),
        Words::new(
            "Zondag brunch bij mij, elf uur. Kom je ook?",
            "Brunch at mine on Sunday, eleven o'clock. Are you coming?",
        ),
        96,
    ),
    message(
        OUTLOOK,
        Words::same("Priya"),
        Words::new(
            "Vertalingen Zeewind: de laatste teksten staan klaar",
            "Zeewind translations: the last texts are ready",
        ),
        47,
    ),
    message(
        WHATSAPP,
        Words::same("Jonas"),
        Words::new(
            "Donderdag zwemmen gaat door.",
            "Swimming on Thursday is on.",
        ),
        31,
    ),
    message(
        TEAMS,
        Words::same("Daan"),
        Words::new(
            "De export werkt weer. Kijk jij nog even mee?",
            "The export works again. Could you have a look?",
        ),
        12,
    ),
    message(
        TEAMS,
        Words::same("Sanne"),
        Words::new(
            "Ik zit al in de vergadering, kom maar binnen.",
            "I am already in the meeting, come on in.",
        ),
        1,
    ),
];

/// What a channel fills a morning with, said in turn by the colleagues.
const CHANNEL: Words = Words::new("Zeewind oplevering", "Zeewind delivery");
const SPEAKERS: [&str; 4] = ["Sanne", "Daan", "Priya", "Mateo"];
const REMARKS: [Words; 6] = [
    Words::new("Testronde staat klaar.", "The test round is ready."),
    Words::new(
        "Ik heb de open punten in de lijst gezet, met bij elk punt wie het oppakt en \
         wanneer het af moet zijn. Kijk even of je naam erbij staat.",
        "I put the open points in the list, each with who takes it and when it has to \
         be done. Have a look whether your name is on it.",
    ),
    Words::new(
        "Wie neemt het instelscherm?",
        "Who takes the settings screen?",
    ),
    Words::new("Ik, na de lunch.", "Me, after lunch."),
    Words::new(
        "Contrast op de exportknop is te laag.",
        "The contrast on the export button is too low.",
    ),
    Words::new(
        "Opgelost, staat in de volgende build.",
        "Fixed, it is in the next build.",
    ),
];
/// A mail with a subject that does not fit on a line.
const LONG_MAIL: Words = Words::new(
    "Uitnodiging: kwartaaloverleg met alle teams, de klankbordgroep en iedereen die verder \
     nog wil aanschuiven, donderdag in zaal 2.14",
    "Invitation: quarterly review with all teams, the sounding board and everyone else who \
     would like to join, Thursday in room 2.14",
);
const LONG_MAIL_AGO: u64 = 140;
/// When the channel started, in minutes before the moment, and how far
/// its remarks are apart.
const CHANNEL_AGO: u64 = 130;
const CHANNEL_APART: u64 = 5;

pub struct Sample {
    pub center: Center,
    /// What the user answered when asked whether notifications may be read.
    pub access: Access,
    lang: Lang,
}

impl Sample {
    /// The sentence that stands in for the list while it cannot be read.
    pub fn problem(&self) -> Option<String> {
        let problem = self.access.problem()?;
        Some(problem.sentence(self.lang))
    }
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let mut texts = Vec::new();
        for group in self.center.groups() {
            texts.push(group.app_name.to_owned());
            if let Lines::Shown(lines) = group.lines {
                let said = lines.iter().flat_map(|line| [line.title, line.body]);
                texts.extend(said.map(|text| text.as_str().to_owned()));
            }
        }
        texts.extend(self.problem());
        texts
    }
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let access = match state {
        State::Waiting => Access::NotAsked,
        State::Failing => Access::Denied,
        State::Full | State::Empty | State::Busy => Access::Allowed,
    };
    let mut listed = Vec::new();
    if state == State::Busy {
        listed.push(notification(
            OUTLOOK,
            "Sanne",
            LONG_MAIL.get(lang),
            LONG_MAIL_AGO,
        ));
        listed.extend(channel(lang));
    }
    if matches!(state, State::Full | State::Busy) {
        let morning = MORNING.iter().map(|message| {
            let (title, body) = (message.title.get(lang), message.body.get(lang));
            notification(message.app, title, body, message.minutes_ago)
        });
        listed.extend(morning);
    }
    for (notification, id) in listed.iter_mut().zip(1..) {
        notification.id = id;
    }
    let mut center = Center::new();
    center.sync(listed, Focus::Off);
    Some(Sample {
        center,
        access,
        lang,
    })
}

fn notification(app: App, title: &str, body: &str, minutes_ago: u64) -> Notification {
    Notification {
        id: 0,
        app_id: app.id.to_owned(),
        app_name: app.name.to_owned(),
        title: Said::new(title),
        body: Said::new(body),
        arrived_unix_ms: Moment::minutes_ago(minutes_ago),
    }
}

/// The remarks of a busy channel, enough to fill the morning.
fn channel(lang: Lang) -> Vec<Notification> {
    let count = BUSY_COUNT - MORNING.len() - 1;
    let remarks = REMARKS.iter().cycle().zip(SPEAKERS.iter().cycle());
    remarks
        .take(count)
        .zip(0..)
        .map(|((remark, speaker), turn)| {
            let title = format!("{speaker} ({})", CHANNEL.get(lang));
            let ago = CHANNEL_AGO.saturating_sub(turn * CHANNEL_APART);
            notification(SLACK, &title, remark.get(lang), ago)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_morning_of_messages_is_grouped_by_app() {
        for lang in Lang::ALL {
            let sample = sample(State::Full, lang).unwrap();
            assert_eq!(sample.center.count(), MORNING.len());
            let groups = sample.center.groups();
            let names: Vec<&str> = groups.iter().map(|group| group.app_name).collect();
            assert_eq!(names, [TEAMS.name, WHATSAPP.name, OUTLOOK.name]);
            assert_eq!(groups[0].count, 2);
            assert!(groups[0].newest_unix_ms < Moment::unix_ms());
            assert!(sample.problem().is_none());
        }
    }

    #[test]
    fn a_busy_morning_leaves_thirty_with_texts_that_do_not_fit() {
        for lang in Lang::ALL {
            let sample = sample(State::Busy, lang).unwrap();
            assert_eq!(sample.center.count(), BUSY_COUNT);
            assert!(sample.center.groups().len() >= 4);
            assert!(sample.texts().iter().any(|text| text.chars().count() > 120));
        }
    }

    #[test]
    fn without_permission_there_is_a_sentence_and_no_list() {
        for lang in Lang::ALL {
            let waiting = sample(State::Waiting, lang).unwrap();
            let failing = sample(State::Failing, lang).unwrap();
            assert_eq!(waiting.center.count() + failing.center.count(), 0);
            assert_ne!(waiting.problem().unwrap(), failing.problem().unwrap());
        }
        let empty = sample(State::Empty, Lang::Nl).unwrap();
        assert!(empty.center.groups().is_empty() && empty.problem().is_none());
    }
}
