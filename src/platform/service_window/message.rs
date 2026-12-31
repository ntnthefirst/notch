//! The messages features subscribe to: those of Windows under the names
//! used here, and the app's own. Each of the app's own has one meaning, so
//! two features can never mistake each other's messages.

use windows::Win32::UI::WindowsAndMessaging::WM_APP;

/// The clipboard changed. Arrives once the clipboard port is
/// subscribed.
pub use windows::Win32::UI::WindowsAndMessaging::WM_CLIPBOARDUPDATE as CLIPBOARD_CHANGE;
/// Something asks the window to close. The window stays; whoever
/// subscribes ends the app in order.
pub use windows::Win32::UI::WindowsAndMessaging::WM_CLOSE as CLOSE;
/// The monitors changed: one came or went, or changed its size.
pub use windows::Win32::UI::WindowsAndMessaging::WM_DISPLAYCHANGE as DISPLAY_CHANGE;
/// Windows is signing the user out or shutting down. The first value
/// is not zero when it goes on; the process can be gone as soon as the
/// window has answered.
pub use windows::Win32::UI::WindowsAndMessaging::WM_ENDSESSION as END_SESSION;
/// A global shortcut was pressed. The first value is the number it
/// was registered under.
pub use windows::Win32::UI::WindowsAndMessaging::WM_HOTKEY as HOTKEY;
/// Windows has news about power: the plug, the battery, battery
/// saver, going to sleep or waking up. The first value says which.
pub use windows::Win32::UI::WindowsAndMessaging::WM_POWERBROADCAST as POWER;
/// A setting of Windows changed, such as the theme of the taskbar.
pub use windows::Win32::UI::WindowsAndMessaging::WM_SETTINGCHANGE as SETTING_CHANGE;
/// The clock of Windows was set, or its time zone changed.
pub use windows::Win32::UI::WindowsAndMessaging::WM_TIMECHANGE as TIME_CHANGE;
/// A timer of the window went off. The first value is its number.
pub use windows::Win32::UI::WindowsAndMessaging::WM_TIMER as TIMER;
/// The session of the user was locked, or moved to the screen of
/// another PC. Arrives while there is a registration of
/// [`session`](crate::platform::session). The first value says which.
pub use windows::Win32::UI::WindowsAndMessaging::WM_WTSSESSION_CHANGE as SESSION_CHANGE;

/// The shell reports a click or a key press on the tray icon.
pub const TRAY: u32 = WM_APP + 1;
/// The shell reports to the app bar registration, among other things
/// that a full-screen app opened or closed.
pub const APP_BAR: u32 = WM_APP + 2;
/// Another window came to the front.
pub const FOREGROUND: u32 = WM_APP + 3;
/// A helper process sent a request, which waits to be answered.
pub const REQUESTS: u32 = WM_APP + 4;
/// A worker of a part of the app has news. The first value is the
/// number of the part.
pub const PARTS: u32 = WM_APP + 5;
