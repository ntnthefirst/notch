//! What the panel tells the app it lives in.

use crate::reveal::State;

/// Hears what the panel is about to do and what it shows.
pub trait Observer {
    /// The panel may come out next: the pointer rests on the edge, or
    /// something asked for it. Whoever knows a reason to keep it away says
    /// so now, before it shows.
    fn coming_out(&self);
    /// What shows has changed to this.
    fn state(&self, state: State);
}
