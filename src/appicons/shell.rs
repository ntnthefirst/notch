//! The real icons: the ones the shell of Windows shows.

use std::sync::Arc;

use super::system::{Fetch, MakeFetch};
use crate::platform::app_icon::ShellIcons;

/// Gets icons from Windows. Making it asks nothing; the worker of the
/// icons does, once a tile needs one.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemIcons;

impl SystemIcons {
    /// The form in which [`super::AppIcons`] takes it.
    pub fn maker() -> Arc<MakeFetch> {
        Arc::new(|| Box::new(ShellIcons::new()) as Box<dyn Fetch>)
    }
}
