//! Where the app chooses between Windows and a stand-in.
//!
//! Everything through which the app reaches outside itself sits behind a
//! small trait, a port: the notification area, the global shortcuts, the
//! windows of other programs, the list of programs that start with
//! Windows, the menu of Explorer, the clipboard. Each port has two
//! implementations, the real one and a fake that lives in memory.
//!
//! [`Ports::for_profile`] is the one place that picks, and it picks by the
//! kind of profile alone. The profile of the user gets Windows. A test
//! profile always gets the fakes, so a test run cannot put an icon in the
//! taskbar, claim a shortcut, write the registry or touch the clipboard,
//! whatever the code under test does.
//!
//! A new port, such as the sound volume, notifications or the network,
//! follows the same pattern:
//!
//! 1. The feature module declares the trait, with a real implementation
//!    in `system.rs` and a fake in `fake.rs`. The fake module is compiled
//!    for tests and dev builds only.
//! 2. Making the real implementation does nothing; only its methods reach
//!    Windows.
//! 3. The fake is a handle that can be cloned: the code under test owns
//!    one clone and the test keeps the other to set the scene and to look
//!    at what was asked.
//! 4. The port gets a field in [`Ports`] and in [`Fakes`], and a line in
//!    each of the two functions below that fill them.

use crate::autostart::{RunKey, SystemRunKey};
use crate::clipboard::port::{Port as Clipboard, SystemClipboard};
use crate::explorer_menu::{Classes, SystemClasses};
use crate::fullscreen::{Screen, SystemScreen};
use crate::hotkeys::{Hotkeys, SystemHotkeys};
use crate::platform::service_window::Handle;
use crate::profile::{Kind, Profile};
use crate::tray::{ShellTray, Tray};

/// The outside world as one instance of the app sees it.
pub struct Ports {
    pub tray: Box<dyn Tray>,
    pub hotkeys: Box<dyn Hotkeys>,
    pub screen: Box<dyn Screen>,
    pub run_key: Box<dyn RunKey>,
    pub classes: Box<dyn Classes>,
    pub clipboard: Box<dyn Clipboard>,
    /// The other ends of the fakes, when the ports are fakes.
    #[cfg(feature = "dev")]
    pub fakes: Option<Fakes>,
}

impl Ports {
    /// The ports for a profile. `window` is the service window, to which
    /// Windows reports for the real ports.
    pub fn for_profile(profile: &Profile, window: Handle) -> Self {
        match profile.kind() {
            Kind::User => Self::system(window),
            #[cfg(feature = "dev")]
            Kind::Test => Self::fake(),
        }
    }

    fn system(window: Handle) -> Self {
        Self {
            tray: Box::new(ShellTray::new(window)),
            hotkeys: Box::new(SystemHotkeys::new(window)),
            screen: Box::new(SystemScreen::new(window)),
            run_key: Box::new(SystemRunKey),
            classes: Box::new(SystemClasses),
            clipboard: Box::new(SystemClipboard::new(window)),
            #[cfg(feature = "dev")]
            fakes: None,
        }
    }

    #[cfg(feature = "dev")]
    fn fake() -> Self {
        let fakes = Fakes::default();
        Self {
            tray: Box::new(fakes.tray.clone()),
            hotkeys: Box::new(fakes.hotkeys.clone()),
            screen: Box::new(fakes.screen.clone()),
            run_key: Box::new(fakes.run_key.clone()),
            classes: Box::new(fakes.classes.clone()),
            clipboard: Box::new(fakes.clipboard.clone()),
            fakes: Some(fakes),
        }
    }
}

/// The fakes behind the ports of a test profile, for the dev tooling and
/// the tests to set the scene with and to look at afterwards.
#[cfg(feature = "dev")]
#[derive(Clone, Default)]
pub struct Fakes {
    pub tray: crate::tray::fake::FakeTray,
    pub hotkeys: crate::hotkeys::fake::FakeHotkeys,
    pub screen: crate::fullscreen::fake::FakeScreen,
    pub run_key: crate::autostart::fake::FakeRunKey,
    pub classes: crate::explorer_menu::fake::FakeClasses,
    pub clipboard: crate::clipboard::port::fake::FakePort,
}
