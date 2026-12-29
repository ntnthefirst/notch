//! Is a call going on?
//!
//! Two things have to agree. Windows must record that an app is using the
//! microphone right now, and that app must show for it: a meeting app has
//! one of its windows open, a browser shows a meeting service in the title
//! of a window. A recorder or a voice typing tool uses the microphone too,
//! and neither is a call. A record that was never closed, because its app
//! crashed, has no window to show and is not a call either.
//!
//! What this leaves out: a meeting app that was closed to the tray during
//! a call shows no window, so its call is not seen.

use std::cmp::Reverse;

use super::apps::{CallApp, Owner};
use super::usage::{AppRef, Device, Usage};
use super::window::{OpenWindow, WindowId};

#[cfg(test)]
mod follow_tests;
#[cfg(test)]
mod tests;

/// A call that is going on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub app: CallApp,
    /// The call runs in a browser tab.
    pub in_browser: bool,
    /// When the app took the microphone, in Unix milliseconds.
    pub since_unix_ms: u64,
    pub camera_on: bool,
    /// The window to return to.
    pub window: WindowId,
    /// The record the call was found in, to follow it later.
    source: AppRef,
}

/// The call that is going on, judged from this moment alone. When more
/// than one app is in a call, the one that started last wins.
pub fn detect(usage: &[Usage], windows: &[OpenWindow]) -> Option<Call> {
    let mut sessions: Vec<&Usage> = usage
        .iter()
        .filter(|record| holds_microphone(record))
        .collect();
    // Stable, so records that started together keep the order they came in.
    sessions.sort_by_key(|record| Reverse(record.started_unix_ms));
    sessions.into_iter().find_map(|session| {
        let owner = Owner::of(&session.app)?;
        let (app, window) = owner.call_in(windows)?;
        Some(Call {
            app,
            in_browser: owner.is_browser(),
            since_unix_ms: session.started_unix_ms,
            camera_on: camera_on(&owner, usage),
            window,
            source: session.app.clone(),
        })
    })
}

/// The call that is going on, knowing the call that was seen a moment ago.
///
/// A browser window carries the title of one tab only. Once the user looks
/// at another tab, the call can no longer be recognised, yet it goes on.
/// So a call that was seen before lasts for as long as its app keeps the
/// microphone and has a window open, unless a later call takes over.
pub fn observe(previous: Option<&Call>, usage: &[Usage], windows: &[OpenWindow]) -> Option<Call> {
    let fresh = detect(usage, windows);
    let followed = previous.and_then(|call| follow(call, usage, windows));
    match (fresh, followed) {
        (Some(fresh), Some(followed)) if followed.since_unix_ms > fresh.since_unix_ms => {
            Some(followed)
        }
        (fresh, followed) => fresh.or(followed),
    }
}

fn follow(previous: &Call, usage: &[Usage], windows: &[OpenWindow]) -> Option<Call> {
    let still_held = usage.iter().any(|record| {
        holds_microphone(record)
            && record.app.same(&previous.source)
            && record.started_unix_ms >= previous.since_unix_ms
    });
    if !still_held {
        return None;
    }
    let owner = Owner::of(&previous.source)?;
    let mut own = windows.iter().filter(|window| owner.owns(window));
    let window = own
        .clone()
        .find(|window| window.id == previous.window)
        .or_else(|| own.next())?;
    Some(Call {
        camera_on: camera_on(&owner, usage),
        window: window.id,
        ..previous.clone()
    })
}

fn holds_microphone(record: &Usage) -> bool {
    record.device == Device::Microphone && record.in_use()
}

fn camera_on(owner: &Owner, usage: &[Usage]) -> bool {
    usage.iter().any(|record| {
        record.device == Device::Webcam
            && record.in_use()
            && Owner::of(&record.app).as_ref() == Some(owner)
    })
}
