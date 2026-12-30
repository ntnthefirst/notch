//! The window in front, and what is selected in it.
//!
//! The windows of this app never count as the window in front: while the
//! notch has the focus for typing, the app the user came from stays the
//! one that offers and quick actions are about.
//!
//! Nothing here watches or polls. The app hears of a change from the
//! service window; see [`crate::smart::front::Watcher`].

mod selection;

pub use selection::selected_files;

use std::ffi::c_void;

use windows::Win32::Foundation::HWND;

use super::window::WindowId;
use super::window_facts;
use super::windows_list::{class, program_name};
use crate::smart::front::FrontWindow;

/// The window in front right now. `None` when there is none, as during a
/// switch between two windows, and when it is a window of this app.
pub fn current() -> Option<FrontWindow> {
    let facts = window_facts::foreground()?;
    if facts.process == window_facts::own_process() {
        return None;
    }
    let window = HWND(facts.id as *mut c_void);
    Some(FrontWindow {
        window: WindowId::from_raw(facts.id),
        process: program_name(facts.process).unwrap_or_default(),
        window_class: class(window),
    })
}
