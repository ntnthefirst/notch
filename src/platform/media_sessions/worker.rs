//! The thread that owns the media sessions. It sleeps on its inbox, reads
//! what a note says has changed, and tells the owner.

use std::sync::mpsc::{Receiver, Sender};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
};
use windows::Storage::Streams::IRandomAccessStreamReference;
use windows::core::Result;

use super::hooks::{ManagerHooks, SessionHooks};
use super::{MediaEvent, Request, read};
use crate::media::{ArtworkId, Command, SessionId, Snapshot, Track, Update};
use crate::platform::com::{Apartment, Threading};

pub(super) type Notify = Box<dyn Fn(MediaEvent) + Send>;

/// One session and everything held for it.
struct Entry {
    id: SessionId,
    app_id: String,
    session: Session,
    hooks: SessionHooks,
    /// The picture of the track that was reported last.
    thumbnail: Option<(ArtworkId, IRandomAccessStreamReference)>,
}

struct Worker {
    manager: Manager,
    /// Held only to be dropped with the worker.
    _hooks: ManagerHooks,
    entries: Vec<Entry>,
    inbox: Sender<Request>,
    notify: Notify,
    timeline_events: bool,
    system_current: Option<SessionId>,
    last_session: u64,
    last_artwork: u64,
}

/// Runs until [`Request::Stop`] arrives. Everything it registered is
/// taken off before it returns.
pub(super) fn run(requests: Receiver<Request>, inbox: Sender<Request>, notify: Notify) {
    // Declared first, so it outlives every Windows object below.
    let _apartment = match Apartment::enter(Threading::Multi) {
        Ok(apartment) => apartment,
        Err(error) => return notify(MediaEvent::Unavailable(error)),
    };
    let (manager, hooks) = match connect(&inbox) {
        Ok(connected) => connected,
        Err(error) => return notify(MediaEvent::Unavailable(error)),
    };
    let mut worker = Worker {
        manager,
        _hooks: hooks,
        entries: Vec::new(),
        inbox,
        notify,
        timeline_events: true,
        system_current: None,
        last_session: 0,
        last_artwork: 0,
    };
    worker.sync_sessions();
    worker.tell(MediaEvent::Ready);
    while let Ok(first) = requests.recv() {
        // Apps report in bursts. Reading once per burst is enough.
        let mut batch = vec![first];
        for request in requests.try_iter() {
            if !(request.is_note() && batch.contains(&request)) {
                batch.push(request);
            }
        }
        if batch.contains(&Request::Stop) {
            return;
        }
        for request in batch {
            worker.handle(request);
        }
    }
}

/// Asks Windows for the session manager and starts listening to it.
fn connect(inbox: &Sender<Request>) -> Result<(Manager, ManagerHooks)> {
    let manager = Manager::RequestAsync()?.get()?;
    let hooks = ManagerHooks::new(&manager, inbox)?;
    Ok((manager, hooks))
}

impl Worker {
    fn tell(&self, event: MediaEvent) {
        (self.notify)(event);
    }

    fn update(&self, update: Update) {
        self.tell(MediaEvent::Update(update));
    }

    fn handle(&mut self, request: Request) {
        match request {
            Request::Sessions => self.sync_sessions(),
            Request::Current => self.sync_current(),
            Request::Properties(id) => self.report_track(id),
            Request::Playback(id) => self.report_playback(id),
            Request::Timeline(id) => self.report_timeline(id),
            Request::Command(id, command) => self.send(id, command),
            Request::Artwork(id, artwork) => self.report_artwork(id, artwork),
            Request::TimelineEvents(listen) => self.set_timeline_events(listen),
            Request::Stop => {}
        }
    }

    /// Brings the entries in line with the sessions Windows lists now.
    fn sync_sessions(&mut self) {
        let Ok(listed) = self.manager.GetSessions() else {
            return;
        };
        let mut before = std::mem::take(&mut self.entries);
        let mut unknown = Vec::new();
        for session in listed {
            match before.iter().position(|entry| entry.session == session) {
                Some(index) => self.entries.push(before.swap_remove(index)),
                None => unknown.push(session),
            }
        }
        for session in unknown {
            let app_id = read::app_id(&session);
            // Windows may hand out a new object for a session it listed
            // before. The same app without its old object is that case.
            let id = match before.iter().position(|entry| entry.app_id == app_id) {
                Some(index) => before.swap_remove(index).id,
                None => {
                    self.last_session += 1;
                    SessionId(self.last_session)
                }
            };
            self.adopt(session, id, app_id);
        }
        for gone in before {
            self.update(Update::Removed(gone.id));
        }
        self.sync_current();
    }

