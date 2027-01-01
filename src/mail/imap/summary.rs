//! What a message is in the list: who sent it, about what, and when.

use std::fmt;

use super::parse::Token;
use crate::calendar::date::{Date, Span, Time, Timestamp};
use crate::mail::mime;
use crate::theme::mail::MAX_HEADER_CHARS;

#[derive(Clone, PartialEq, Eq)]
pub struct Summary {
    /// The number the server has for it. It never changes.
    pub uid: u32,
    pub unread: bool,
    /// The name of the sender, or the address when there is no name.
    pub from: String,
    pub address: String,
    pub subject: String,
    /// When the server got it.
    pub received: Timestamp,
    /// The name of the message all over the world, without its brackets.
    pub message_id: String,
}

/// Without a word of what was written, which is not for logs.
impl fmt::Debug for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Summary")
            .field("uid", &self.uid)
            .field("unread", &self.unread)
            .finish_non_exhaustive()
    }
}

/// The value behind `name` in the list of a `FETCH`.
pub(super) fn value<'a>(items: &'a [Token], name: &str) -> Option<&'a Token> {
    let pairs = items.chunks_exact(2);
    pairs
        .into_iter()
        .find(|pair| pair[0].is(name))
        .map(|pair| &pair[1])
}

pub(super) fn has_flag(flags: &Token, name: &str) -> bool {
    flags.list().iter().any(|flag| flag.is(name))
}

/// Reads one `FETCH` of the list. `None` for a message that is about to
/// be deleted, and for an answer that misses something.
pub(super) fn read(items: &[Token]) -> Option<Summary> {
    let flags = value(items, "FLAGS")?;
    if has_flag(flags, "\\Deleted") {
        return None;
    }
    let envelope = value(items, "ENVELOPE")?.list();
    let (from, address) = sender(envelope.get(2)?.list());
    let id = String::from_utf8_lossy(envelope.get(9)?.bytes()).into_owned();
    Some(Summary {
        uid: value(items, "UID")?.number()?,
        unread: !has_flag(flags, "\\Seen"),
        from,
        address,
        subject: mime::header_text(envelope.get(1)?.bytes(), MAX_HEADER_CHARS),
        received: moment(value(items, "INTERNALDATE")?.bytes())?,
        message_id: id.trim().trim_matches(['<', '>']).to_owned(),
    })
}

/// The name and the address of the first sender.
fn sender(addresses: &[Token]) -> (String, String) {
    let Some([name, _, mailbox, host]) = addresses.first().map(Token::list) else {
        return Default::default();
    };
    let text = |token: &Token| mime::header_text(token.bytes(), MAX_HEADER_CHARS);
    let address = match (text(mailbox), text(host)) {
        (mailbox, host) if host.is_empty() => mailbox,
        (mailbox, host) => format!("{mailbox}@{host}"),
    };
    let name = text(name);
    if name.is_empty() {
        (address.clone(), address)
    } else {
        (name, address)
    }
}

/// Reads `24-Sep-2025 14:32:00 +0200`. The day may start with a space.
fn moment(bytes: &[u8]) -> Option<Timestamp> {
    const MONTHS: &str = "janfebmaraprmayjunjulaugsepoctnovdec";
    let text = std::str::from_utf8(bytes).ok()?.trim();
    let mut words = text.split(' ');
    let mut date = words.next()?.split('-');
    let day = date.next()?.parse().ok()?;
    let month = date.next()?.to_ascii_lowercase();
    let at = MONTHS.find(&month).filter(|_| month.len() == 3)?;
    let year = date.next()?.parse().ok()?;
    let mut time = words.next()?.split(':').map(|part| part.parse::<u8>().ok());
    let time = Time::new(time.next()??, time.next()??, time.next()??.min(59))?;
    let zone: i64 = words.next()?.parse().ok()?;
    let local = Date::new(year, (at / 3) as u8 + 1, day)?.at(time);
    let ahead = Span::minutes(zone / 100 * 60 + zone % 100);
    Some(Timestamp::from_utc(local).plus(Span::seconds(-ahead.as_seconds())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_moment_a_message_came_is_read_in_its_own_zone() {
        let at = |text: &str| moment(text.as_bytes()).map(Timestamp::unix_seconds);
        assert_eq!(at("24-Sep-2025 14:32:00 +0200"), Some(1_758_717_120));
        assert_eq!(at(" 1-Jan-1970 00:00:00 +0000"), Some(0));
        assert_eq!(at("01-Jan-1970 00:00:00 -0130"), Some(5_400));
        for bad in [
            "",
            "24-Sep-2025",
            "24-Foo-2025 1:2:3 +0",
            "40-Sep-2025 14:32:00 +0200",
        ] {
            assert_eq!(at(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_sender_without_a_name_goes_by_the_address() {
        let text = |text: &str| Token::Text(text.as_bytes().to_vec());
        let nobody = vec![Token::List(vec![
            Token::Nil,
            Token::Nil,
            text("a"),
            text("b.nl"),
        ])];
        assert_eq!(sender(&nobody), ("a@b.nl".to_owned(), "a@b.nl".to_owned()));
        let named = vec![Token::List(vec![
            text("=?utf-8?q?Zo=C3=AB?="),
            Token::Nil,
            text("z"),
            text("b.nl"),
        ])];
        assert_eq!(sender(&named).0, "Zo\u{eb}");
        assert_eq!(sender(&[]), Default::default());
    }
}
