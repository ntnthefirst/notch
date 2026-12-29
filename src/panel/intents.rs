//! What the user asks of the pages and the music from the shell itself.
//! The panel recognises the gesture and says what it means. Carrying it
//! out belongs to the pages and to the media controls, which connect here.

use crate::settings::pages::Page;

/// A step through the pages of the open panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageIntent {
    Previous,
    Next,
    /// Go straight to this page.
    Show(Page),
}

/// A wish for the music, made on the small notch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaIntent {
    NextTrack,
    PreviousTrack,
    /// Louder by this many steps, or softer when negative.
    VolumeStep(i32),
    ToggleMute,
}

/// Receives what the user asked for.
pub trait Intents {
    fn page(&self, intent: PageIntent);
    fn media(&self, intent: MediaIntent);
}
