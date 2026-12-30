//! Safe wrappers around the Windows calls the app needs. Unsafe code stays
//! in here, in [`crate::render`] and in the dev tooling, behind functions
//! that cannot be misused.

pub mod accessibility;
pub mod adapters;
#[cfg(test)]
pub mod alone;
pub mod app_bar;
pub mod app_icon;
pub mod app_launch;
pub mod app_packages;
pub mod apps;
pub mod artwork;
pub mod audio;
pub mod automation;
pub mod bitmap;
pub mod brightness;
pub mod clipboard;
pub mod codepage;
pub mod com;
pub mod consent_store;
pub mod dispatch;
pub mod display;
pub mod dragdrop;
pub mod event;
pub mod files;
pub mod focus;
pub mod folders;
pub mod foreground;
pub mod health;
pub mod hglobal;
pub mod hotkey;
pub mod http;
pub mod icon;
pub mod identity;
pub mod instance;
pub mod layered;
pub mod live_window;
pub mod locale;
pub mod loopback;
pub mod media_sessions;
pub mod message;
pub mod module;
pub mod notification_listener;
pub mod notify_icon;
pub mod office;
pub mod pdf;
pub mod picture;
pub mod png;
pub mod popup_menu;
pub mod power;
pub mod process;
pub mod protect;
pub mod px;
pub mod random;
pub mod rawinput;
pub mod registry;
pub mod registry_keys;
pub mod registry_value;
pub mod service_window;
pub mod shell_open;
pub mod sockets;
pub mod stream;
pub mod thumbnails;
pub mod time;
pub mod wide;
pub mod win_event;
pub mod window;
pub mod window_facts;
pub mod windows_list;

pub mod pipe;
#[cfg(test)]
pub mod scratch;
pub mod timezone;
pub mod transcode;
pub mod wic;
