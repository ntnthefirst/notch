//! The whole way through the tray, with fakes at the edges: what the user
//! does, what the page asks, what the app does with it, and what the next
//! frame shows.

mod convert;
mod document;
mod phone;
mod shelf;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::*;
use crate::children::fake::FakeChildren;
use crate::convert::plan::Target;
use crate::convert::zip::testing;
use crate::dev::offscreen::Offscreen;
use crate::geometry::Rect;
use crate::opener::fake::FakeOpener;
use crate::pages::scenes::World;
use crate::pages::scenes::bench::PANEL;
use crate::pages::{Effect, Host, Input, PageId};
use crate::phone::sharing::fake::FakeSharing;
use crate::platform::bitmap::Pixels;
use crate::platform::thumbnails::Thumbnails;
use crate::render::Canvas;
use crate::smart::document::Program;
use crate::smart::document::fake::FakeDocument;
use crate::storage::testing::TestDir;
use crate::ui::Id;

/// How long a test waits for another thread before it gives up.
const PATIENCE: Duration = Duration::from_secs(20);

/// An app with a tray, a panel off screen, and the other ends of
/// everything it can reach.
struct Rig<'a> {
    offscreen: &'a Offscreen,
    host: Host,
    app: TrayApp,
    world: World,
    dir: TestDir,
    opener: FakeOpener,
    children: FakeChildren,
    document: FakeDocument,
    sharing: FakeSharing,
    counters: Rc<RefCell<Counters>>,
    woken: mpsc::Receiver<()>,
    now: Moment,
}

fn parts(
    dir: &TestDir,
    opener: &FakeOpener,
    children: &FakeChildren,
    document: &FakeDocument,
    sharing: &FakeSharing,
    counters: &Rc<RefCell<Counters>>,
) -> Parts {
    Parts {
        data: dir.data_dir(),
        lang: Lang::Nl,
        opener: Arc::new(opener.clone()),
        children: Arc::new(children.clone()),
        document: Arc::new(document.clone()),
        sharing: Box::new(sharing.clone()),
        downloads: Some(sharing.receive_folder()),
        thumbnails: Box::new(|wake: Wake| {
            let paint = |_: &Path, _| Pixels::new(1, 1, vec![255; 4]);
            Thumbnails::painted(paint, move || wake())
        }),
        abilities: Abilities::default,
        counters: Rc::clone(counters),
    }
}

impl<'a> Rig<'a> {
    fn new(offscreen: &'a Offscreen) -> Self {
        Self::on(offscreen, TestDir::new("tray-app"))
    }

    /// The app started on what is in `dir`, with the panel open on the
    /// tray and the list read.
    fn on(offscreen: &'a Offscreen, dir: TestDir) -> Self {
        let (wake, woken) = mpsc::channel();
        let (opener, children) = (FakeOpener::new(), testing::tar());
        let document = FakeDocument::new();
        let sharing = FakeSharing::new(dir.path());
        let counters = Rc::default();
        let parts = parts(&dir, &opener, &children, &document, &sharing, &counters);
        let app = TrayApp::start(
            parts,
            Arc::new(move || {
                let _ = wake.send(());
            }),
        );
        let mut rig = Self {
            offscreen,
            host: Host::new().unwrap(),
            app,
            world: World::quiet(Lang::Nl),
            dir,
            opener,
            children,
            document,
            sharing,
            counters,
            woken,
            now: Moment {
                ms: 1_000_000,
                unix_ms: 1_800_000_000_000,
            },
        };
        rig.host.open(Some(PageId::Tray));
        rig.until(|app| app.model().is_some());
        rig.frame();
        rig
    }

    /// Gives `act` the panel and a context with the tray of the app in it.
    fn lent<T>(&mut self, act: impl FnOnce(&mut Host, &crate::pages::Context<'_>) -> T) -> T {
        let (host, app) = (&mut self.host, &self.app);
        self.world.lend(1.0, |cx| {
            let mut cx = *cx;
            cx.models.tray = app.model();
            act(host, &cx)
        })
    }

    /// A frame of the open panel, and what follows from it.
    fn frame(&mut self) {
        let offscreen = self.offscreen;
        let size = crate::geometry::Size::new(PANEL.width(), PANEL.height());
        let target = offscreen.target(size, 1.0).unwrap();
        let drawn = target.draw(|canvas: &Canvas<'_>| {
            self.lent(|host, cx| host.draw_open(canvas, cx, PANEL))
                .map(|_| ())
        });
        drawn.unwrap();
        self.world.wait(1.0);
        let wants = self.lent(|host, cx| host.wants(cx));
        self.app.set_wants(wants, self.now);
    }

    /// Takes in news until `done`, as the run loop would.
    fn until(&mut self, done: impl Fn(&TrayApp) -> bool) {
        let end = Instant::now() + PATIENCE;
        loop {
            self.app.take_in(self.now);
            if done(&self.app) {
                return;
            }
            let left = end.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "it never happened");
            let _ = self.woken.recv_timeout(left.min(Duration::from_millis(50)));
        }
    }

    /// Carries out what the page asks for, as the run loop would.
    fn carry_out(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Tray(effect) => self.app.carry_out(effect, self.now),
                Effect::Take(action) => {
                    self.app.take(action);
                }
                other => panic!("{other:?}"),
            }
        }
        self.frame();
    }

    /// A click on the element `id`.
    fn click(&mut self, id: Id) {
        self.frame();
        let at = self.rect(id).center();
        let effects = self.lent(|host, cx| {
            let (shift, ctrl) = (false, false);
            let mut effects = host.input(Input::Down { at, shift, ctrl }, cx);
            effects.extend(host.input(Input::Up(at), cx));
            effects
        });
        self.carry_out(effects);
    }

    fn rect(&self, id: Id) -> Rect {
        self.host.kit().frame().get(id).unwrap().rect
    }

    fn view(&self) -> View {
        self.app.model().unwrap().view
    }

    fn names(&self) -> Vec<String> {
        let model = self.app.model().unwrap();
        let items = model.shelf.items().iter();
        items.map(|item| item.name.clone()).collect()
    }

    /// A small file of the user.
    fn file(&self, name: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        fs::write(&path, name.as_bytes()).unwrap();
        path
    }

    /// The panel goes from the screen.
    fn hide(&mut self) {
        self.host.hide();
        self.app.set_wants(Wants::NONE, self.now);
    }
}
