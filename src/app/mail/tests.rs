//! The app with a server in memory, from the password to the text.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::*;
use crate::mail::Failure;
use crate::mail::account::{Entered, Provider};
use crate::mail::body::Piece;
use crate::mail::port::fake::{FakeDial, FakeMail};
use crate::platform::protect::Plain;
use crate::storage::testing::TestDir;
use crate::theme::mail::RETRY_MS;

struct Rig {
    app: MailApp,
    server: FakeDial,
    wakes: Arc<AtomicUsize>,
    now: u64,
    dir: TestDir,
}

fn mail(uid: u32, hour: u32, seen: bool) -> FakeMail {
    FakeMail {
        uid,
        seen,
        from: "Priya".to_owned(),
        subject: format!("bericht {uid}"),
        received: format!("10-Nov-2026 {hour:02}:00:00 +0100"),
        text: format!("Content-Type: text/plain\r\n\r\ntekst {uid}"),
    }
}

fn entered(password: &str) -> Wish {
    Wish::Add(Box::new(Entered {
        provider: Provider::Gmail,
        address: "robin@gmail.com".to_owned(),
        server: String::new(),
        password: Plain::from(password.as_bytes().to_vec()),
    }))
}

impl Rig {
    fn new(label: &str) -> Self {
        let dir = TestDir::new(label);
        let server = FakeDial::default();
        for (uid, hour, seen) in [(1, 7, true), (2, 8, false), (3, 9, true)] {
            server.arrive(mail(uid, hour, seen));
        }
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&wakes);
        let wake = Arc::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        });
        let dial = Arc::new(server.clone());
        Self {
            app: MailApp::start(dir.data_dir(), dial, wake),
            server,
            wakes,
            now: 1_000,
            dir,
        }
    }

    /// With an account, and its page on screen.
    fn connected(label: &str) -> Self {
        let mut rig = Self::new(label);
        rig.app.wish(&entered("geheim"), rig.now).unwrap();
        rig.app.set_wanted(true, rig.now);
        rig.until(|app| app.messages.len() == 3);
        rig
    }

    /// Takes in what comes until it is so.
    fn until(&mut self, so: impl Fn(&MailApp) -> bool) {
        for _ in 0..500 {
            self.app.take_in(self.now);
            if so(&self.app) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("it never came to that");
    }

    fn uids(&self) -> Vec<u32> {
        self.app.messages.iter().map(|one| one.key.uid).collect()
    }

    fn key(&self, uid: u32) -> MailKey {
        let account = self.app.entries()[0].id;
        MailKey { account, uid }
    }
}

#[test]
fn without_an_account_there_is_no_page_and_no_connection() {
    let mut rig = Rig::new("mail-none");
    rig.app.set_wanted(true, rig.now);
    assert!(rig.app.model().is_none() && rig.app.due().is_none());
    assert!(rig.server.dialled().is_empty());
}

#[test]
fn an_account_is_listed_with_what_is_unread_first() {
    let rig = Rig::connected("mail-listed");
    assert_eq!(rig.server.dialled(), ["imap.gmail.com"]);
    assert_eq!(rig.uids(), [2, 3, 1]);
    let model = rig.app.model().unwrap();
    assert_eq!((model.unread(), model.state), (1, State::Ready));
    assert!(model.open.is_none() && model.has_web == model.open.is_some());
    assert!(rig.wakes.load(Ordering::SeqCst) > 0);
}

#[test]
fn a_message_is_read_without_marking_it_and_marked_when_asked() {
    let mut rig = Rig::connected("mail-read");
    let key = rig.key(2);
    rig.app.carry_out(MailEffect::Open(key), rig.now);
    assert!(matches!(
        rig.app.model().unwrap().open,
        Some((_, Opened::Coming))
    ));
    rig.until(|app| matches!(app.model().unwrap().open, Some((_, Opened::Text(_)))));
    let Some((_, Opened::Text(body))) = rig.app.model().unwrap().open else {
        panic!("no text");
    };
    assert!(body.pieces == [Piece::Text("tekst 2".to_owned())]);
    assert!(!rig.server.is_seen(2));

    rig.app.carry_out(MailEffect::Seen(key), rig.now);
    assert_eq!(rig.app.model().unwrap().unread(), 0);
    let server = rig.server.clone();
    rig.until(|_| server.is_seen(2));
    // It does not jump away under the pointer.
    assert_eq!(rig.uids(), [2, 3, 1]);
}

