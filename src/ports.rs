//! Where the app chooses between Windows and a stand-in.
//!
//! Everything through which the app reaches outside itself sits behind a
//! small trait, a port. Each port has two implementations, the real one
//! and a fake that lives in memory.
//!
//! [`Ports::for_profile`] is the one place that picks, and it picks by the
//! kind of profile alone. The profile of the user gets Windows. A test
//! profile always gets the fakes, so a test run cannot put an icon in the
//! taskbar, change the volume, write the registry or open a page in the
//! browser, whatever the code under test does.
//!
//! What changes something outside this process, or reads something private
//! from it:
//!
//! | Effect | Port | Real | Fake |
//! |---|---|---|---|
//! | the icon and its menu in the notification area | `tray::Tray` | `ShellTray` | `FakeTray` |
//! | claiming a global shortcut | `hotkeys::Hotkeys` | `SystemHotkeys` | `FakeHotkeys` |
//! | what is full-screen, notices of the shell | `fullscreen::Screen` | `SystemScreen` | `FakeScreen` |
//! | starting with Windows | `autostart::RunKey` | `SystemRunKey` | `FakeRunKey` |
//! | the menu of Explorer | `explorer_menu::Classes` | `SystemClasses` | `FakeClasses` |
//! | reading, writing and pasting the clipboard | `clipboard::port::Port` | `SystemClipboard` | `FakePort` |
//! | volume, mute, output, microphone mute, opening the sound settings | `sound::Sound` | `SystemSound` | `FakeSound` |
//! | what apps play, and telling them to pause or skip | `media::players::Players` | `SystemPlayers` | `FakePlayers` |
//! | hearing what the PC plays | `media::listening::Listening` | `SystemListening` | `FakeListening` |
//! | asking for and reading notifications | `notifications::inbox::Inbox` | `SystemInbox` | `FakeInbox` |
//! | the brightness of every screen | `system::dimmer::Dimmer` | `SystemDimmer` | `FakeDimmer` |
//! | power, processor and memory | `system::meters::Meters` | `SystemMeters` | `FakeMeters` |
//! | which apps are installed | `system::installed::Installed` | `SystemInstalled` | `FakeInstalled` |
//! | the icons of apps | `appicons::system::Fetch` | `SystemIcons` | `FakeIcons` |
//! | opening an app, a file or a link | `opener::Opener` | `SystemOpener` | `FakeOpener` |
//! | who uses the microphone, open windows, bringing one in front | `calls::port::Port` | `SystemCalls` | `FakeCalls` |
//! | showing the window of another app live | `live_view::port::LiveView` | `SystemLiveView` | `FakeLiveView` |
//! | the camera, for the mirror | `calls::mirror::Camera` | `SystemCamera` | `FakeCamera` |
//! | the window in front and what is selected in it | `smart::front::Front` | `SystemFront` | `FakeFront` |
//! | the document that is open in Office | `smart::document::OpenDocument` | `SystemDocument` | `FakeDocument` |
//! | the folder with the downloads | `smart::downloads::Downloads` | `SystemDownloads` | `FakeDownloads`, a folder below the test profile |
//! | the internet | `net::Fetcher` | `WinHttpFetcher` | `net::testing::FakeFetcher` |
//! | opening the PC to a phone | `phone::sharing::Sharing` | `SystemSharing` | `FakeSharing`, on 127.0.0.1 only |
//! | running a helper program | `children::Children` | `SystemChildren` | `FakeChildren` |
//! | dragging files out of the panel | `shelf::carry::Carry` | `SystemCarry` | `FakeCarry` |
//! | a connection to a mail server | `mail::port::Dial` | `SystemDial` | `FakeDial` |
//! | the settings of the AI tools | `ai::link::Roots` | the folders of the user | folders below the test profile |
//! | the program that an update replaces | a path | `notch.exe` as it runs | a file below the test profile |
//! | the address for the AI tools | `mcp::http::Gate` | the fixed port, 127.0.0.1 only | any free port, 127.0.0.1 only |
//!
//! What is not in the table and why:
//!
//! - The pointer, the monitors and the keyboard focus belong to the panel,
//!   which takes them as [`crate::panel::desk::Desk`]; whoever starts the
//!   app passes one in, see [`crate::app::Parts`].
//! - Names that other programs can see, such as the mutex, the window
//!   class and the pipe, come from the [`Profile`], and so does the folder
//!   everything is saved in.
//! - Files the user hands over, to convert, to show or to keep on the
//!   shelf, are read and written where they are.
//! - The language, the colours, the text size and the clock of Windows are
//!   only looked at and say nothing about the user.
//!
//! A new port follows the same pattern:
//!
//! 1. The feature module declares the trait, with a real implementation
//!    in `system.rs` and a fake in `fake.rs`. The fake module is compiled
//!    for tests and dev builds only.
//! 2. Making the real implementation does nothing; only its methods reach
//!    Windows.
//! 3. The fake is a handle that can be cloned: the code under test owns
//!    one clone and the test keeps the other to set the scene and to look
//!    at what was asked.
//! 4. The port gets a field in [`Ports`] and in [`Fakes`], a line in each
//!    of the functions below that fill them, and a line in the guard that
//!    keeps the real one out of tests.

