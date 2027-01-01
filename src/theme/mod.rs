//! Design tokens. Drawing and layout code takes every colour, size and curve
//! parameter from here, so the whole panel changes in one place.
//!
//! Each area of the design has its own file in this module.

pub mod accessibility;
pub mod ai;
pub mod ai_page;
pub mod appicons;
pub mod brand;
pub mod bubble;
pub mod calendar;
pub mod calendar_page;
pub mod calls;
pub mod clipboard;
pub mod clipboard_page;
pub mod clock;
pub mod color;
pub mod convert;
pub mod days;
pub mod downloads;
pub mod edit;
pub mod focus;
#[cfg(feature = "dev")]
pub mod gallery;
pub mod glass;
pub mod handover;
pub mod home;
pub mod icons;
pub mod kit;
pub mod live_view;
pub mod mail;
pub mod mcp_http;
pub mod media;
pub mod media_page;
pub mod motion;
pub mod net;
pub mod notes;
pub mod notifications;
pub mod pages;
pub mod palette;
pub mod panel;
pub mod phone;
pub mod reveal;
#[cfg(feature = "dev")]
pub mod sample;
#[cfg(feature = "dev")]
pub mod scene;
pub mod settings_window;
#[cfg(feature = "dev")]
pub mod sheet;
pub mod shelf;
pub mod shell;
pub mod small;
pub mod smart;
pub mod system;
pub mod title_bar;
pub mod tray;
pub mod tray_page;
pub mod updates;
pub mod widgets;
// `type` is a keyword, so the module takes the name of the trade.
#[path = "type.rs"]
pub mod typography;

pub use color::Color;
pub use palette::Palette;
pub use typography::TextStyle;
