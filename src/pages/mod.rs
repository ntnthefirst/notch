//! The pages of the open panel, what the small notch shows, and the host
//! that draws both and takes their input.
//!
//! A page draws itself with the kit in the rectangle it is given, from
//! models it is lent for the frame, and answers what the user does with
//! [`Effect`]s: plain data the app carries out later. It never calls
//! Windows. The [`Host`] owns the pages, their order, the strip they are
//! swiped along, the page switcher and the keyboard between them: the
//! window has it draw the small notch or the open panel and hands it the
//! input. `docs/pages.md` is the guide to building a page.

pub mod ai;
mod badge;
pub mod calendar;
pub mod calls;
pub mod clipboard;
pub mod context;
pub mod days;
pub mod drops;
pub mod effect;
pub mod focus;
pub mod format;
pub mod home;
pub mod host;
pub mod input;
pub mod layout;
pub mod mail;
pub mod media;
pub mod notes;
pub mod notice;
pub mod notifications;
pub mod page;
pub mod regional;
pub mod relevant;
#[cfg(feature = "dev")]
pub mod scenes;
pub mod shared;
pub mod small;
pub mod smart;
pub mod text;
pub mod tray;
pub mod typing;
pub mod widgets;

pub use clipboard::{ClipEffect, ClipModel};
pub use context::{AppMark, CalendarState, Context, Models, Sound, Wall};
pub use drops::{Carried, Hover};
pub use effect::{Copied, Effect, How, Link, Reply};
pub use home::HomeModel;
pub use host::{Between, Host};
pub use input::{Input, Loose, Wheel};
pub use mail::{MailEffect, MailModel};
pub use notes::{NotesEffect, NotesModel};
pub use notice::{ForApp, Notice, SmartEffect};
pub use page::{Drag, Page, PageId, Want, Wants, icon, title};
pub use shared::{ARTWORK, Place, SharedId};
pub use tray::{TrayEffect, TrayModel};
pub use typing::{TextEdit, Typing};
