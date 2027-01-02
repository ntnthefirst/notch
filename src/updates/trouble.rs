//! What can go wrong, as the settings tell it.

use super::Version;
use crate::net::{FetchError, FollowError};
use crate::strings::Text;

/// Why there is no answer, or no new version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// GitHub cannot be reached.
    Offline,
    /// GitHub has no release, or none that everybody may see.
    NoRelease,
    /// GitHub takes no more questions for now.
    Refused,
    /// The answer is not what it should be.
    Strange,
    /// The file is not the one GitHub describes, or no program for this PC.
    Damaged,
    /// Notch may not write in the folder it runs from.
    NoAccess,
    /// The new version could not be written down.
    Disk,
    /// The new version could not get its place. This one still has it.
    NotPlaced,
    /// The new version did not run, and the old one is back.
    FellBack(Version),
    /// The same, and the old one could not get its name back.
    Misplaced,
}

impl Trouble {
    /// The sentence, with `{}` where the version goes.
    pub const fn text(self) -> Text {
        match self {
            Self::Offline => Text::UpdateOffline,
            Self::NoRelease => Text::UpdateNoRelease,
            Self::Refused => Text::UpdateRefused,
            Self::Strange => Text::UpdateStrange,
            Self::Damaged => Text::UpdateDamaged,
            Self::NoAccess => Text::UpdateNoAccess,
            Self::Disk => Text::UpdateDisk,
            Self::NotPlaced => Text::UpdateNotPlaced,
            Self::FellBack(_) => Text::UpdateFellBack,
            Self::Misplaced => Text::UpdateMisplaced,
        }
    }

    /// Whether the user can go on by hand, from the page with the releases.
    pub const fn offers_page(self) -> bool {
        match self {
            Self::NoAccess | Self::Damaged | Self::NotPlaced => true,
            Self::FellBack(_) | Self::Misplaced => true,
            Self::Offline | Self::NoRelease | Self::Refused | Self::Strange | Self::Disk => false,
        }
    }
}

impl From<FollowError> for Trouble {
    fn from(error: FollowError) -> Self {
        match error {
            FollowError::Fetch(FetchError::TooLarge)
            | FollowError::Redirect
            | FollowError::TooManyRedirects => Self::Strange,
            FollowError::Fetch(_) => Self::Offline,
        }
    }
}
