use super::command::quote;
use super::*;
use crate::mail::mime;

fn login(users: &[&str], credential: Credential) -> Login {
    Login {
        users: users.iter().map(|user| (*user).to_owned()).collect(),
        credential,
    }
}

fn password() -> Credential {
    Credential::Password(Plain::from(b"ge\"heim".to_vec()))
}

/// A talk with a server that is played by the test.
struct Talk {
    session: Session,
    now: u64,
}

impl Talk {
    fn new(login: Login) -> Self {
        Self {
            session: Session::new(login, 0),
            now: 0,
        }
    }

    /// Everything that was sent since the last time.
    fn sent(&mut self) -> String {
        let sent = self.session.outgoing();
        sent.map_or(String::new(), |bytes| {
            String::from_utf8_lossy(&bytes).into_owned()
        })
    }

    /// The server says these lines.
    fn says(&mut self, lines: &str) -> Result<Vec<News>, Failure> {
        let bytes = lines.replace('\n', "\r\n");
        self.session.take(bytes.as_bytes(), self.now)
    }

    /// Up to and with the inbox, which holds two messages.
    fn signed_in(idle: bool) -> Self {
        let mut talk = Self::new(login(&["jan"], password()));
        talk.says("* OK hallo\n").unwrap();
        assert_eq!(talk.sent(), "N1 CAPABILITY\r\n");
        talk.says("* CAPABILITY IMAP4rev1\nN1 OK\n").unwrap();
        assert_eq!(talk.sent(), "N2 LOGIN \"jan\" \"ge\\\"heim\"\r\n");
        talk.says("N2 OK [CAPABILITY IMAP4rev1] in\n").unwrap();
        assert_eq!(talk.sent(), "N3 CAPABILITY\r\n");
        let can = if idle { " IDLE" } else { "" };
        talk.says(&format!("* CAPABILITY IMAP4rev1{can}\nN3 OK\n"))
            .unwrap();
        assert_eq!(talk.sent(), "N4 SELECT INBOX\r\n");
        talk.says(
            "* 2 EXISTS\n* 0 RECENT\n* FLAGS (\\Seen)\n* OK [UIDNEXT 9] x\nN4 OK [READ-WRITE] ok\n",
        )
        .unwrap();
        assert_eq!(
            talk.sent(),
            "N5 FETCH 1:2 (UID FLAGS INTERNALDATE ENVELOPE)\r\n"
        );
        let news = talk
            .says(&format!(
                "{}{}N5 OK\n",
                fetch(1, 7, "\\Seen"),
                fetch(2, 8, "")
            ))
            .unwrap();
        let [News::Listed(listed)] = &news[..] else {
            panic!("no list");
        };
        assert_eq!(listed.iter().map(|one| one.uid).collect::<Vec<_>>(), [7, 8]);
        assert_eq!((listed[0].unread, listed[1].unread), (false, true));
        talk
    }

    /// As above, and waiting for new mail.
    fn waiting() -> Self {
        let mut talk = Self::signed_in(true);
        assert_eq!(talk.sent(), "N6 IDLE\r\n");
        talk.says("+ idling\n").unwrap();
        assert_eq!(talk.sent(), "");
        talk
    }
}

fn fetch(number: u32, uid: u32, flags: &str) -> String {
    format!(
        "* {number} FETCH (FLAGS ({flags}) UID {uid} INTERNALDATE \"24-Sep-2025 14:32:00 +0200\" \
         ENVELOPE (\"x\" \"=?utf-8?q?caf=C3=A9?=\" ((\"Zo\" NIL \"zo\" \"example.com\")) NIL NIL NIL NIL NIL NIL \"<a{uid}@x>\"))\n"
    )
}

#[test]
fn a_session_signs_in_lists_the_inbox_and_forgets_the_password() {
    let talk = Talk::signed_in(true);
    assert!(talk.session.login.is_none());
}

#[test]
fn a_message_in_the_list_says_who_what_and_when() {
    let mut talk = Talk::waiting();
    talk.says("* 3 EXISTS\n").unwrap();
    assert_eq!(talk.sent(), "DONE\r\n");
    talk.says("N6 OK\n").unwrap();
    assert_eq!(
        talk.sent(),
        "N7 FETCH 1:3 (UID FLAGS INTERNALDATE ENVELOPE)\r\n"
    );
    let gone = fetch(2, 8, "\\Deleted");
    let news = talk
        .says(&format!("{gone}{}N7 OK\n", fetch(3, 9, "")))
        .unwrap();
    let [News::Listed(listed)] = &news[..] else {
        panic!("no list");
    };
    let [only] = &listed[..] else {
        panic!("{}", listed.len());
    };
    assert_eq!(
        (only.from.as_str(), only.address.as_str()),
        ("Zo", "zo@example.com")
    );
    assert_eq!(
        (only.subject.as_str(), only.message_id.as_str()),
        ("caf\u{e9}", "a9@x")
    );
    assert!(!format!("{only:?}").contains("example"));
}