#[test]
fn nothing_but_reading_and_marking_is_ever_asked_of_the_server() {
    let mut rig = Rig::connected("mail-commands");
    let key = rig.key(2);
    rig.app.carry_out(MailEffect::Open(key), rig.now);
    rig.app.carry_out(MailEffect::Seen(key), rig.now);
    let server = rig.server.clone();
    rig.until(|_| server.is_seen(2));
    let known = [
        "CAPABILITY",
        "LOGIN",
        "SELECT",
        "FETCH",
        "UID FETCH",
        "UID STORE",
        "IDLE",
    ];
    for command in rig.server.commands() {
        assert!(known.contains(&command.as_str()), "{command}");
    }
}

#[test]
fn new_mail_comes_by_itself_and_goes_to_the_top() {
    let mut rig = Rig::connected("mail-new");
    let server = rig.server.clone();
    rig.until(|_| server.commands().iter().any(|command| command == "IDLE"));
    rig.server.arrive(mail(4, 10, false));
    rig.until(|app| app.messages.len() == 4);
    assert_eq!(rig.uids(), [4, 2, 3, 1]);
}

#[test]
fn a_wrong_password_is_said_and_not_tried_again() {
    let mut rig = Rig::new("mail-wrong");
    rig.app.set_wanted(true, rig.now);
    rig.app.wish(&entered("fout"), rig.now).unwrap();
    let refused = State::Failed(Failure::Refused);
    rig.until(|app| app.model().unwrap().state == refused);
    assert_eq!(rig.app.due(), None);
    rig.app.set_wanted(false, rig.now);
    rig.app.set_wanted(true, rig.now);
    assert_eq!(rig.server.dialled().len(), 1);
    // A new password for the same address is a new start.
    rig.app.wish(&entered("geheim"), rig.now).unwrap();
    rig.until(|app| app.messages.len() == 3);
    assert_eq!(rig.app.entries().len(), 1);
}

#[test]
fn a_broken_connection_is_tried_again_with_growing_pauses() {
    let mut rig = Rig::connected("mail-broken");
    rig.server.fail(Some(Failure::Unreachable));
    rig.server.hang_up();
    let failed = |app: &MailApp| app.model().unwrap().state == State::Failed(Failure::Unreachable);
    for pause in RETRY_MS {
        rig.until(failed);
        // What was there stays there to read.
        assert_eq!(rig.app.messages.len(), 3);
        let due = rig.app.due().unwrap();
        assert_eq!(due - rig.now, pause);
        assert!(!rig.app.tick(due - 1));
        rig.now = due;
        assert!(rig.app.tick(due));
    }
    rig.until(failed);
    rig.server.fail(None);
    rig.app.carry_out(MailEffect::Again, rig.now);
    rig.until(|app| app.model().unwrap().state == State::Ready);
}

#[test]
fn when_nobody_looks_the_connection_goes_a_minute_later() {
    let mut rig = Rig::connected("mail-rest");
    rig.app.set_wanted(false, rig.now);
    let due = rig.app.due().unwrap();
    assert_eq!(due, rig.now + LINGER_MS);
    rig.app.tick(due);
    assert_eq!(rig.app.due(), None);
    let server = rig.server.clone();
    rig.until(|_| server.open() == 0);
    assert_eq!(rig.app.entries()[0].standing, Standing::Resting);
}

#[test]
fn removing_an_account_removes_everything_of_it() {
    let mut rig = Rig::connected("mail-removed");
    let id = rig.app.entries()[0].id;
    rig.app.wish(&Wish::Remove(id), rig.now).unwrap();
    assert!(rig.app.model().is_none() && rig.app.messages.is_empty());
    let server = rig.server.clone();
    rig.until(|_| server.open() == 0);
    let file = rig.dir.path().join("data/mail/accounts.json");
    let kept = std::fs::read_to_string(file).unwrap();
    assert!(!kept.contains("robin") && !kept.contains("password"));
}

#[test]
fn no_message_is_ever_written_to_the_disk() {
    let mut rig = Rig::connected("mail-disk");
    rig.app.carry_out(MailEffect::Open(rig.key(2)), rig.now);
    rig.until(|app| matches!(app.model().unwrap().open, Some((_, Opened::Text(_)))));
    let folder = rig.dir.path().join("data");
    let names = |path| {
        std::fs::read_dir(path)
            .unwrap()
            .map(|entry| entry.unwrap().path())
    };
    let files: Vec<_> = names(folder.join("mail")).collect();
    assert_eq!(files, [folder.join("mail").join("accounts.json")]);
    assert_eq!(names(folder).count(), 1);
}

#[test]
fn the_web_button_leads_to_the_message_at_the_provider() {
    let mut rig = Rig::connected("mail-web");
    let asked = rig.app.carry_out(MailEffect::Web(rig.key(2)), rig.now);
    let Some(Effect::OpenLink(link)) = asked else {
        panic!("{asked:?}");
    };
    assert!(
        link.as_str()
            .starts_with("https://mail.google.com/mail/u/robin%40gmail.com/#search/")
    );
}
