//! The watch, driven end to end by the scripted clipboard. Nothing in
//! here, or anywhere in the tests, comes near the clipboard of Windows.

use super::*;
use crate::clipboard::port::fake::{Clip, Event, FakePort};
use std::time::Duration;

mod limits;
mod paste;
mod record;
mod refuse;

/// What one look that reads nothing asks of the clipboard.
const LOOK_ONLY: [Event; 3] = [Event::Opened, Event::Glanced, Event::Closed];

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

/// A developed picture whose file is `png_len` bytes long.
fn picture(fingerprint: u64, png_len: usize) -> Picture {
    Picture {
        width: 4,
        height: 3,
        png: vec![fingerprint as u8; png_len],
        fingerprint,
    }
}

/// A program copies, Windows reports it, the watch answers.
fn copy(watch: &mut Watch, port: &mut FakePort, clip: Clip) -> Outcome {
    port.copy(clip);
    watch.on_change(port, at(100))
}

fn recorded(outcome: Outcome) -> ItemId {
    match outcome {
        Outcome::Recorded { id, .. } => id,
        other => panic!("not recorded: {other:?}"),
    }
}

fn texts(watch: &Watch) -> Vec<&str> {
    watch
        .history()
        .items()
        .iter()
        .filter_map(Item::text)
        .collect()
}

/// A watch with little room: three items of 400 bytes at most.
fn small() -> Watch {
    Watch::new(Limits {
        max_items: 3,
        max_bytes: 1_000,
        max_item_bytes: 400,
    })
}
