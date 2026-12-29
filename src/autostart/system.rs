//! The real list: the `Run` key of the signed-in user.

use super::RunKey;
use crate::platform::registry_value;

/// Where Windows keeps the programs it starts for the signed-in user. The
/// key exists in every user profile.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// The `Run` key of the signed-in user. Making this value changes nothing;
/// only its methods reach the registry.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemRunKey;

impl RunKey for SystemRunKey {
    fn read(&self, name: &str) -> Result<Option<String>, u32> {
        registry_value::read_text(RUN_KEY, name)
    }

    fn write(&mut self, name: &str, command: &str) -> Result<(), u32> {
        registry_value::write_text(RUN_KEY, name, command)
    }

    fn remove(&mut self, name: &str) -> Result<(), u32> {
        registry_value::remove_value(RUN_KEY, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_nobody_uses_is_not_listed() {
        // Reads only. The methods that write are never called in a test.
        let name = format!("Notch.UnitTest.NotListed.{}", std::process::id());
        assert_eq!(SystemRunKey.read(&name), Ok(None));
    }
}
