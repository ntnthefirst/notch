//! The accounts while the app runs, against a server in memory.

use super::*;
use crate::accounts::testing::{PASSWORD, SERVER, Server, USER, ics, plain};
use crate::accounts::{Provider, Secret};
use crate::calendar::agenda::CalendarId;
use crate::calendar::sync::Failure;
use crate::net::FetchError;

struct Desk {
    calendars: Calendars,
    server: Server,
    woken: Receiver<()>,
    now: Timestamp,
    dir: Option<TestDir>,
}

impl Desk {
    fn on(dir: TestDir, server: Server) -> Self {
        let now = utc(2026, 3, 4, 8, 0);
        let (send, woken) = channel();
        let send = std::sync::Mutex::new(send);
        let parts = Parts {
            dir: dir.data_dir(),
            network: Arc::new(server.clone()),
            zones: Arc::new(zones()),
            zone: BRUSSELS.to_owned(),
            order: DateOrder::DayMonthYear,
            lang: Lang::Nl,
            notify: Arc::new(move || {
                let _ = send.lock().unwrap().send(());
            }),
        };
        let mut desk = Self {
            calendars: Calendars::start(parts, wall(now)).unwrap(),
            server,
            woken,
            now,
            dir: Some(dir),
        };
        desk.settle();
        desk
    }

    /// With an account, and the events of its one calendar.
    fn joined(label: &str, names: &[&str]) -> Self {
        let server = Server::default();
        for name in names {
            server.set(name, &ics(name, "Overleg"));
        }
        let mut desk = Self::on(TestDir::new(label), server);
        desk.join(PASSWORD).unwrap();
        desk
    }

    fn join(&mut self, password: &str) -> Result<(), crate::strings::Text> {
        let done = self.calendars.manage(AccountAct::Add {
            provider: Provider::Other,
            server: SERVER.to_owned(),
            user: USER.to_owned(),
            secret: Secret::new(password).unwrap(),
        });
        self.settle();
        done
    }

    fn manage(&mut self, act: AccountAct) {
        self.calendars.manage(act).unwrap();
        self.settle();
    }

    fn settle(&mut self) {
        loop {
            self.calendars.tick(wall(self.now), true, false);
            let accounts = self.calendars.accounts();
            let busy = accounts.iter().any(|one| one.state == AccountState::Busy);
            let waits = !self.calendars.is_loaded || self.calendars.asked.is_some();
            if !busy && !waits && self.calendars.joining() != JoinState::Busy {
                return;
            }
            self.woken.recv_timeout(PATIENCE).unwrap();
        }
    }

    fn take(&mut self, effect: CalendarEffect) {
        self.calendars.take(effect, wall(self.now));
        self.settle();
    }

    /// Lets the time go by in which a deletion can be undone.
    fn pass(&mut self) {
        self.now = self.now.plus(Span::seconds(11));
        self.settle();
    }

    /// The calendar new events go to from now on.
    fn aim(&mut self) -> u32 {
        let target = self.calendars.accounts()[0].calendars[0].calendar;
        self.manage(AccountAct::Target(target));
        target.unwrap()
    }

    fn titles(&self) -> Vec<(CalendarId, String)> {
        let sources = self.calendars.store.sources();
        let all = sources.iter().flat_map(|source| {
            let events = source.events.iter();
            events.map(|event| (source.calendar, event.summary.clone()))
        });
        all.collect()
    }

    fn uid(&self, title: &str) -> Uid {
        let lent = self.calendars.lend();
        let planner = lent.planner().unwrap();
        let mut entries = planner.agenda.entries().iter();
        Uid::of(entries.find(|entry| entry.event.summary == title).unwrap())
    }

    /// Whether the page offers to change an event.
    fn can_change(&self, title: &str) -> bool {
        let lent = self.calendars.lend();
        let planner = lent.planner().unwrap();
        let mut entries = planner.agenda.entries().iter();
        let entry = entries.find(|entry| entry.event.summary == title);
        planner.may_change(entry.unwrap())
    }

    fn draft(title: &str) -> Box<Draft> {
        let time = ics("x", title);
        let event = crate::accounts::shelf::events(&time).remove(0);
        Box::new(Draft::of(&event))
    }

    /// Closes the app and starts it again on the same files.
    fn again(mut self) -> Self {
        self.calendars.finish();
        Self::on(self.dir.take().unwrap(), self.server.clone())
    }

