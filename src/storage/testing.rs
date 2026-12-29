//! A folder of its own for each test that touches the disk. It lives under
//! `target/`, never in a real data folder, and is removed when the test ends.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use super::DataDir;

pub(crate) struct TestDir {
    path: PathBuf,
}

impl TestDir {
    /// `label` only makes the folder recognisable; the process id and a
    /// counter make it unique, so tests can run side by side.
    pub(crate) fn new(label: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-data")
            .join(format!("{label}-{}-{number}", std::process::id()));
        // What an earlier run with the same process id may have left.
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// A data folder inside this one. It does not exist until it is
    /// written to, like a real one on first start.
    pub(crate) fn data_dir(&self) -> DataDir {
        DataDir::new(self.path.join("data"))
    }

    /// The names of the files and folders directly in `folder`, sorted.
    pub(crate) fn names_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    pub(crate) fn file_names(&self) -> Vec<String> {
        Self::names_in(&self.path)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
