//! The widgets. The app behind it is
//! [`WidgetSources`](crate::app::widgets::WidgetSources).
//!
//! Not connected: it starts nothing yet.

use crate::ai::service::WidgetHost;
use crate::json::Value;
use crate::net::Fetcher;
use crate::pages::widgets::WidgetsEffect;
use crate::storage::DataDir;
use crate::system::battery::Reading;
use crate::system::meters::{Meters, Unread};
use crate::widgets::local::system::{CpuTimes, Memory};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::{Lends, Nothing, Part, Start, With};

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

pub struct Widgets;

impl Widgets {
    pub fn connect(_: Tools, _: &mut Start<'_>) -> Self {
        Self
    }

    pub fn carry_out(&mut self, _: &WidgetsEffect, _: &mut With<'_>) {}
}

impl Part for Widgets {}

impl Lends for Widgets {
    type Lent<'a> = Nothing;

    fn lend(&self) -> Nothing {
        Nothing
    }
}

/// Said to a tool that makes a widget; tools read English.
pub const NO_WIDGETS: &str = "Notch cannot show widgets yet.";

/// Where the widgets go that a tool makes: nowhere yet, and the tool is
/// told so.
pub fn host(_: &DataDir) -> Box<dyn WidgetHost> {
    Box::new(NoWidgets)
}

struct NoWidgets;

impl WidgetHost for NoWidgets {
    fn set(&mut self, _: &str, _: &Value) -> Result<(), String> {
        Err(NO_WIDGETS.to_owned())
    }

    fn remove(&mut self, _: &str) -> bool {
        false
    }

    fn list(&self) -> Vec<String> {
        Vec::new()
    }
}
