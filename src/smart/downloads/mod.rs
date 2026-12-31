//! The folder with the downloads, and hearing that one has finished.
//!
//! Windows sits behind [`Downloads`]. A test profile gets a folder of its
//! own, so no test ever looks at what the user downloads. Watching is the
//! same for both: see [`Watch`].

mod arrivals;
#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;
mod watch;

pub use system::SystemDownloads;
pub use watch::{Found, Watch};

use std::path::{Path, PathBuf};

use crate::convert::format::Kind;

/// Where the downloads of the user are.
pub trait Downloads: Send + Sync {
    /// The folder the browser puts them in. `None` when Windows will not
    /// say.
    fn folder(&self) -> Option<PathBuf>;
}

/// Whether a finished download can be converted, as far as its name tells.
/// Nothing is read before the user asks for something.
pub fn is_convertible(path: &Path) -> bool {
    let extension = path.extension().and_then(|extension| extension.to_str());
    Kind::of(extension, &[]) != Kind::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_says_whether_there_is_something_to_convert_to() {
        for name in ["a.pdf", "a.PNG", "a.mp4", "a.docx"] {
            assert!(is_convertible(Path::new(name)), "{name}");
        }
        for name in ["a.exe", "a.zip", "a", ".pdf"] {
            assert!(!is_convertible(Path::new(name)), "{name}");
        }
    }
}