    fn notice(&self) -> Option<String> {
        match self.calendars.notice() {
            Some(Notice::Trouble(words)) => Some(words.to_owned()),
            _ => None,
        }
    }
}

use crate::calendar::store::Draft;

#[test]
fn an_account_shows_its_calendars_and_comes_back() {
    let desk = Desk::joined("account-add", &["a", "b"]);
    assert_eq!(desk.calendars.joining(), JoinState::Idle);
    let accounts = desk.calendars.accounts();
    assert_eq!(accounts.len(), 1);
    assert!(matches!(accounts[0].state, AccountState::Fresh(Some(_))));
    assert_eq!(accounts[0].calendars.len(), 2);
    assert_eq!(desk.titles().len(), 2);
    // They are no calendars with a link.
    assert!(desk.calendars.listed().is_empty());

    desk.server.force("PROPFIND", Err(FetchError::Unreachable));
    let desk = desk.again();
    assert_eq!(desk.titles().len(), 2);
    let state = &desk.calendars.accounts()[0].state;
    assert_eq!(*state, AccountState::Failed(Failure::Offline));
}

#[test]
fn a_refused_account_is_not_kept() {
    let mut desk = Desk::on(TestDir::new("account-refused"), Server::default());
    desk.join("verkeerd").unwrap();
    assert_eq!(desk.calendars.joining(), JoinState::Failed(Failure::SignIn));
    assert!(desk.calendars.accounts().is_empty());
    desk.manage(AccountAct::Cancel);
    assert_eq!(desk.calendars.joining(), JoinState::Idle);
    desk.join(PASSWORD).unwrap();
    assert_eq!(desk.join(PASSWORD), Err(crate::strings::Text::AccountTwice));
}

#[test]
fn a_new_event_goes_where_the_user_wants() {
    let mut desk = Desk::joined("account-new", &[]);
    desk.take(CalendarEffect::Add(Desk::draft("Thuis")));
    assert!(desk.server.names().is_empty());
    let target = desk.aim();
    desk.take(CalendarEffect::Add(Desk::draft("Tandarts")));
    assert_eq!(desk.server.names().len(), 1);
    let online = CalendarId::Subscribed(target);
    assert!(desk.titles().contains(&(online, "Tandarts".to_owned())));

    let uid = desk.uid("Tandarts");
    desk.take(CalendarEffect::Change(uid, Desk::draft("Kapper")));
    let name = desk.server.names().remove(0);
    let there = desk.server.get(&name).unwrap();
    assert!(there.contains("SUMMARY:Kapper") && there.contains("UID:notch-"));
    let uid = desk.uid("Kapper");
    let warn = Reminder::before_start(Span::minutes(10));
    desk.take(CalendarEffect::Remind(uid, Some(warn)));
    assert!(desk.server.get(&name).unwrap().contains("TRIGGER:-PT10M"));
}

#[test]
fn a_change_made_offline_is_sent_after_a_restart() {
    let mut desk = Desk::joined("account-offline", &["a"]);
    desk.server.force("PUT", Err(FetchError::Unreachable));
    let uid = desk.uid("Overleg");
    desk.take(CalendarEffect::Change(uid, Desk::draft("Verplaatst")));
    assert!(desk.server.get("a").unwrap().contains("Overleg"));
    let desk = desk.again();
    let there = desk.server.get("a").unwrap();
    assert!(there.contains("SUMMARY:Verplaatst") && there.contains("X-KEEP:ja"));
}

#[test]
fn a_deletion_waits_until_it_cannot_be_undone() {
    let mut desk = Desk::joined("account-delete", &["a"]);
    assert!(desk.can_change("Overleg"));
    let uid = desk.uid("Overleg");
    desk.take(CalendarEffect::Delete(uid.clone()));
    desk.calendars.sync_now();
    desk.settle();
    assert!(desk.titles().is_empty());
    assert_eq!(desk.server.names().len(), 1);
    desk.take(CalendarEffect::Undo);
    desk.pass();
    assert_eq!((desk.titles().len(), desk.server.names().len()), (1, 1));

    desk.take(CalendarEffect::Delete(uid));
    desk.pass();
    assert!(desk.titles().is_empty() && desk.server.names().is_empty());
}