#[cfg(test)]
mod guard;

#[cfg(feature = "dev")]
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

use crate::ai::link::Roots;
use crate::appicons::{SystemIcons, system::MakeFetch};
use crate::autostart::{RunKey, SystemRunKey};
use crate::calls::mirror::{Camera, SystemCamera};
use crate::calls::port::{Port as Calls, SystemCalls};
use crate::children::{Children, SystemChildren};
use crate::clipboard::port::{Port as Clipboard, SystemClipboard};
use crate::explorer_menu::{Classes, SystemClasses};
use crate::fullscreen::{Screen, SystemScreen};
use crate::hotkeys::{Hotkeys, SystemHotkeys};
use crate::live_view::port::{LiveView, SystemLiveView};
use crate::mail::port::{Dial, SystemDial};
use crate::mcp::http::Gate;
use crate::media::listening::{Listening, SystemListening};
use crate::media::players::{Players, SystemPlayers};
use crate::net::Fetcher;
use crate::notifications::inbox::{Inbox, SystemInbox};
use crate::opener::{Opener, SystemOpener};
use crate::phone::sharing::{Sharing, SystemSharing};
use crate::platform::http::WinHttpFetcher;
use crate::platform::service_window::Handle;
use crate::profile::{Kind, Profile};
use crate::shelf::carry::{Carry, SystemCarry};
use crate::smart::document::{OpenDocument, SystemDocument};
use crate::smart::downloads::{Downloads, SystemDownloads};
use crate::smart::front::{Front, SystemFront};
use crate::sound::{Sound, SystemSound};
use crate::system::dimmer::{Dimmer, SystemDimmer};
use crate::system::installed::{Installed, SystemInstalled};
use crate::system::meters::{Meters, SystemMeters};
use crate::tray::{ShellTray, Tray};

