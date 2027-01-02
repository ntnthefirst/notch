//! Versions of Notch: looking on GitHub whether there is a newer one, and
//! putting it in the place of this one when the user asks for that.
//!
//! What looking and fetching go through:
//!
//! - [`source`] says where the releases are and which servers are asked.
//! - [`release`] reads what GitHub says about the last one. Every field is
//!   checked, and a file without a SHA-256 is never installed.
//! - [`schedule`] says when Notch looks by itself, and [`record`] keeps
//!   what came of it for the next time the app runs.
//! - [`fetch`] asks, and brings the new program in.
//!
//! What installing goes through, in this order:
//!
//! 1. [`fetch`] writes the new program to a file of its own beside this
//!    one. Nobody else can change or move that file while it is held. Its
//!    size, its SHA-256 and its kind are checked as they are on the disk.
//! 2. [`place`] gives this program another name and the new one its name.
//!    Windows lets a program that runs be renamed, not replaced.
//! 3. The app ends the way it always does, so everything is written.
//! 4. [`relay`] starts the new version and waits for it to report that it
//!    runs. When it does not, the old program gets its name back and the
//!    app goes on in the process that never stopped.
//! 5. The new version removes the old program once that has ended.
//!
//! The path of the program never changes, so whatever starts Notch by it
//! goes on working. Every file made here has a name nobody else gives a
//! file, see [`place::Names`], and only such files are ever removed.
//!
//! The tools for AI programs cannot see or start any of this: nothing in
//! `src/mcp` or `src/ipc` knows this module.

pub mod fetch;
pub mod notes;
pub mod place;
pub mod program;
pub mod record;
pub mod relay;
pub mod release;
pub mod schedule;
pub mod source;
#[cfg(any(test, feature = "dev"))]
pub mod testing;
pub mod trouble;
mod version;

pub use trouble::Trouble;
pub use version::{OWN, Version};

#[cfg(test)]
mod tests {
    use crate::testing::sources::{root, sources};

    #[test]
    fn nothing_that_a_tool_or_a_helper_reaches_knows_of_updates() {
        for folder in ["mcp", "ipc", "ai", "app/ai", "pages/ai"] {
            let files = sources(&root().join("src").join(folder));
            assert!(!files.is_empty(), "{folder}");
            for (name, text) in files {
                assert!(!text.contains("updates::"), "{folder}/{name}");
                assert!(!text.contains("Ask::Restart"), "{folder}/{name}");
            }
        }
    }
}
