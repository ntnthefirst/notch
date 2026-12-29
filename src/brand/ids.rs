//! The numbers under which the icons are stored in the program file.
//!
//! The build script reads this file too, so the numbers it stores the
//! icons under are the numbers the app asks for.

/// The app icon. It has the lowest number, because Explorer shows the
/// first icon of a program file.
pub const APP_ICON: u16 = 1;
/// The tray icon for a light taskbar: the mark in dark ink.
pub const TRAY_LIGHT_ICON: u16 = 2;
/// The tray icon for a dark taskbar: the mark in white.
pub const TRAY_DARK_ICON: u16 = 3;
