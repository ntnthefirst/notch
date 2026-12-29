//! What the disk says about a kept file. Looking is all this does.

use std::fs;
use std::path::Path;

use super::model::Facts;

/// Whether something is at `path`, and what. `None` means it cannot be
/// found right now: deleted, moved, or on a drive that is not connected.
///
/// A path on a network share that does not answer can take seconds, so
/// call this away from the thread that draws.
pub fn look(path: &Path) -> Option<Facts> {
    let found = fs::metadata(path).ok()?;
    let folder = found.is_dir();
    Some(Facts {
        folder,
        size: (!folder).then_some(found.len()),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::storage::testing::TestDir;

    #[test]
    fn a_file_has_a_size_and_a_folder_has_none() {
        let dir = TestDir::new("shelf-look");
        let file = dir.path().join("five.txt");
        fs::write(&file, b"12345").unwrap();

        let facts = look(&file).unwrap();
        assert!(!facts.folder);
        assert_eq!(facts.size, Some(5));

        let facts = look(dir.path()).unwrap();
        assert!(facts.folder);
        assert_eq!(facts.size, None);
    }

    #[test]
    fn nothing_is_found_where_nothing_is() {
        let dir = TestDir::new("shelf-look-missing");
        assert_eq!(look(&dir.path().join("gone.txt")), None);
    }

    #[test]
    fn looking_leaves_the_file_as_it_was() {
        let dir = TestDir::new("shelf-look-untouched");
        let file = dir.path().join("kept.txt");
        fs::write(&file, b"as it was").unwrap();
        let before = fs::metadata(&file).unwrap().modified().unwrap();

        look(&file);
        assert_eq!(fs::read(&file).unwrap(), b"as it was");
        assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), before);
    }
}
