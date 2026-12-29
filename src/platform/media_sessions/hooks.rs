//! Event handlers on the session manager and on each session. Every one
//! is taken off again when its owner is dropped.
//!
//! Windows calls the handlers on threads of its own. They do no work
//! there: each only drops a note in the worker's inbox.

use std::sync::mpsc::Sender;

use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
use windows::Media::Control::{
    CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager, MediaPropertiesChangedEventArgs,
    PlaybackInfoChangedEventArgs, SessionsChangedEventArgs, TimelinePropertiesChangedEventArgs,
};
use windows::core::{Result, RuntimeType};

use super::Request;
use crate::media::SessionId;

/// A handler that leaves `request` in the inbox whenever its event fires.
fn note<Source, Args>(inbox: &Sender<Request>, request: Request) -> TypedEventHandler<Source, Args>
where
    Source: RuntimeType + 'static,
    Args: RuntimeType + 'static,
{
    let inbox = inbox.clone();
    TypedEventHandler::new(move |_, _| {
        // The worker may be gone already; then nobody needs to know.
        let _ = inbox.send(request);
        Ok(())
    })
}

/// The handlers on the session manager.
pub(super) struct ManagerHooks {
    manager: Manager,
    sessions: Option<EventRegistrationToken>,
    current: Option<EventRegistrationToken>,
}

impl ManagerHooks {
    pub(super) fn new(manager: &Manager, inbox: &Sender<Request>) -> Result<Self> {
        // Filled in one by one, so a failure halfway still takes off the
        // handlers that were put on.
        let mut hooks = Self {
            manager: manager.clone(),
            sessions: None,
            current: None,
        };
        let on_sessions = note::<Manager, SessionsChangedEventArgs>(inbox, Request::Sessions);
        hooks.sessions = Some(manager.SessionsChanged(&on_sessions)?);
        let on_current = note::<Manager, CurrentSessionChangedEventArgs>(inbox, Request::Current);
        hooks.current = Some(manager.CurrentSessionChanged(&on_current)?);
        Ok(hooks)
    }
}

impl Drop for ManagerHooks {
    fn drop(&mut self) {
        // Nothing useful can be done if Windows refuses; the manager is
        // released right after anyway.
        if let Some(token) = self.sessions.take() {
            let _ = self.manager.RemoveSessionsChanged(token);
        }
        if let Some(token) = self.current.take() {
            let _ = self.manager.RemoveCurrentSessionChanged(token);
        }
    }
}

/// The handlers on one session.
pub(super) struct SessionHooks {
    session: Session,
    id: SessionId,
    inbox: Sender<Request>,
    properties: Option<EventRegistrationToken>,
    playback: Option<EventRegistrationToken>,
    timeline: Option<EventRegistrationToken>,
}

impl SessionHooks {
    pub(super) fn new(
        session: &Session,
        id: SessionId,
        inbox: &Sender<Request>,
        timeline: bool,
    ) -> Result<Self> {
        let mut hooks = Self {
            session: session.clone(),
            id,
            inbox: inbox.clone(),
            properties: None,
            playback: None,
            timeline: None,
        };
        let on_properties =
            note::<Session, MediaPropertiesChangedEventArgs>(inbox, Request::Properties(id));
        hooks.properties = Some(session.MediaPropertiesChanged(&on_properties)?);
        let on_playback =
            note::<Session, PlaybackInfoChangedEventArgs>(inbox, Request::Playback(id));
        hooks.playback = Some(session.PlaybackInfoChanged(&on_playback)?);
        hooks.set_timeline(timeline)?;
        Ok(hooks)
    }

    /// Starts or stops listening for timeline reports. Apps send those
    /// as often as once a second, so nobody listens while nothing shows
    /// a position.
    pub(super) fn set_timeline(&mut self, listen: bool) -> Result<()> {
        match (listen, self.timeline) {
            (true, None) => {
                let on_timeline = note::<Session, TimelinePropertiesChangedEventArgs>(
                    &self.inbox,
                    Request::Timeline(self.id),
                );
                self.timeline = Some(self.session.TimelinePropertiesChanged(&on_timeline)?);
            }
            (false, Some(token)) => {
                self.timeline = None;
                self.session.RemoveTimelinePropertiesChanged(token)?;
            }
            _ => {}
        }
        Ok(())
    }
}

impl Drop for SessionHooks {
    fn drop(&mut self) {
        // A session that has gone away refuses; there is nothing left to
        // take off then.
        if let Some(token) = self.properties.take() {
            let _ = self.session.RemoveMediaPropertiesChanged(token);
        }
        if let Some(token) = self.playback.take() {
            let _ = self.session.RemovePlaybackInfoChanged(token);
        }
        if let Some(token) = self.timeline.take() {
            let _ = self.session.RemoveTimelinePropertiesChanged(token);
        }
    }
}
