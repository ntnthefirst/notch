//! Sharing with a phone: the code to scan, what waits to be downloaded
//! and what came in.

use std::io;
use std::path::Path;
use std::time::Duration;

use super::{Content, State, Words, cast};
use crate::phone::server::{Offered, StartError};
use crate::phone::session::{Event, Limits, Session};
use crate::qr::{self, Level, Matrix};
use crate::strings::Lang;

/// Waiting is the moment before the address is known.
pub const STATES: &[State] = &State::ALL;

/// What the code leads to in a sample. The real link points at this PC
/// and is about as long; this one leads nowhere, so that a picture of
/// the page can be shared.
pub const LINK: &str = "https://example.com/phone/sample-link-for-the-pictures/";

const KB: u64 = 1_024;
/// How many files went each way on a busy day.
const BUSY_OFFERED: usize = 12;
const BUSY_RECEIVED: u64 = 15;
/// The size of the first of them in KB, and how much each next one adds.
const BUSY_SIZE_KB: u64 = 900;
const BUSY_SIZE_STEP_KB: u64 = 77;

/// Files that wait for the phone, below the home folder.
const OFFERED: [Words; 2] = [
    Words::new(
        r"Documents\Zeewind\offerte-zeewind.pdf",
        r"Documents\Zeewind\quote-zeewind.pdf",
    ),
    Words::new(
        r"Pictures\schets-weekstrook.jpg",
        r"Pictures\sketch-week-strip.jpg",
    ),
];
/// Files the phone sent, with their size in KB.
const RECEIVED: [(Words, u64); 2] = [
    (
        Words::new("whiteboard-overleg.jpg", "whiteboard-meeting.jpg"),
        3_420,
    ),
    (Words::new("bonnetje-lunch.jpg", "receipt-lunch.jpg"), 1_180),
];
/// A photo from the phone with a name that does not fit.
const LONG_PHOTO: Words = Words::new(
    "foto-van-het-whiteboard-na-het-overleg-over-de-oplevering-van-zeewind",
    "photo-of-the-whiteboard-after-the-meeting-about-the-delivery-of-zeewind",
);

pub struct Sample {
    /// The link the phone opens, once sharing runs.
    pub link: Option<&'static str>,
    /// The same link as a code to scan.
    pub code: Option<Matrix>,
    /// What the phone may download.
    pub offered: Vec<Offered>,
    /// What came in from the phone, as the session reported it.
    pub received: Vec<Event>,
    /// The sentence that stands in for the code when sharing did not
    /// start.
    pub problem: Option<&'static str>,
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let offered = self.offered.iter().map(|file| file.name.clone());
        let received = self.received.iter().filter_map(|event| match event {
            Event::FileReceived { name, .. } => Some(name.clone()),
            Event::FileDownloaded { .. } | Event::Stopped(_) => None,
        });
        let said = self
            .link
            .iter()
            .chain(&self.problem)
            .map(|text| (*text).to_owned());
        offered.chain(received).chain(said).collect()
    }
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let mut sample = Sample {
        link: None,
        code: None,
        offered: Vec::new(),
        received: Vec::new(),
        problem: None,
    };
    match state {
        State::Waiting => return Some(sample),
        State::Failing => {
            let taken = StartError::Listen(io::ErrorKind::AddrInUse.into());
            sample.problem = Some(taken.text().get(lang));
            return Some(sample);
        }
        State::Full | State::Empty | State::Busy => {}
    }
    sample.link = Some(LINK);
    sample.code = Some(qr::encode(LINK.as_bytes(), Level::M).ok()?);
    let (offered, received): (Vec<String>, Vec<(String, u64)>) = match state {
        State::Full => (
            OFFERED
                .iter()
                .map(|file| file.get(lang).to_owned())
                .collect(),
            RECEIVED
                .iter()
                .map(|(file, size)| (file.get(lang).to_owned(), *size))
                .collect(),
        ),
        State::Busy => {
            let photo = LONG_PHOTO.get(lang);
            let offered = |number: usize| format!(r"Pictures\{photo}-{number:02}.png");
            let received = |number: u64| {
                let size_kb = BUSY_SIZE_KB + BUSY_SIZE_STEP_KB * number;
                (format!("{photo}-{number:02}.jpg"), size_kb)
            };
            (
                (1..=BUSY_OFFERED).map(offered).collect(),
                (1..=BUSY_RECEIVED).map(received).collect(),
            )
        }
        State::Empty | State::Waiting | State::Failing => (Vec::new(), Vec::new()),
    };
    sample.offered = offered.iter().filter_map(|file| offer(file)).collect();
    sample.received = receive(&received)?;
    Some(sample)
}

fn offer(file: &str) -> Option<Offered> {
    let path = Path::new(cast::HOME).join(file);
    let name = path.file_name()?.to_str()?.to_owned();
    Some(Offered { name, path })
}

/// Lets a phone send files through a real session, and gives what the
/// session reports about them.
fn receive(files: &[(String, u64)]) -> Option<Vec<Event>> {
    let mut session = Session::new(Limits::default());
    session.start(true, Duration::ZERO).ok()?;
    for ((name, size_kb), second) in files.iter().zip(1..) {
        let now = Duration::from_secs(second);
        let phone = session.open(now).ok()?;
        session.admitted(phone, now);
        session.transfer_started(phone, now);
        session.reserve(phone, size_kb * KB).ok()?;
        session.received(phone, name.clone(), now);
        session.close(phone);
    }
    Some(session.take_events())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sharing_shows_a_code_and_files_both_ways() {
        for lang in Lang::ALL {
            let sample = sample(State::Full, lang).unwrap();
            assert_eq!(sample.link, Some(LINK));
            assert!(sample.code.as_ref().unwrap().size() >= 21);
            assert_eq!(sample.offered.len(), OFFERED.len());
            assert!(sample.offered.iter().all(|file| file.path.is_absolute()));
            let first = Event::FileReceived {
                name: RECEIVED[0].0.get(lang).to_owned(),
                bytes: RECEIVED[0].1 * KB,
            };
            assert_eq!(sample.received[0], first);
            assert_eq!(sample.received.len(), RECEIVED.len());
        }
    }

    #[test]
    fn the_code_is_as_large_as_that_of_a_real_link() {
        let token = crate::phone::token::Token::from_random([0x5a; 16]);
        let real = format!("http://192.168.178.24:49731/{}/", token.as_str());
        let version = |link: &str| qr::encode(link.as_bytes(), Level::M).unwrap().version();
        assert_eq!(version(LINK), version(&real));
    }

    #[test]
    fn the_other_states_show_what_they_are_named_for() {
        let empty = sample(State::Empty, Lang::Nl).unwrap();
        assert!(empty.code.is_some() && empty.offered.is_empty() && empty.received.is_empty());
        let waiting = sample(State::Waiting, Lang::Nl).unwrap();
        assert!(waiting.link.is_none() && waiting.code.is_none() && waiting.problem.is_none());
        for lang in Lang::ALL {
            let failing = sample(State::Failing, lang).unwrap();
            assert!(failing.code.is_none());
            assert_eq!(
                failing.problem,
                Some(crate::strings::Text::PhoneStartFailed.get(lang))
            );
            let busy = sample(State::Busy, lang).unwrap();
            assert_eq!(busy.offered.len(), BUSY_OFFERED);
            assert_eq!(busy.received.len() as u64, BUSY_RECEIVED);
            assert!(busy.texts().iter().any(|text| text.chars().count() > 60));
        }
    }
}
