//! The choice between Windows and the fakes, by the kind of profile. That
//! every port of a test profile is a fake is tested in `every_port`.

use std::path::Path;

use notch::hotkeys::Action;
use notch::ports::Ports;
use notch::profile::Profile;
use notch::settings::shortcut::Shortcut;

use crate::support::{on_hidden_desktop, service_window};

#[test]
fn two_test_profiles_do_not_share_their_fakes() {
    on_hidden_desktop(|| {
        let window = service_window("ports-apart");
        let profile = Profile::test(Path::new("target/test-data/ports"));
        let mut first = Ports::for_profile(&profile, window.handle());
        let second = Ports::for_profile(&profile, window.handle());

        first
            .hotkeys
            .register(Action::Toggle, Shortcut::TOGGLE)
            .unwrap();

        assert!(second.fakes.unwrap().hotkeys.registered().is_empty());
    });
}

#[test]
fn the_profile_of_the_user_gets_windows_and_making_the_ports_touches_nothing() {
    on_hidden_desktop(|| {
        let window = service_window("ports-user");
        let profile = Profile::user(Path::new("target/test-data/ports"));

        // Made and dropped, never used: making a real port asks nothing
        // of Windows, and no method of one is called here.
        let ports = Ports::for_profile(&profile, window.handle());

        assert!(ports.fakes.is_none());
    });
}
