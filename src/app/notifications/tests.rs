//! Notifications from end to end, with fakes: what Windows lists, the
//! frame, the click, the port that is asked and the frame after it.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use super::*;
use crate::appicons::Tile;
use crate::dev::offscreen::Offscreen;
use crate::notifications::inbox::fake::FakeInbox;
use crate::notifications::{Content, Notification};
use crate::opener::fake::{FakeOpener, Opened};
use crate::pages::PageId;
use crate::pages::scenes::World;
use crate::pages::scenes::bench::Bench;
use crate::strings::Lang;
use crate::ui::Id;

const PAGE: Id = Id::new("notifications");
const ALLOW: Id = PAGE.child("allow");
const OPEN: Id = PAGE.child("open");
const MUTE: Id = PAGE.child("mute");
const UNMUTE: Id = PAGE.child("unmute");
const CLEAR: Id = PAGE.child("clear");
const PRIVACY: Id = PAGE.child("privacy");

/// How long a test waits for a thread. Running out only ends a test that
/// hangs.
const WAIT: Duration = Duration::from_secs(10);

fn message(id: u64, app: &str) -> Notification {
    Notification {
        id,
        app_id: format!("sample.{app}"),
        app_name: app.to_owned(),
        title: Content::new("Titel"),
        body: Content::new("Tekst"),
        arrived_unix_ms: id,
    }
}

struct Scene {
    inbox: FakeInbox,
    opener: FakeOpener,
    app: NotificationsApp,
    woken: Receiver<()>,
}

impl Scene {
    fn new(access: Access) -> Self {
        let inbox = FakeInbox::new(access, true);
        inbox.put(Ok(vec![message(1, "Post"), message(2, "Chat")]));
        let (wake, woken) = mpsc::channel();
        let app = NotificationsApp::new(Arc::new(move || {
            let _ = wake.send(());
        }));
        Self {
            inbox,
            opener: FakeOpener::new(),
            app,
            woken,
        }
    }

    /// Takes news until `done` says it is all there.
    fn until(&mut self, done: impl Fn(&NotificationsApp) -> bool) {
        loop {
            self.app.take();
            if done(&self.app) {
                return;
            }
            self.woken.recv_timeout(WAIT).expect("news in time");
        }
    }

    /// Lends the models to the bench, as the run loop would, and draws.
    fn frame(&self, bench: &mut Bench<'_>) {
        bench.world.show_notifications(&self.app.state());
        bench.draw();
    }

    fn click(&mut self, bench: &mut Bench<'_>, id: Id) {
        let opener: Arc<dyn Opener> = Arc::new(self.opener.clone());
        for effect in bench.click(id) {
            assert!(self.app.effect(&effect, &self.inbox, &opener));
        }
        self.frame(bench);
    }

    /// The panel opens on the page, with the list read.
    fn open<'a>(&mut self, offscreen: &'a Offscreen) -> Bench<'a> {
        self.app.set_demand(&self.inbox, Demand::Shown);
        self.until(|app| !app.state().loading || app.state().problem.is_some());
        let world = World::quiet(Lang::Nl);
        let mut bench = Bench::open(offscreen, world, PageId::Notifications);
        self.frame(&mut bench);
        bench
    }
}

/// What one look at a list of `held` finds, with `access`.
fn looked(access: Access, held: &[u64]) -> bool {
    let mut scene = Scene::new(access);
    let list = held.iter().map(|&id| message(id, "Post")).collect();
    scene.inbox.put(Ok(list));
    scene.app.look(&scene.inbox);
    scene.woken.recv_timeout(WAIT).expect("an answer");
    scene.app.take();
    assert_eq!(scene.inbox.requests(), 0);
    // Only whether there is one is kept.
    assert_eq!(scene.app.state().center.count(), 0);
    scene.app.has_any()
}

#[test]
fn one_look_says_whether_there_is_anything_to_show() {
    assert!(looked(Access::Allowed, &[1]));
    assert!(!looked(Access::Allowed, &[]));
    assert!(!looked(Access::Denied, &[1]));
    assert!(!looked(Access::NotAsked, &[1]));
}

#[test]
fn a_muted_app_is_nothing_to_show() {
    let mut scene = Scene::new(Access::Allowed);
    scene.app.apply_settings(&Notifications {
        muted: MutedApps(vec![MutedApp {
            key: "sample.post".to_owned(),
            name: "Post".to_owned(),
        }]),
        ..Notifications::default()
    });
    scene.inbox.put(Ok(vec![message(1, "Post")]));
    scene.app.look(&scene.inbox);
    scene.woken.recv_timeout(WAIT).expect("an answer");
    scene.app.take();
    assert!(!scene.app.has_any());
}

