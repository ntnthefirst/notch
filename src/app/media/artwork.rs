//! The picture of what plays: asked of its player, unpacked on a thread
//! of its own, and kept until another track plays.

use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use super::news::{News, Teller};
use crate::media::ArtworkId;
use crate::platform::artwork;
use crate::platform::bitmap::Pixels;
use crate::theme::media_page::ARTWORK_PIXELS;
use crate::ui::Picture;

/// The thread that unpacks pictures. Between two of them it sleeps. It ends
/// when this is dropped, with the app, after the picture in hand.
struct Unpacker {
    files: Option<Sender<(ArtworkId, Vec<u8>)>>,
    thread: Option<JoinHandle<()>>,
}

impl Unpacker {
    /// `None` when Windows gives no thread.
    fn start(teller: Teller) -> Option<Self> {
        let (files, waiting) = mpsc::channel::<(ArtworkId, Vec<u8>)>();
        let work = move || {
            for (id, file) in waiting {
                let picture = artwork::decode(&file, ARTWORK_PIXELS).ok();
                teller.tell(News::Artwork(id, picture));
            }
        };
        let thread = thread::Builder::new().name("artwork".to_owned());
        Some(Self {
            files: Some(files),
            thread: Some(thread.spawn(work).ok()?),
        })
    }

    fn unpack(&self, id: ArtworkId, file: Vec<u8>) -> bool {
        let files = self.files.as_ref();
        files.is_some_and(|files| files.send((id, file)).is_ok())
    }
}

impl Drop for Unpacker {
    fn drop(&mut self) {
        // Without the sender the thread has nothing left to wait for.
        self.files = None;
        if let Some(thread) = self.thread.take() {
            // It cannot fail in a way that matters any more.
            let _ = thread.join();
        }
    }
}

#[derive(Default)]
enum Held {
    #[default]
    Missing,
    Loading,
    Ready(Arc<Pixels>),
}

/// The picture of the current track.
#[derive(Default)]
pub(super) struct Artwork {
    /// Which picture is held or on its way.
    wanted: Option<ArtworkId>,
    held: Held,
    unpacker: Option<Unpacker>,
}

impl Artwork {
    /// The track that plays now has the picture `id`, or none that shows:
    /// the one before it is let go of. Returns whether its
    /// player has to be asked for it.
    pub fn want(&mut self, id: Option<ArtworkId>) -> bool {
        if self.wanted == id {
            return false;
        }
        self.wanted = id;
        self.held = match id {
            Some(_) => Held::Loading,
            None => Held::Missing,
        };
        id.is_some()
    }

    /// The player handed over the file.
    pub fn arrived(&mut self, id: ArtworkId, file: Vec<u8>, teller: &Teller) {
        if self.wanted != Some(id) {
            return;
        }
        if self.unpacker.is_none() {
            self.unpacker = Unpacker::start(teller.clone());
        }
        let unpacker = self.unpacker.as_ref();
        if !unpacker.is_some_and(|unpacker| unpacker.unpack(id, file)) {
            self.held = Held::Missing;
        }
    }

    /// The file was unpacked, or there is none. Returns whether that
    /// changes what shows.
    pub fn unpacked(&mut self, id: ArtworkId, picture: Option<Pixels>) -> bool {
        if self.wanted != Some(id) {
            return false;
        }
        self.held = match picture {
            Some(pixels) => Held::Ready(Arc::new(pixels)),
            None => Held::Missing,
        };
        true
    }

    /// Which picture is held or on its way.
    pub fn wanted(&self) -> Option<ArtworkId> {
        self.wanted
    }

    pub fn picture(&self) -> Picture<'_> {
        match &self.held {
            Held::Missing => Picture::Missing,
            Held::Loading => Picture::Loading,
            Held::Ready(pixels) => Picture::Ready(pixels),
        }
    }
}