/// The outside world as one instance of the app sees it. A port in an
/// `Arc` is one that worker threads ask.
pub struct Ports {
    pub tray: Box<dyn Tray>,
    pub hotkeys: Box<dyn Hotkeys>,
    pub screen: Box<dyn Screen>,
    pub run_key: Box<dyn RunKey>,
    pub classes: Box<dyn Classes>,
    pub clipboard: Box<dyn Clipboard>,
    pub sound: Box<dyn Sound>,
    pub players: Box<dyn Players>,
    pub listening: Box<dyn Listening>,
    pub inbox: Box<dyn Inbox>,
    pub dimmer: Box<dyn Dimmer>,
    pub meters: Box<dyn Meters>,
    pub installed: Arc<dyn Installed>,
    pub icons: Arc<MakeFetch>,
    pub opener: Arc<dyn Opener>,
    pub calls: Box<dyn Calls>,
    pub live_view: Box<dyn LiveView>,
    pub camera: Box<dyn Camera>,
    pub front: Arc<dyn Front>,
    pub document: Arc<dyn OpenDocument>,
    pub downloads: Arc<dyn Downloads>,
    pub network: Arc<dyn Fetcher + Send + Sync>,
    pub sharing: Box<dyn Sharing>,
    pub children: Arc<dyn Children>,
    pub carry: Box<dyn Carry>,
    /// Where the AI tools of the user keep their settings.
    pub ai_tools: Roots,
    /// The way from the address for those tools to the panel.
    pub ai_gate: Gate,
    pub dial: Arc<dyn Dial>,
    /// Where the program stands that an update replaces, and beside which
    /// it puts its files. `None` when Windows would not say.
    pub program: Option<PathBuf>,
    /// The other ends of the fakes, when the ports are fakes.
    #[cfg(feature = "dev")]
    pub fakes: Option<Fakes>,
}

impl Ports {
    /// The ports for a profile. `window` is the service window, to which
    /// Windows reports for the real ports.
    pub fn for_profile(profile: &Profile, window: Handle) -> Self {
        match profile.kind() {
            Kind::User => Self::system(profile, window),
            #[cfg(feature = "dev")]
            Kind::Test => Self::fake(profile),
        }
    }

    fn system(profile: &Profile, window: Handle) -> Self {
        Self {
            tray: Box::new(ShellTray::new(window)),
            hotkeys: Box::new(SystemHotkeys::new(window)),
            screen: Box::new(SystemScreen::new(window)),
            run_key: Box::new(SystemRunKey),
            classes: Box::new(SystemClasses),
            clipboard: Box::new(SystemClipboard::new(window)),
            sound: Box::new(SystemSound::default()),
            players: Box::new(SystemPlayers::default()),
            listening: Box::new(SystemListening::default()),
            inbox: Box::new(SystemInbox),
            dimmer: Box::new(SystemDimmer::default()),
            meters: Box::new(SystemMeters::new(window)),
            installed: Arc::new(SystemInstalled),
            icons: SystemIcons::maker(),
            opener: Arc::new(SystemOpener),
            calls: Box::new(SystemCalls::default()),
            live_view: Box::new(SystemLiveView::default()),
            camera: Box::new(SystemCamera),
            front: Arc::new(SystemFront),
            document: Arc::new(SystemDocument),
            downloads: Arc::new(SystemDownloads),
            network: Arc::new(WinHttpFetcher),
            sharing: Box::new(SystemSharing),
            children: Arc::new(SystemChildren),
            carry: Box::new(SystemCarry),
            ai_tools: Roots::from_env(),
            ai_gate: Gate::of(profile),
            dial: Arc::new(SystemDial),
            program: std::env::current_exe().ok(),
            #[cfg(feature = "dev")]
            fakes: None,
        }
    }

    #[cfg(feature = "dev")]
    fn fake(profile: &Profile) -> Self {
        let data = profile.data_dir();
        let fakes = Fakes::new(data);
        Self {
            tray: Box::new(fakes.tray.clone()),
            hotkeys: Box::new(fakes.hotkeys.clone()),
            screen: Box::new(fakes.screen.clone()),
            run_key: Box::new(fakes.run_key.clone()),
            classes: Box::new(fakes.classes.clone()),
            clipboard: Box::new(fakes.clipboard.clone()),
            sound: Box::new(fakes.sound.clone()),
            players: Box::new(fakes.players.clone()),
            listening: Box::new(fakes.listening.clone()),
            inbox: Box::new(fakes.inbox.clone()),
            dimmer: Box::new(fakes.dimmer.clone()),
            meters: Box::new(fakes.meters.clone()),
            installed: Arc::new(fakes.installed.clone()),
            icons: fakes.icons.maker(),
            opener: Arc::new(fakes.opener.clone()),
            calls: Box::new(fakes.calls.clone()),
            live_view: Box::new(fakes.live_view.clone()),
            camera: Box::new(fakes.camera.clone()),
            front: Arc::new(fakes.front.clone()),
            document: Arc::new(fakes.document.clone()),
            downloads: Arc::new(fakes.downloads.clone()),
            network: Arc::new(fakes.network.clone()),
            sharing: Box::new(fakes.sharing.clone()),
            children: Arc::new(fakes.children.clone()),
            carry: Box::new(fakes.carry.clone()),
            ai_tools: Roots::below(data),
            ai_gate: Gate::of(profile),
            dial: Arc::new(fakes.dial.clone()),
            program: Some(data.join(FAKE_PROGRAM)),
            fakes: Some(fakes),
        }
    }
}

