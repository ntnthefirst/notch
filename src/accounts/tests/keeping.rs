//! The accounts on disk, and the thread.

use std::fs;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;

use crate::accounts::provider::Provider;
use crate::accounts::saved::{self, Account, Accounts, Linked};
use crate::accounts::secret::Secret;
use crate::accounts::shelf::Shelf;
use crate::accounts::testing::{PASSWORD, SERVER, Server, USER, WORK, ics, password, url};
use crate::accounts::worker::{Copy, Job, Worker, carry_out};
use crate::calendar::sync::Failure;
use crate::calendar::testing::date;
use crate::storage::Note;
use crate::storage::testing::TestDir;

fn linked(name: &str, calendar: Option<u32>, writable: bool) -> Linked {
    Linked {
        url: format!("https://cal.example.com/dav/c/sam/{name}/"),
        name: name.to_owned(),
        colour: 3,
        writable,
        calendar,
    }
}

fn accounts() -> Accounts {
    Accounts {
        all: vec![Account {
            id: 1,
            provider: Provider::Nextcloud,
            server: SERVER.to_owned(),
            user: USER.to_owned(),
            secret: Secret::new(PASSWORD),
            calendars: vec![
                linked("werk", Some(4), true),
                linked("gedeeld", None, false),
            ],
        }],
        target: Some(4),
    }
}

#[test]
fn accounts_come_back_and_the_password_is_not_in_the_file() {
    let temp = TestDir::new("accounts");
    let dir = temp.data_dir();
    saved::save(&dir, &accounts()).unwrap();
    let text = fs::read_to_string(dir.path("calendar/accounts.json").unwrap()).unwrap();
    assert!(!text.contains(PASSWORD));
    assert_eq!(saved::load(&dir), (accounts(), None));
    assert!(!format!("{:?}", accounts()).contains(USER));
}

#[test]
fn a_password_of_another_pc_is_asked_again_and_the_account_stays() {
    let temp = TestDir::new("accounts");
    let dir = temp.data_dir();
    let text = r#"{"version":1,"target":9,"accounts":[
        {"id":2,"provider":"icloud","server":"x","user":"u","secret":"00ff","calendars":[]},
        {"id":2,"provider":"icloud","server":"x","user":"dubbel","calendars":[]},
        {"id":3,"provider":"onbekend","server":"x","user":"u","calendars":[]},
        7]}"#;
    dir.write("calendar/accounts.json", text.as_bytes())
        .unwrap();
    let (accounts, note) = saved::load(&dir);
    assert!(note.is_none());
    assert_eq!(accounts.all.len(), 1);
    assert_eq!(accounts.all[0].secret, None);
    assert_eq!(accounts.target, None);
}

#[test]
fn a_damaged_file_is_set_aside() {
    let temp = TestDir::new("accounts");
    let dir = temp.data_dir();
    dir.write("calendar/accounts.json", b"{").unwrap();
    dir.write("calendar/account-4.json", b"{}").unwrap();
    assert!(matches!(saved::load(&dir).1, Some(Note::Damaged { .. })));
    let (shelf, note) = saved::load_shelf(&dir, 4);
    assert!(matches!(note, Some(Note::Damaged { .. })));
    assert!(shelf.items.is_empty());
}

#[test]
fn a_calendar_comes_back_with_the_changes_that_wait() {
    let temp = TestDir::new("accounts");
    let dir = temp.data_dir();
    let server = Server::default();
    server.set("a", &ics("a", "Oud"));
    server.set("b", &ics("b", "Oud"));
    let mut shelf = Shelf::default();
    let done = carry_out(&server, job(&shelf));
    let (_, mut calendars) = (done.listed.unwrap(), done.calendars);
    let (calendar, done) = calendars.remove(0);
    assert_eq!(calendar, 4);
    shelf.mark = done.mark.unwrap();
    shelf.apply(done.changes);
    shelf.put(&format!("{WORK}a"), "a", ics("a", "Nieuw \u{20ac}"));
    shelf.delete(&format!("{WORK}b"));
    saved::save_shelf(&dir, 4, &shelf).unwrap();

    let (back, note) = saved::load_shelf(&dir, 4);
    assert!(note.is_none());
    assert_eq!(back.mark, shelf.mark);
    assert_eq!(back.unsent(), shelf.unsent());
    assert_eq!(back.items.len(), 2);
    let acts = |shelf: &Shelf| {
        let pending = shelf.items.values().filter_map(|item| item.pending.clone());
        pending.map(|pending| pending.act).collect::<Vec<_>>()
    };
    assert!(acts(&back) == acts(&shelf));
    saved::forget_shelf(&dir, 4).unwrap();
    saved::forget_shelf(&dir, 4).unwrap();
    assert!(saved::load_shelf(&dir, 4).0.items.is_empty());
}

fn job(shelf: &Shelf) -> Job {
    let copy = |calendar: u32, name: &str| Copy {
        calendar,
        url: format!("https://cal.example.com/dav/c/sam/{name}/"),
        shelf: Arc::new(shelf.clone()),
    };
    Job {
        account: 1,
        ticket: 7,
        provider: Provider::Other,
        server: url(SERVER),
        user: USER.to_owned(),
        credential: password(PASSWORD),
        home: None,
        calendars: vec![copy(4, "werk"), copy(5, "weg")],
        today: date(2026, 3, 1),
        held: None,
    }
}

#[test]
fn a_calendar_that_is_gone_does_not_stop_the_others() {
    let server = Server::default();
    server.set("a", &ics("a", "Overleg"));
    let done = carry_out(&server, job(&Shelf::default()));
    let (home, seen) = done.listed.unwrap();
    assert_eq!(seen.len(), 2);
    assert_eq!(done.calendars[0].1.failure, None);
    assert_eq!(done.calendars[1].1.failure, Some(Failure::Gone));

    // With the home known, one request less on the way to it.
    server.asked();
    let mut again = job(&Shelf::default());
    again.home = Some(home);
    carry_out(&server, again);
    assert_eq!(server.asked().len(), 3);

    let mut moved = job(&Shelf::default());
    moved.home = Some(url("https://cal.example.com/oud/"));
    assert!(carry_out(&server, moved).listed.is_ok());
}

#[test]
fn the_thread_does_its_jobs_and_says_so() {
    let server = Server::default();
    let (woken, wakes) = channel();
    let notify = Arc::new(move || {
        let _ = woken.send(());
    });
    let worker = Worker::start(Arc::new(server), notify).unwrap();
    assert!(worker.send(job(&Shelf::default())));
    wakes.recv_timeout(Duration::from_secs(60)).unwrap();
    let done = worker.take();
    assert_eq!((done[0].account, done[0].ticket), (1, 7));
}
