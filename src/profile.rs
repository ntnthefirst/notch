//! Where an instance keeps its data and which system-wide names it claims.
//!
//! The user's profile lives under the local app data folder. A test profile
//! (dev builds only) lives in a folder of its own and claims different names,
//! so it can never collide with, or be mistaken for, the user's instance.

use std::path::{Path, PathBuf};

const DATA_FOLDER: &str = "Notch";
// "Local\" scopes the mutex to the signed-in session: each user gets a notch.
const USER_MUTEX: &str = "Local\\Notch.Instance";
const USER_WINDOW_CLASS: &str = "Notch.Shell";
const USER_PIPE: &str = "Notch.Ipc";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    User,
    #[cfg(feature = "dev")]
    Test,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    kind: Kind,
    data_dir: PathBuf,
    mutex_name: String,
    window_class: String,
    pipe_name: String,
}

impl Profile {
    /// The profile of the signed-in user, given their local app data folder.
    pub fn user(local_app_data: &Path) -> Self {
        Self {
            kind: Kind::User,
            data_dir: local_app_data.join(DATA_FOLDER),
            mutex_name: USER_MUTEX.to_owned(),
            window_class: USER_WINDOW_CLASS.to_owned(),
            pipe_name: USER_PIPE.to_owned(),
        }
    }

    /// An isolated profile that keeps everything in `dir`.
    #[cfg(feature = "dev")]
    pub fn test(dir: &Path) -> Self {
        let tag = folder_tag(dir);
        Self {
            kind: Kind::Test,
            data_dir: dir.to_owned(),
            mutex_name: format!("Local\\Notch.Test.{tag}"),
            window_class: format!("Notch.Test.{tag}"),
            pipe_name: format!("Notch.Test.{tag}.Ipc"),
        }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Name of the mutex that keeps a profile to one running instance.
    pub fn mutex_name(&self) -> &str {
        &self.mutex_name
    }

    /// Window class of the panel, also how another instance finds it.
    pub fn window_class(&self) -> &str {
        &self.window_class
    }

    /// Name of the pipe on which helper processes reach the running panel.
    /// It is not a full path yet: [`crate::ipc::endpoint`] makes one of it.
    pub fn pipe_name(&self) -> &str {
        &self.pipe_name
    }
}

/// A short stable tag for a folder. Two spellings of the same Windows path
/// (case, slash direction) give the same tag.
#[cfg(feature = "dev")]
fn folder_tag(dir: &Path) -> String {
    let normalised = dir.to_string_lossy().to_lowercase().replace('/', "\\");
    // FNV-1a: tiny, stable across runs and good enough to tell folders apart.
    let hash = normalised
        .trim_end_matches('\\')
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_profile_sits_in_local_app_data() {
        let profile = Profile::user(Path::new(r"C:\Users\someone\AppData\Local"));
        assert_eq!(profile.kind(), Kind::User);
        assert_eq!(
            profile.data_dir(),
            Path::new(r"C:\Users\someone\AppData\Local\Notch")
        );
        assert_eq!(profile.mutex_name(), "Local\\Notch.Instance");
        assert_eq!(profile.window_class(), "Notch.Shell");
        assert_eq!(profile.pipe_name(), "Notch.Ipc");
    }

    #[cfg(feature = "dev")]
    mod dev {
        use super::*;

        #[test]
        fn a_test_profile_keeps_its_data_in_its_own_folder() {
            let profile = Profile::test(Path::new(r"C:\temp\notch-a"));
            assert_eq!(profile.kind(), Kind::Test);
            assert_eq!(profile.data_dir(), Path::new(r"C:\temp\notch-a"));
        }

        #[test]
        fn a_test_profile_never_claims_the_user_names() {
            let user = Profile::user(Path::new(r"C:\data"));
            let test = Profile::test(Path::new(r"C:\data\Notch"));
            assert_ne!(test.mutex_name(), user.mutex_name());
            assert_ne!(test.window_class(), user.window_class());
            assert_ne!(test.pipe_name(), user.pipe_name());
        }

        #[test]
        fn different_folders_claim_different_names() {
            let a = Profile::test(Path::new(r"C:\temp\a"));
            let b = Profile::test(Path::new(r"C:\temp\b"));
            assert_ne!(a.mutex_name(), b.mutex_name());
            assert_ne!(a.window_class(), b.window_class());
            assert_ne!(a.pipe_name(), b.pipe_name());
        }

        #[test]
        fn spellings_of_one_folder_claim_the_same_names() {
            let a = Profile::test(Path::new(r"C:\Temp\Profile"));
            let b = Profile::test(Path::new("c:/temp/profile/"));
            assert_eq!(a.mutex_name(), b.mutex_name());
            assert_eq!(a.window_class(), b.window_class());
            assert_eq!(a.pipe_name(), b.pipe_name());
        }
    }
}