#[test]
fn access_is_asked_for_only_on_the_click() {
    let offscreen = Offscreen::new().unwrap();
    let mut scene = Scene::new(Access::NotAsked);
    scene.inbox.answer_with(Access::Allowed);
    let mut bench = scene.open(&offscreen);
    assert_eq!(scene.inbox.requests(), 0);
    assert_eq!(bench.name(ALLOW), "Toegang geven");
    scene.click(&mut bench, ALLOW);
    assert_eq!(scene.inbox.requests(), 1);
    scene.until(|app| app.state().problem.is_none() && !app.state().loading);
    scene.frame(&mut bench);
    assert!(bench.has(OPEN) && !bench.has(ALLOW));
}

#[test]
fn an_app_is_opened_muted_brought_back_and_cleared() {
    let offscreen = Offscreen::new().unwrap();
    let mut scene = Scene::new(Access::Allowed);
    let mut bench = scene.open(&offscreen);

    scene.click(&mut bench, OPEN);
    scene.woken.recv_timeout(WAIT).expect("the app is opened");
    assert_eq!(
        scene.opener.opened(),
        [Opened::App("sample.Chat".to_owned())]
    );

    scene.click(&mut bench, MUTE);
    let muted = scene.app.settings().muted.0;
    assert_eq!(muted.len(), 1);
    assert_eq!(muted[0].name, "Chat");
    assert_eq!(scene.app.state().center.count(), 1);

    // Post is chosen now; the muted app is below it.
    scene.click(&mut bench, PAGE.child("muted").child(&muted[0].key));
    scene.click(&mut bench, UNMUTE);
    assert!(scene.app.settings().muted.0.is_empty());
    scene.until(|app| app.state().center.count() == 2);
    scene.frame(&mut bench);

    scene.click(&mut bench, CLEAR);
    assert_eq!(scene.app.state().center.count(), 1);
}

#[test]
fn hidden_content_is_not_kept_and_comes_back_on_request() {
    let offscreen = Offscreen::new().unwrap();
    let mut scene = Scene::new(Access::Allowed);
    let mut bench = scene.open(&offscreen);
    scene.click(&mut bench, PRIVACY);
    assert!(scene.app.settings().hide_content);
    assert!(!bench.has(PAGE.child("line").item(2)));
    scene.click(&mut bench, PRIVACY);
    let words = |app: &NotificationsApp| {
        let groups = app.state().center.groups();
        matches!(&groups[0].lines, crate::notifications::Lines::Shown(lines)
            if lines[0].body.as_str() == "Tekst")
    };
    scene.until(words);
}

#[test]
fn stored_choices_apply_and_a_lost_permission_drops_the_list() {
    let mut scene = Scene::new(Access::Allowed);
    let muted = MutedApp {
        key: "sample.post".to_owned(),
        name: "Post".to_owned(),
    };
    scene.app.apply_settings(&Notifications {
        hide_content: true,
        muted: MutedApps(vec![muted]),
    });
    scene.app.set_demand(&scene.inbox, Demand::Shown);
    scene.until(|app| !app.state().loading);
    assert_eq!(scene.app.state().center.count(), 1);
    assert!(scene.app.state().center.hides_content());

    scene.inbox.allow(Access::Denied);
    scene.inbox.report();
    scene.until(|app| app.state().problem.is_some());
    assert_eq!(scene.app.state().center.count(), 0);
}

#[test]
fn what_arrives_during_focus_is_held_until_it_ends() {
    let mut scene = Scene::new(Access::Allowed);
    scene.app.set_demand(&scene.inbox, Demand::Shown);
    scene.until(|app| !app.state().loading);
    scene.app.set_focus(Focus::On);
    scene
        .inbox
        .put(Ok(vec![message(1, "Post"), message(3, "Nieuw")]));
    scene.inbox.report();
    scene.until(|app| app.state().center.held_count() == 1);
    scene.app.set_focus(Focus::Off);
    assert_eq!(scene.app.state().center.held_count(), 0);
    let mut icons = AppIcons::new(crate::appicons::fake::FakeIcons::new().maker(), || {});
    scene.app.prepare(&mut icons, 1.0);
    assert!(
        scene
            .app
            .state()
            .tiles
            .iter()
            .all(|(_, tile)| matches!(tile, Tile::Generic))
    );
}
