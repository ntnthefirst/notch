//! What the user can set, and how it is kept on disk.
//!
//! [`Settings`] is the typed model. It is made of sections, one file each
//! in this folder, and every section is a list of fields with a default.
//! [`Document`] is the settings file as a whole: the settings this version
//! knows plus everything else that was in the file, which is written back
//! untouched. [`store`] reads and writes it in the data folder.
//!
//! Reading forgives. A key that is missing, has the wrong type or holds a
//! value the setting does not allow falls back to its default, on its own;
//! the rest of the file still counts.
//!
//! To add a section: write `src/settings/<name>.rs` with a `section!`
//! block, declare the module below, and add one line to `sections!`.
//! Nothing else has to change, and old files need no migration for it.

#[macro_use]
mod section;

pub mod appearance;
pub mod calendar;
pub mod clipboard;
mod document;
pub mod focus;
pub mod general;
pub mod home;
pub mod mail;
mod migrate;
pub mod notifications;
pub mod pages;
pub mod shortcut;
pub mod shortcuts;
pub mod store;
pub mod updates;

use crate::json::Object;

pub use document::Document;
pub use migrate::CURRENT_VERSION;
pub use section::{Section, Stored};

/// Lists the sections. For each `name: Type` there is a module `name`
/// holding the section `Type` and its `Field` enum.
macro_rules! sections {
    ($($field:ident: $section:ident,)+) => {
        /// Everything the user can set.
        #[derive(Clone, Debug, Default, PartialEq, Eq)]
        pub struct Settings {
            $(pub $field: $field::$section,)+
        }

        /// One setting, named by its section and its field.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Change {
            $($section($field::Field),)+
        }

        impl Settings {
            /// Reads the settings out of a settings file. Whatever is
            /// missing or unusable in it is the default.
            pub fn read(file: &Object) -> Self {
                Self {
                    $($field: section::read_from(file),)+
                }
            }

            /// Writes every setting into a settings file. Keys the file
            /// holds beyond these stay as they are.
            pub fn write(&self, file: &mut Object) {
                $(section::write_into(&self.$field, file);)+
            }
        }

        /// The settings that differ between `old` and `new`, so that each
        /// can be applied at once and nothing else is touched.
        pub fn diff(old: &Settings, new: &Settings) -> Vec<Change> {
            let mut changes = Vec::new();
            $(
                let fields = old.$field.changed(&new.$field);
                changes.extend(fields.into_iter().map(Change::$section));
            )+
            changes
        }
    };
}

sections! {
    general: General,
    shortcuts: Shortcuts,
    appearance: Appearance,
    pages: Pages,
    home: Home,
    notifications: Notifications,
    focus: Focus,
    mail: Mail,
    updates: Updates,
    clipboard: Clipboard,
    calendar: Calendar,
}

#[cfg(test)]
mod diff_tests;
#[cfg(test)]
mod tests;
