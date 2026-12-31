//! What comes in from other threads for the media part, on its way to the
//! thread of the panel: a queue, and a tap on the shoulder of the run
//! loop for everything that is put in it.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use crate::media::ArtworkId;
use crate::media::listening::Deaf;
use crate::media::players::MediaEvent;
use crate::platform::bitmap::Pixels;
use crate::sound::Change;

/// Tells the run loop that there is something to hear. Called on any
/// thread; it must return at once.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

pub(super) enum News {
    Player(MediaEvent),
    Sound(Change),
    /// The bars of the sound that plays, and which start of listening
    /// they are from.
    Levels(u32, Vec<f32>),
    /// Listening ended, and why.
    Deaf(u32, Deaf),
    /// The icon of an app was found.
    Icon,
    /// A picture was unpacked, or could not be.
    Artwork(ArtworkId, Option<Pixels>),
}

/// Puts news in the queue. When the part is gone nobody listens any more,
/// and nothing is what should happen then.
#[derive(Clone)]
pub(super) struct Teller {
    queue: Sender<News>,
    wake: Wake,
}

impl Teller {
    pub fn tell(&self, news: News) {
        if self.queue.send(news).is_ok() {
            (self.wake)();
        }
    }
}

pub(super) fn queue(wake: Wake) -> (Teller, Receiver<News>) {
    let (queue, news) = mpsc::channel();
    (Teller { queue, wake }, news)
}