#[test]
fn a_password_goes_after_the_command_when_the_server_likes_that() {
    let mut talk = Talk::new(login(&["jan"], password()));
    talk.says("* OK\n").unwrap();
    talk.sent();
    talk.says("* CAPABILITY IMAP4rev1 AUTH=PLAIN\nN1 OK\n")
        .unwrap();
    assert_eq!(talk.sent(), "N2 AUTHENTICATE PLAIN\r\n");
    talk.says("+ \n").unwrap();
    let proof = mime::to_base64(b"\0jan\0ge\"heim");
    assert_eq!(
        talk.sent(),
        format!("{}\r\n", String::from_utf8(proof).unwrap())
    );
    talk.says("N2 OK\n").unwrap();
    assert!(talk.session.login.is_none());
}

#[test]
fn a_token_of_a_sign_in_goes_the_way_providers_ask_for_it() {
    let token = Credential::Bearer(Plain::from(b"abc".to_vec()));
    let mut talk = Talk::new(login(&["jan@x"], token));
    talk.says("* OK\n* CAPABILITY AUTH=XOAUTH2\nN1 OK\n")
        .unwrap();
    assert_eq!(talk.sent(), "N1 CAPABILITY\r\nN2 AUTHENTICATE XOAUTH2\r\n");
    talk.says("+ \n").unwrap();
    let proof = mime::to_base64(b"user=jan@x\x01auth=Bearer abc\x01\x01");
    assert_eq!(
        talk.sent(),
        format!("{}\r\n", String::from_utf8(proof).unwrap())
    );
    // It explains why not, and then waits for an empty line.
    talk.says("+ eyJz\n").unwrap();
    assert_eq!(talk.sent(), "\r\n");
    assert!(matches!(talk.says("N2 NO\n"), Err(Failure::Refused)));
}

#[test]
fn the_next_name_is_tried_before_giving_up() {
    let mut talk = Talk::new(login(&["jan", "jan@x"], password()));
    talk.says("* OK\nN1 OK\n").unwrap();
    talk.sent();
    talk.says("N2 NO [AUTHENTICATIONFAILED] nee\n").unwrap();
    assert_eq!(talk.sent(), "N3 LOGIN \"jan@x\" \"ge\\\"heim\"\r\n");
    assert!(matches!(talk.says("N3 NO nee\n"), Err(Failure::Refused)));
    assert!(talk.session.login.is_none());
}

#[test]
fn a_server_without_time_is_no_wrong_password() {
    let mut talk = Talk::new(login(&["jan", "jan@x"], password()));
    talk.says("* OK\nN1 OK\n").unwrap();
    assert!(matches!(
        talk.says("N2 NO [UNAVAILABLE] later\n"),
        Err(Failure::Busy)
    ));
    let mut talk = Talk::new(login(&["jan"], password()));
    assert!(matches!(talk.says("* BYE\n"), Err(Failure::Unreachable)));
    assert!(Failure::Busy.can_pass() && !Failure::Refused.can_pass());
}

#[test]
fn what_is_asked_goes_before_the_waiting() {
    let mut talk = Talk::waiting();
    talk.session.ask(Ask::Read(8), 0);
    talk.session.ask(Ask::Read(8), 0);
    // One that is not in the list is never asked for.
    talk.session.ask(Ask::Seen(99), 0);
    assert_eq!(talk.sent(), "DONE\r\n");
    talk.says("N6 OK\n").unwrap();
    let size = BODY_BYTES;
    assert_eq!(
        talk.sent(),
        format!("N7 UID FETCH 8 (UID BODY.PEEK[]<0.{size}>)\r\n")
    );
    let news = talk.says("* 2 FETCH (UID 8 BODY[]<0> {4}\nhoi\n)\nN7 OK\n");
    // The literal counts a line break as the two bytes it is.
    let news = news.unwrap();
    let [News::Message(8, Some((text, cut)))] = &news[..] else {
        panic!("no message");
    };
    assert_eq!((&text[..], *cut), (&b"hoi\r"[..], false));
}

