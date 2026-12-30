//! Reading the notifications of every app, through the notification
//! listener of Windows.
//!
//! The notch is a program without a package, and Windows treats those
//! differently here. Seen on Windows 11, build 26300, from a program that
//! had never asked for anything:
//!
//! - Access reads as allowed straight away. Whether the consent dialog
//!   ever appears for such a program is not known; [`Listener::request_access`]
//!   was never run. Turning notification access off in the privacy
//!   settings of Windows is expected to read as denied, which is handled.
//! - Windows refuses to report changes: subscribing fails with 0x80070490,
//!   "element not found". So the list is asked for at a calm pace instead,
//!   and slowly while the panel is out of sight, as
//!   [`crate::notifications::watch`] decides. The reports are asked for
//!   again at every start, and used when Windows gives them.
//!
//! Neither is assumed. Nothing is read before access reads as allowed,
//! and where reports are given they are used.

use windows::Foundation::{
    AsyncOperationCompletedHandler, EventRegistrationToken, IAsyncOperation, TypedEventHandler,
};
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{
    KnownNotificationBindings, NotificationKinds, UserNotification,
    UserNotificationChangedEventArgs,
};
use windows::core::{Error, HSTRING, Result};

use super::com::{Apartment, Threading};
use super::time::filetime_to_unix_ms;
use crate::notifications::{
    Access, Content, Demand, ListenError, Notification, Source, Update, Watcher, pump,
};

/// The notification listener of Windows, usable on the thread that
/// opened it.
pub struct Listener {
    // Before the apartment: fields are dropped in this order, and the
    // listener has to go while COM is still set up on the thread.
    inner: UserNotificationListener,
    _apartment: Apartment,
}

/// Change reports keep coming for as long as this lives.
pub struct Subscription {
    listener: UserNotificationListener,
    token: EventRegistrationToken,
}

impl Listener {
    /// Connects to the notifications of Windows. Shows nothing and asks
    /// the user nothing.
    pub fn open() -> std::result::Result<Self, ListenError> {
        let apartment = Apartment::enter(Threading::Multi).map_err(unavailable)?;
        let inner = UserNotificationListener::Current().map_err(unavailable)?;
        Ok(Self {
            inner,
            _apartment: apartment,
        })
    }

    /// Asks the user whether the notch may read notifications. Windows
    /// may put its own consent dialog on screen, so call this only in
    /// answer to a click by the user, from the thread that owns the
    /// window, and never from a test. It returns at once; `on_answer` is
    /// called later, on another thread, with the answer that stands.
    pub fn request_access(
        &self,
        on_answer: impl FnOnce(Access) + Send + 'static,
    ) -> std::result::Result<(), ListenError> {
        let operation = self.inner.RequestAccessAsync().map_err(unavailable)?;
        let listener = self.inner.clone();
        let mut on_answer = Some(on_answer);
        type Asked = IAsyncOperation<UserNotificationListenerAccessStatus>;
        let done = AsyncOperationCompletedHandler::new(move |_: Option<&Asked>, _| {
            if let Some(on_answer) = on_answer.take() {
                // Read afresh, so a dialog that failed or was closed
                // gives the answer that actually stands.
                on_answer(access_of(&listener));
            }
            Ok(())
        });
        operation.SetCompleted(&done).map_err(unavailable)
    }

    fn try_subscribe(&self, on_change: Box<dyn Fn() + Send>) -> Result<Subscription> {
        type Changed =
            TypedEventHandler<UserNotificationListener, UserNotificationChangedEventArgs>;
        let handler = Changed::new(move |_, _| {
            on_change();
            Ok(())
        });
        let token = self.inner.NotificationChanged(&handler)?;
        Ok(Subscription {
            listener: self.inner.clone(),
            token,
        })
    }
}

impl Source for Listener {
    type Subscription = Subscription;

    fn access(&self) -> Access {
        access_of(&self.inner)
    }

