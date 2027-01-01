//! Mail: a morning of messages, one of them open with a link and a file,
//! and forty when there are many. Every text goes the way of a real one:
//! from the message as a server sends it.

use super::{Content, Moment, State, Words};
use crate::calendar::date::{Span, Timestamp};
use crate::mail::body::{self, Body, Piece};
use crate::mail::{Failure, MailKey, Summary};
use crate::pages::mail::{Listed, State as Standing};
use crate::strings::Lang;

pub const STATES: &[State] = &State::ALL;

/// How many messages there are when there are many.
pub const BUSY_MAIL: usize = 40;

struct Message {
    from: &'static str,
    subject: Words,
    minutes_ago: i64,
    unread: bool,
}

const fn message(from: &'static str, subject: Words, minutes_ago: i64, unread: bool) -> Message {
    Message {
        from,
        subject,
        minutes_ago,
        unread,
    }
}

const MORNING: &[Message] = &[
    message(
        "Priya",
        Words::new(
            "Vertalingen Zeewind staan klaar",
            "Zeewind translations are ready",
        ),
        24,
        true,
    ),
    message(
        "Sanne",
        Words::new(
            "Vrijdag samen naar Kompas kijken?",
            "Look at Kompas together on Friday?",
        ),
        94,
        true,
    ),
    message(
        "Daan",
        Words::new(
            "Re: kleuren voor de homepage",
            "Re: colours for the home page",
        ),
        171,
        false,
    ),
    message(
        "Bibliotheek",
        Words::new("Je boek ligt klaar", "Your book is ready"),
        1_120,
        false,
    ),
    message(
        "Mila",
        Words::new("Foto's van zondag", "Photos from Sunday"),
        2_760,
        false,
    ),
    message(
        "Jonas",
        Words::new("Zwemmen: nieuwe tijden", "Swimming: new times"),
        21_800,
        false,
    ),
];

/// The message that is open, as it was sent.
const LETTER: Words = Words::new(
    "<p>Hoi Robin,</p><p>De laatste teksten van Zeewind zijn vertaald. Ik heb de knoppen kort \
     gehouden, zodat ze ook op een klein scherm passen.</p><p>Je vindt alles \
     <a href=\"https://example.com/zeewind/teksten\">in de gedeelde map</a>. Kijk jij of de toon \
     klopt?</p><p>Groet,<br>Priya</p>",
    "<p>Hi Robin,</p><p>The last texts of Zeewind are translated. I kept the buttons short, so \
     they fit on a small screen too.</p><p>You will find everything \
     <a href=\"https://example.com/zeewind/texts\">in the shared folder</a>. Can you check \
     whether the tone is right?</p><p>Best,<br>Priya</p>",
);

pub struct Sample {
    pub messages: Vec<Listed>,
    pub open: Option<(MailKey, Option<Body>)>,
    pub state: Standing,
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let listed = self.messages.iter().flat_map(|one| {
            let summary = &one.summary;
            [&summary.from, &summary.address, &summary.subject].map(String::clone)
        });
        let body = self.open.iter().filter_map(|(_, body)| body.as_ref());
        let words = body.flat_map(|body| &body.pieces).map(|piece| match piece {
            Piece::Text(text) => text.clone(),
            Piece::Link { words, url } => format!("{words} {}", url.as_str()),
        });
        listed.chain(words).collect()
    }
}

fn listed(uid: u32, message: &Message, lang: Lang) -> Listed {
    let from = message.from.to_lowercase();
    Listed {
        key: MailKey { account: 1, uid },
        summary: Summary {
            uid,
            unread: message.unread,
            from: message.from.to_owned(),
            address: format!("{from}@example.com"),
            subject: message.subject.get(lang).to_owned(),
            received: ago(message.minutes_ago),
            message_id: format!("{uid}@example.com"),
        },
    }
}

fn ago(minutes: i64) -> Timestamp {
    Moment::NOW.plus(Span::minutes(-minutes))
}

/// The letter as the server sends it, with a file behind it.
pub fn letter(lang: Lang) -> String {
    let text = LETTER.get(lang);
    format!(
        "Content-Type: multipart/mixed; boundary=b\r\n\r\n\
         --b\r\nContent-Type: text/html; charset=utf-8\r\n\r\n{text}\r\n\
         --b\r\nContent-Type: application/pdf\r\n\
         Content-Disposition: attachment; filename=zeewind.pdf\r\n\r\n\r\n--b--\r\n"
    )
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let morning = || MORNING.iter().zip(1_u32..);
    let mut messages: Vec<Listed> = morning()
        .map(|(message, uid)| listed(uid, message, lang))
        .collect();
    let mut open = Some((messages[0].key, body::read(letter(lang).as_bytes(), false)));
    let mut standing = Standing::Ready;
    match state {
        State::Full => {}
        State::Empty => messages.clear(),
        State::Waiting => {
            messages.clear();
            standing = Standing::Coming;
        }
        State::Failing => {
            messages.clear();
            standing = Standing::Failed(Failure::Refused);
        }
        State::Busy => {
            messages = many(lang);
            let long = LETTER.get(lang).repeat(12);
            let long = format!("Content-Type: text/html; charset=utf-8\r\n\r\n{long}");
            open = Some((messages[0].key, body::read(long.as_bytes(), true)));
        }
    }
    Some(Sample {
        open: open
            .filter(|_| !messages.is_empty())
            .map(|(key, body)| (key, Some(body))),
        messages,
        state: standing,
    })
}

fn many(lang: Lang) -> Vec<Listed> {
    let all = MORNING.iter().cycle().zip(1_u32..).take(BUSY_MAIL);
    let long = |(message, uid): (&Message, u32)| {
        let mut one = listed(uid, message, lang);
        one.summary.from = format!("{} van der Meulen-Hoogendoorn", message.from);
        let subject = one.summary.subject.clone();
        one.summary.subject = format!("{subject}, {subject}, {subject}");
        one.summary.received = ago(i64::from(uid) * 131);
        one
    };
    all.map(long).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_open_message_has_its_text_a_link_and_a_file() {
        for lang in Lang::ALL {
            let sample = sample(State::Full, lang).unwrap();
            let (_, Some(body)) = sample.open.unwrap() else {
                panic!("nothing is open");
            };
            assert_eq!(body.files, ["zeewind.pdf"]);
            let links = body.pieces.iter();
            let links = links.filter(|piece| matches!(piece, Piece::Link { .. }));
            assert_eq!(links.count(), 1);
        }
    }

    #[test]
    fn many_messages_are_as_many_as_it_says() {
        let busy = sample(State::Busy, Lang::Nl).unwrap();
        assert_eq!(busy.messages.len(), BUSY_MAIL);
        assert!(busy.open.unwrap().1.unwrap().cut);
    }
}