/// Below a test profile: the program that an update replaces, and the
/// files that the fake internet answers with when no test wrote a script.
#[cfg(feature = "dev")]
pub const FAKE_PROGRAM: &str = r"program\notch.exe";
#[cfg(feature = "dev")]
pub const FAKE_SERVER: &str = "server";

/// The fakes behind the ports of a test profile, for the dev tooling and
/// the tests to set the scene with and to look at afterwards.
#[cfg(feature = "dev")]
#[derive(Clone)]
pub struct Fakes {
    pub tray: crate::tray::fake::FakeTray,
    pub hotkeys: crate::hotkeys::fake::FakeHotkeys,
    pub screen: crate::fullscreen::fake::FakeScreen,
    pub run_key: crate::autostart::fake::FakeRunKey,
    pub classes: crate::explorer_menu::fake::FakeClasses,
    pub clipboard: crate::clipboard::port::fake::FakePort,
    pub sound: crate::sound::fake::FakeSound,
    pub players: crate::media::players::fake::FakePlayers,
    pub listening: crate::media::listening::fake::FakeListening,
    pub inbox: crate::notifications::inbox::fake::FakeInbox,
    pub dimmer: crate::system::dimmer::fake::FakeDimmer,
    pub meters: crate::system::meters::fake::FakeMeters,
    pub installed: crate::system::installed::fake::FakeInstalled,
    pub icons: crate::appicons::fake::FakeIcons,
    pub opener: crate::opener::fake::FakeOpener,
    pub calls: crate::calls::port::fake::FakeCalls,
    pub live_view: crate::live_view::port::fake::FakeLiveView,
    pub camera: crate::calls::mirror::fake::FakeCamera,
    pub front: crate::smart::front::fake::FakeFront,
    pub document: crate::smart::document::fake::FakeDocument,
    pub downloads: crate::smart::downloads::fake::FakeDownloads,
    pub network: crate::net::testing::FakeFetcher,
    pub sharing: crate::phone::sharing::fake::FakeSharing,
    pub children: crate::children::fake::FakeChildren,
    pub carry: crate::shelf::carry::fake::FakeCarry,
    pub dial: crate::mail::port::fake::FakeDial,
}

#[cfg(feature = "dev")]
impl Fakes {
    /// Fakes that keep what has to be on the disk below `data`.
    fn new(data: &Path) -> Self {
        Self {
            tray: Default::default(),
            hotkeys: Default::default(),
            screen: Default::default(),
            run_key: Default::default(),
            classes: Default::default(),
            clipboard: Default::default(),
            sound: Default::default(),
            players: Default::default(),
            listening: Default::default(),
            inbox: Default::default(),
            dimmer: Default::default(),
            meters: Default::default(),
            installed: Default::default(),
            icons: Default::default(),
            opener: Default::default(),
            calls: Default::default(),
            live_view: Default::default(),
            camera: Default::default(),
            front: Default::default(),
            document: Default::default(),
            downloads: crate::smart::downloads::fake::FakeDownloads::new(data),
            network: crate::net::testing::FakeFetcher::serving(&data.join(FAKE_SERVER)),
            sharing: crate::phone::sharing::fake::FakeSharing::new(data),
            children: Default::default(),
            carry: Default::default(),
            dial: Default::default(),
        }
    }
}