#[test]
fn what_lost_from_the_server_stays_as_an_event_of_the_user() {
    let mut desk = Desk::joined("account-clash", &["a"]);
    desk.server.set("a", &ics("a", "Van een ander"));
    let uid = desk.uid("Overleg");
    desk.take(CalendarEffect::Change(uid, Desk::draft("Van mij")));
    let titles = desk.titles();
    assert!(titles.contains(&(CalendarId::Own, "Van mij".to_owned())));
    assert!(titles.iter().any(|(_, title)| title == "Van een ander"));
    assert!(desk.server.get("a").unwrap().contains("Van een ander"));
    assert!(desk.notice().is_some());
    let own = &desk.calendars.store.own_events()[0];
    assert!(own.description.contains("Jouw versie"));
    assert_eq!(desk.again().titles().len(), 2);
}

#[test]
fn an_event_that_repeats_is_left_alone() {
    let desk = Desk::joined("account-repeat", &[]);
    let data = ics("a", "Wekelijks").replace("X-KEEP:ja", "RRULE:FREQ=WEEKLY");
    desk.server.set("a", &data);
    let mut desk = desk.again();
    let uid = desk.uid("Wekelijks");
    assert!(!desk.can_change("Wekelijks"));
    desk.take(CalendarEffect::Delete(uid));
    assert!(desk.notice().is_some());
    desk.pass();
    assert_eq!(desk.server.get("a"), Some(data));
}

#[test]
fn a_wrong_password_is_not_tried_again_by_itself() {
    let mut desk = Desk::joined("account-password", &["a"]);
    desk.server.force("PROPFIND", Ok(plain(401)));
    desk.calendars.sync_now();
    desk.settle();
    let state = desk.calendars.accounts().remove(0).state;
    assert_eq!(state, AccountState::Failed(Failure::SignIn));
    desk.server.asked();
    desk.now = desk.now.plus(Span::hours(12));
    desk.settle();
    assert!(desk.server.asked().is_empty());
    desk.manage(AccountAct::Renew(1, Secret::new(PASSWORD).unwrap()));
    let state = desk.calendars.accounts().remove(0).state;
    assert!(matches!(state, AccountState::Fresh(Some(_))));
}

#[test]
fn off_and_away_touch_nothing_on_the_server() {
    let mut desk = Desk::joined("account-off", &["a"]);
    let key = desk.calendars.accounts()[0].calendars[0].key;
    // What was not sent yet stays with the user.
    desk.server.force("PUT", Ok(plain(503)));
    let uid = desk.uid("Overleg");
    desk.take(CalendarEffect::Change(uid, Desk::draft("Van mij")));
    desk.manage(AccountAct::Switch(key, false));
    assert_eq!(desk.titles(), [(CalendarId::Own, "Van mij".to_owned())]);
    desk.manage(AccountAct::Switch(key, true));
    assert_eq!(desk.titles().len(), 2);
    desk.aim();
    desk.manage(AccountAct::Remove(1));
    assert!(desk.calendars.accounts().is_empty());
    assert_eq!(desk.titles().len(), 1);
    assert_eq!(desk.server.names(), ["a"]);
    desk.take(CalendarEffect::Add(Desk::draft("Nieuw")));
    let desk = desk.again();
    assert!(desk.calendars.accounts().is_empty());
    assert_eq!(desk.titles().len(), 2);
}

#[test]
fn a_todo_stays_here_when_new_events_go_to_an_account() {
    let mut desk = Desk::joined("account-todo", &[]);
    let target = desk.aim();
    let mut todo = Desk::draft("Kaas kopen");
    todo.task = Some(crate::calendar::event::Task::Open);
    desk.take(CalendarEffect::Add(todo));
    desk.take(CalendarEffect::Add(Desk::draft("Overleg")));
    let titles = desk.titles();
    assert!(titles.contains(&(CalendarId::Own, "Kaas kopen".to_owned())));
    assert!(titles.contains(&(CalendarId::Subscribed(target), "Overleg".to_owned())));
}

#[test]
fn the_sync_button_knows_when_an_account_was_fetched() {
    let desk = Desk::joined("account-fetched", &["a"]);
    let lent = desk.calendars.lend();
    let sync = lent.planner().unwrap().sync;
    assert!(!sync.busy);
    assert!(sync.updated.is_some());
}
