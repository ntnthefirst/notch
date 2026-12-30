//! The real classes: `Software\Classes` of the signed-in user.

use super::{Classes, Contents};
use crate::platform::{registry_keys, registry_value};

/// Where Windows keeps the file classes of the signed-in user. The key
/// exists in every user profile. What is written here is for this user
/// only and needs no rights beyond the user's own.
const CLASSES: &str = r"Software\Classes";

/// The classes of the signed-in user. Making this value changes nothing;
/// only its methods reach the registry.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClasses;

/// The path of a key below the root of the signed-in user.
fn path(key: &str) -> String {
    format!(r"{CLASSES}\{key}")
}

impl Classes for SystemClasses {
    fn look(&self, key: &str) -> Result<Option<Contents>, u32> {
        let found = registry_keys::look(&path(key))?;
        Ok(found.map(|found| Contents {
            values: found.values,
            subkeys: found.subkeys,
        }))
    }

    fn create(&mut self, key: &str) -> Result<bool, u32> {
        registry_keys::create(&path(key))
    }

    fn write(&mut self, key: &str, name: &str, text: &str) -> Result<(), u32> {
        registry_value::write_text(&path(key), name, text)
    }

    fn remove_value(&mut self, key: &str, name: &str) -> Result<(), u32> {
        registry_value::remove_value(&path(key), name)
    }

    fn remove_empty(&mut self, key: &str) -> Result<(), u32> {
        registry_keys::remove_empty(&path(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_lies_below_the_classes_of_the_user() {
        assert_eq!(
            path(r"*\shell\Notch.Keep"),
            r"Software\Classes\*\shell\Notch.Keep"
        );
    }

    #[test]
    fn a_key_nobody_made_is_not_there() {
        // Reads only. The methods that write are never called in a test.
        let key = format!(r"*\shell\Notch.UnitTest.NotThere.{}", std::process::id());
        assert_eq!(SystemClasses.look(&key), Ok(None));
    }
}
