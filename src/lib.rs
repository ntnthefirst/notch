//! Notch: a light panel at the top edge of the screen, for Windows.
//!
//! Pure logic (parsing, layout, geometry) lives apart from the Windows calls
//! in [`platform`], so it can be tested without a window.

pub mod accessibility;
pub mod accounts;
pub mod ai;
pub mod app;
pub mod appicons;
pub mod autostart;
pub mod brand;
pub mod calendar;
pub mod calls;
pub mod children;
pub mod cli;
pub mod clipboard;
pub mod convert;
#[cfg(feature = "dev")]
pub mod dev;
pub mod edit;
pub mod explorer_menu;
pub mod focus;
pub mod fullscreen;
pub mod geometry;
pub mod goto;
pub mod handover;
pub mod hex;
pub mod hotkeys;
pub mod icons;
pub mod ipc;
pub mod json;
pub mod live_view;
pub mod look;
pub mod mail;
pub mod mcp;
pub mod media;
pub mod motion;
pub mod net;
pub mod notes;
pub mod notifications;
pub mod opener;
pub mod pages;
pub mod panel;
pub mod phone;
pub mod platform;
pub mod ports;
pub mod profile;
pub mod qr;
pub mod render;
pub mod reveal;
pub mod settings;
pub mod settings_window;
pub mod shelf;
pub mod shell;
pub mod smart;
pub mod sound;
pub mod storage;
pub mod strings;
pub mod system;
#[cfg(test)]
mod testing;
pub mod theme;
pub mod tray;
pub mod ui;
pub mod updates;
pub mod widgets;
