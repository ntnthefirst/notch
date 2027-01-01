//! The widgets. The app behind it is
//! [`WidgetSources`](crate::app::widgets::WidgetSources).
//!
//! Sources are read and asked while the widgets page is on screen, and
//! only the sources of the widgets in the folder: those the user added and
//! those their tools made.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::{Changed, Lend, Lends, Name, Part, Start, With};
use crate::ai::hub::Hub;
use crate::ai::service::WidgetHost;
use crate::app::widgets::WidgetSources;
use crate::net::Fetcher;
use crate::pages::widgets::WidgetsEffect;
use crate::pages::{Models, Want};
use crate::storage::DataDir;
use crate::system::battery::Reading;
use crate::system::meters::{Meters, Unread};
use crate::widgets::host::ToolWidgets;
use crate::widgets::local::system::{CpuTimes, Memory};

pub struct Tools {
    pub network: Arc<dyn Fetcher + Send + Sync>,
    pub meters: Box<dyn Meters>,
}

/// One set of meters for two parts.
struct Shared(Rc<RefCell<Box<dyn Meters>>>);

impl Meters for Shared {
    fn power(&self) -> Result<Reading, Unread> {
        self.0.borrow().power()
    }

    fn listen(&mut self) -> Result<(), Unread> {
        self.0.borrow_mut().listen()
    }

    fn processor(&self) -> Option<CpuTimes> {
        self.0.borrow().processor()
    }

    fn memory(&self) -> Option<Memory> {
        self.0.borrow().memory()
    }
}

/// Two ports in front of the same meters.
pub fn share(meters: Box<dyn Meters>) -> (Box<dyn Meters>, Box<dyn Meters>) {
    let shared = Rc::new(RefCell::new(meters));
    (
        Box::new(Shared(Rc::clone(&shared))),
        Box::new(Shared(shared)),
    )
}

pub struct Widgets {
    app: WidgetSources,
    meters: Box<dyn Meters>,
    /// Hears of a pressed button.
    hub: Rc<RefCell<Hub>>,
    wanted: bool,
    due: Option<u64>,
}

impl Widgets {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self {
        let wake = start.wake(Name::Widgets);
        let mut app = WidgetSources::new(start.data.clone(), start.look.lang, tools.network, wake);
        app.look();
        Self {
            app,
            meters: tools.meters,
            hub: Rc::clone(&start.hub),
            wanted: false,
            due: None,
        }
    }

    pub fn carry_out(&mut self, effect: &WidgetsEffect, with: &mut With<'_>) {
        let Ok(mut hub) = self.hub.try_borrow_mut() else {
            return;
        };
        let changed = self.app.apply(effect, &mut hub, with.now.ms);
        drop(hub);
        with.redraw_if(changed);
        self.work(with);
    }

    /// Looks whether there is a widget, for the row of pages.
    pub fn look(&mut self) {
        self.app.look();
    }

    /// Reads and asks what is due.
    fn work(&mut self, with: &mut With<'_>) {
        let local = with.now.wall.local;
        let (changed, due) = self.app.tick(with.now.ms, local, &*self.meters);
        self.due = due;
        with.redraw_if(changed);
    }
}

impl Part for Widgets {
    fn heard(&mut self, with: &mut With<'_>) {
        let changed = self.app.poll(with.now.ms);
        with.redraw_if(changed);
        self.work(with);
    }

    fn follow(&mut self, with: &mut With<'_>) {
        let wanted = with.wants.has(Want::Widgets);
        if wanted != self.wanted {
            self.wanted = wanted;
            let came = self.app.set_wanted(wanted, with.now.ms);
            with.redraw_if(came);
            self.work(with);
        }
    }

    fn due(&self) -> Option<u64> {
        self.due
    }

    fn tick(&mut self, with: &mut With<'_>) {
        self.work(with);
    }

    /// A tool may have changed the folder. Out of sight it is read when
    /// the page comes on screen.
    fn changed(&mut self, what: Changed, with: &mut With<'_>) {
        if what == Changed::Answered {
            if self.wanted {
                self.app.reload(with.now.ms);
                self.work(with);
            } else {
                with.redraw_if(self.app.look());
            }
        }
        if what == Changed::Windows {
            self.app.set_lang(with.look.lang);
        }
    }
}

impl Lend for &WidgetSources {
    fn fill<'a>(&'a self, models: &mut Models<'a>) {
        models.widgets = self.board();
        models.widgets_there = self.has_any();
    }
}

impl Lends for Widgets {
    type Lent<'a> = &'a WidgetSources;

    fn lend(&self) -> &WidgetSources {
        &self.app
    }
}

/// Where the widgets go that a tool makes: the folder the page reads.
pub fn host(data: &DataDir) -> Box<dyn WidgetHost> {
    Box::new(ToolWidgets::open(data.clone()))
}