    /// Starts following a session and reports all there is to know of it.
    fn adopt(&mut self, session: Session, id: SessionId, app_id: String) {
        // Listening starts before reading, so nothing that changes in
        // between is missed.
        let Ok(hooks) = SessionHooks::new(&session, id, &self.inbox, self.timeline_events) else {
            // A session that closes while it is being adopted. Windows
            // lists the sessions again when it is gone.
            self.update(Update::Removed(id));
            return;
        };
        let mut entry = Entry {
            id,
            app_id: app_id.clone(),
            session,
            hooks,
            thumbnail: None,
        };
        let snapshot = Snapshot {
            id,
            app_id,
            track: self.read_track(&mut entry).unwrap_or_default(),
            playback: read::playback(&entry.session).unwrap_or_default(),
            timeline: read::timeline(&entry.session).ok(),
        };
        self.entries.push(entry);
        self.update(Update::Added(Box::new(snapshot)));
    }

    /// Reads the track of a session and names its picture. `None` when
    /// the app does not answer, as when it is closing.
    fn read_track(&mut self, entry: &mut Entry) -> Option<Track> {
        let properties = read::properties(&entry.session).ok()?;
        entry.thumbnail = properties.thumbnail.map(|reference| {
            self.last_artwork += 1;
            (ArtworkId(self.last_artwork), reference)
        });
        Some(Track {
            artwork: entry.thumbnail.as_ref().map(|(artwork, _)| *artwork),
            ..properties.track
        })
    }

    /// Reports which session Windows itself would show, when that changed.
    fn sync_current(&mut self) {
        let current = self.manager.GetCurrentSession().ok().and_then(|session| {
            let app_id = read::app_id(&session);
            let same = self.entries.iter().find(|entry| entry.session == session);
            let same_app = || self.entries.iter().find(|entry| entry.app_id == app_id);
            same.or_else(same_app).map(|entry| entry.id)
        });
        if current != self.system_current {
            self.system_current = current;
            self.update(Update::SystemCurrent(current));
        }
    }

    fn position(&self, id: SessionId) -> Option<usize> {
        self.entries.iter().position(|entry| entry.id == id)
    }

    fn report_track(&mut self, id: SessionId) {
        let Some(index) = self.position(id) else {
            return;
        };
        let mut entry = self.entries.swap_remove(index);
        let track = self.read_track(&mut entry);
        self.entries.push(entry);
        if let Some(track) = track {
            self.update(Update::Track { id, track });
        }
    }

    fn report_playback(&self, id: SessionId) {
        let playback = self.read(id, read::playback);
        if let Some(playback) = playback {
            self.update(Update::Playback { id, playback });
        }
    }

    fn report_timeline(&self, id: SessionId) {
        if let Some(timeline) = self.read(id, read::timeline) {
            self.update(Update::Timeline { id, timeline });
        }
    }

    fn read<T>(&self, id: SessionId, reader: impl Fn(&Session) -> Result<T>) -> Option<T> {
        let entry = &self.entries[self.position(id)?];
        reader(&entry.session).ok()
    }

    fn send(&self, id: SessionId, command: Command) {
        let accepted = self.read(id, |session| read::send(session, command));
        if accepted != Some(true) {
            self.tell(MediaEvent::Refused {
                session: id,
                command,
            });
        }
    }

    fn report_artwork(&self, id: SessionId, artwork: ArtworkId) {
        let bytes = self
            .position(id)
            .and_then(|index| self.entries[index].thumbnail.as_ref())
            .filter(|(current, _)| *current == artwork)
            .and_then(|(_, reference)| read::thumbnail_bytes(reference).ok())
            .filter(|bytes| !bytes.is_empty());
        self.tell(match bytes {
            Some(bytes) => MediaEvent::Artwork {
                session: id,
                artwork,
                bytes,
            },
            None => MediaEvent::ArtworkUnavailable {
                session: id,
                artwork,
            },
        });
    }

    fn set_timeline_events(&mut self, listen: bool) {
        if self.timeline_events == listen {
            return;
        }
        self.timeline_events = listen;
        for entry in &mut self.entries {
            // A session that refuses is on its way out.
            let _ = entry.hooks.set_timeline(listen);
        }
        if listen {
            // What happened while nobody listened shows at once.
            let ids: Vec<_> = self.entries.iter().map(|entry| entry.id).collect();
            for id in ids {
                self.report_timeline(id);
            }
        }
    }
}