    /// The toasts Windows holds now. Blocks until Windows answers, which
    /// is at once in practice; still, keep it off the thread that owns the
    /// window.
    fn fetch(&self) -> std::result::Result<Vec<Notification>, ListenError> {
        if let Some(problem) = self.access().problem() {
            return Err(problem);
        }
        let listed = self
            .inner
            .GetNotificationsAsync(NotificationKinds::Toast)
            .and_then(|operation| operation.get())
            .map_err(unavailable)?;
        Ok(listed
            .into_iter()
            .filter_map(|toast| plain(&toast))
            .collect())
    }

    fn subscribe(&self, on_change: Box<dyn Fn() + Send>) -> Option<Subscription> {
        self.try_subscribe(on_change).ok()
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        // Nothing to do when Windows no longer knows the registration.
        let _ = self.listener.RemoveNotificationChanged(self.token);
    }
}

/// Starts reading notifications on a thread of their own, and keeps
/// `on_update` informed: of whether reading is allowed, and of the list
/// whenever it changes. It never asks the user for anything. `on_update`
/// runs on that thread. Dropping the watcher stops it.
///
/// `demand` says how closely to follow them to begin with; nothing is
/// read while it is [`Demand::Off`]. Keep it current through
/// [`Watcher::set_demand`].
pub fn watch(
    demand: Demand,
    on_update: impl FnMut(Update) + Send + 'static,
) -> std::io::Result<Watcher> {
    pump::spawn(Listener::open, demand, on_update)
}

fn unavailable(error: Error) -> ListenError {
    ListenError::Unavailable(error.code().0)
}

fn access_of(listener: &UserNotificationListener) -> Access {
    match listener.GetAccessStatus() {
        Ok(UserNotificationListenerAccessStatus::Allowed) => Access::Allowed,
        Ok(UserNotificationListenerAccessStatus::Unspecified) => Access::NotAsked,
        // An answer that cannot be read counts as a no: nothing is read
        // without a clear yes.
        Ok(_) | Err(_) => Access::Denied,
    }
}

/// A toast as a plain value. `None` when Windows cannot even tell its
/// number, which leaves nothing to know it by.
fn plain(toast: &UserNotification) -> Option<Notification> {
    let id = toast.Id().ok()?;
    let app = toast.AppInfo().ok();
    let app_id = app.as_ref().and_then(|app| app.AppUserModelId().ok());
    let app_name = app
        .and_then(|app| app.DisplayInfo().ok())
        .and_then(|info| info.DisplayName().ok());
    let arrived = toast.CreationTime().map_or(0, |time| time.UniversalTime);
    let mut texts = texts(toast).into_iter();
    let title = texts.next().unwrap_or_default();
    let body = texts.collect::<Vec<_>>().join("\n");
    Some(Notification {
        id: u64::from(id),
        app_id: app_id.map(|id| id.to_string_lossy()).unwrap_or_default(),
        app_name: app_name
            .map(|name| name.to_string_lossy())
            .unwrap_or_default(),
        title: Content::new(title),
        body: Content::new(body),
        arrived_unix_ms: filetime_to_unix_ms(u64::try_from(arrived).unwrap_or(0)),
    })
}

/// The lines of text of a toast: its title first. Empty for a toast in a
/// layout that has no such lines.
fn texts(toast: &UserNotification) -> Vec<String> {
    let lines = || -> Result<Vec<HSTRING>> {
        let layout = KnownNotificationBindings::ToastGeneric()?;
        let binding = toast.Notification()?.Visual()?.GetBinding(&layout)?;
        let elements = binding.GetTextElements()?;
        Ok(elements
            .into_iter()
            .filter_map(|text| text.Text().ok())
            .collect())
    };
    lines()
        .unwrap_or_default()
        .iter()
        .map(HSTRING::to_string_lossy)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks at the real listener of this PC without asking for access
    /// and without reading a single notification. Tolerant: prints what it
    /// found, which is never more than a state and an error code.
    #[test]
    fn the_listener_tells_its_state_without_asking_or_reading() {
        let listener = match Listener::open() {
            Ok(listener) => listener,
            Err(error) => {
                println!("listener: not available, {error:?}");
                return;
            }
        };
        println!("listener: access is {:?}", listener.access());
        match listener.try_subscribe(Box::new(|| {})) {
            Ok(_subscription) => println!("listener: change reports accepted"),
            Err(error) => println!("listener: change reports refused, {:#010x}", error.code().0),
        }
    }
}
