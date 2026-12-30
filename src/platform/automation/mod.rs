//! The panel as UI Automation sees it: how a screen reader finds out what
//! is on it and uses it.
//!
//! The panel draws everything itself, so without this Windows would only
//! know that there is a window. A [`Host`] belongs to that window. It
//! answers the question of Windows for its contents, tells what changed
//! after each frame, and hands over what was asked, as [`Request`]s the
//! window carries out like a click.
//!
//! # What calls arrive where
//!
//! The objects handed to Windows never touch the page. They hold the
//! latest [`Tree`], a copy that does not change, and a list for requests,
//! both behind a lock that is never held while calling anything. They ask
//! UI Automation to follow the rules of COM (`UseComThreading`), so a call
//! arrives on the thread of the window, when that thread takes in
//! messages. `tests/accessibility` holds it to that. Such a moment can
//! also be in the middle of a call to Windows, so nothing is carried out
//! there: a request is put on the list, and the window is woken with a
//! message of its own. Nothing here relies on the thread either. All of it
//! can be shared between threads, which the compiler checks.
//!
//! # What is not provided
//!
//! - The text pattern: a screen reader can read and replace all the text
//!   of a field, but cannot follow the caret, read by character, word or
//!   line, or change the selection. Typing itself is echoed by the screen
//!   reader, which watches the keys.
//! - The scroll pattern of a scroll area. Going to an element that is out
//!   of view scrolls to it.
//! - An event that says that something was pressed. What a press changes
//!   is told.
//!
//! [`Tree`]: crate::accessibility::Tree
//! [`Request`]: crate::accessibility::Request

// The constants of UI Automation keep the names Windows gave them.
#![allow(non_upper_case_globals)]

mod announce;
mod events;
mod host;
mod part;
mod patterns;
mod root;
mod shared;
mod values;

#[cfg(test)]
mod tests;

pub use host::Host;