#[test]
fn a_message_that_is_gone_says_so() {
    let mut talk = Talk::waiting();
    talk.session.ask(Ask::Read(8), 0);
    talk.says("N6 OK\n").unwrap();
    let news = talk.says("N7 OK nothing\n").unwrap();
    assert!(matches!(news[..], [News::Message(8, None)]));
}

#[test]
fn marking_as_read_changes_that_and_nothing_else() {
    let mut talk = Talk::waiting();
    talk.session.ask(Ask::Seen(8), 0);
    talk.says("N6 OK\n").unwrap();
    assert_eq!(
        talk.sent(),
        "DONE\r\nN7 UID STORE 8 +FLAGS.SILENT (\\Seen)\r\n"
    );
    let news = talk
        .says("* 2 FETCH (UID 8 FLAGS (\\Seen))\nN7 OK\n")
        .unwrap();
    assert!(matches!(news[..], [News::Seen(8)]));
    assert_eq!(talk.sent(), "N8 IDLE\r\n");
}

#[test]
fn the_waiting_is_renewed_in_time_and_silence_is_noticed() {
    let mut talk = Talk::waiting();
    assert_eq!(talk.session.due(), RENEW_MS);
    talk.now = RENEW_MS;
    talk.session.expired(talk.now).unwrap();
    assert_eq!(talk.sent(), "DONE\r\n");
    assert_eq!(talk.session.due(), RENEW_MS + ANSWER_MS);
    assert_eq!(
        talk.session.expired(talk.session.due()),
        Err(Failure::Unreachable)
    );
    talk.says("N6 OK\n").unwrap();
    assert_eq!(talk.sent(), "N7 IDLE\r\n");
}

#[test]
fn without_idle_it_looks_now_and_then() {
    let mut talk = Talk::signed_in(false);
    assert_eq!(talk.sent(), "");
    assert_eq!(talk.session.due(), POLL_MS);
    talk.now = POLL_MS;
    talk.session.expired(talk.now).unwrap();
    assert_eq!(talk.sent(), "N6 NOOP\r\n");
    talk.says("* 1 EXPUNGE\nN6 OK\n").unwrap();
    assert_eq!(
        talk.sent(),
        "N7 FETCH 1:1 (UID FLAGS INTERNALDATE ENVELOPE)\r\n"
    );
}

#[test]
fn an_empty_inbox_is_listed_without_naming_a_message() {
    let mut talk = Talk::signed_in(false);
    talk.says("* 0 EXISTS\n").unwrap();
    talk.session.expired(POLL_MS).unwrap();
    talk.sent();
    talk.says("N6 OK\n").unwrap();
    assert_eq!(talk.sent(), "N7 NOOP\r\n");
    let news = talk.says("N7 OK\n").unwrap();
    assert!(matches!(&news[..], [News::Listed(none)] if none.is_empty()));
}

#[test]
fn a_server_that_talks_nonsense_or_to_someone_else_is_left() {
    let mut talk = Talk::signed_in(true);
    assert!(matches!(talk.says("N99 OK\n"), Err(Failure::Odd)));
    let mut talk = Talk::signed_in(true);
    assert!(matches!(talk.says("* 1 FETCH (((\n"), Err(Failure::Odd)));
    let mut talk = Talk::waiting();
    assert!(matches!(
        talk.says("* BYE logging out\n"),
        Err(Failure::Unreachable)
    ));
}

#[test]
fn only_as_many_messages_as_fit_are_kept() {
    let mut talk = Talk::waiting();
    talk.says("* 999 EXISTS\nN6 OK\n").unwrap();
    assert!(
        talk.sent()
            .ends_with("N7 FETCH 950:999 (UID FLAGS INTERNALDATE ENVELOPE)\r\n")
    );
    let many: String = (0..200)
        .map(|number| fetch(number, number + 1, ""))
        .collect();
    let news = talk.says(&format!("{many}N7 OK\n")).unwrap();
    assert!(matches!(&news[..], [News::Listed(listed)] if listed.len() == LISTED as usize));
}

#[test]
fn what_is_quoted_cannot_start_a_line_of_its_own() {
    let mut out = Vec::new();
    quote(b"a\r\nN9 DELETE \"INBOX\"\\", &mut out);
    assert_eq!(out, b"\"aN9 DELETE \\\"INBOX\\\"\\\\\"");
}
