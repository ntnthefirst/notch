//! The choice between Windows and the fakes: a test profile never gets
//! Windows, whatever is asked of its ports.

use std::path::Path;

use notch::autostart::{Autostart, VALUE_NAME};
use notch::explorer_menu::{ExplorerMenu, Status};
use notch::hotkeys::Action;
use notch::ports::Ports;
use notch::profile::Profile;
use notch::settings::shortcut::Shortcut;
use notch::storage::DataDir;
use notch::strings::Lang;
use notch::tray::{Look, Taskbar};

use crate::support::{on_hidden_desktop, service_window};

#[test]
fn a_test_profile_reaches_only_the_fakes() {
    on_hidden_desktop(|| {
        let window = service_window("ports-test");
        let profile = Profile::test(Path::new("target/test-data/ports"));

        let mut ports = Ports::for_profile(&profile, window.handle());
        let fakes = ports.fakes.clone().unwrap();

        let look = Look {
            taskbar: Taskbar::Dark,
            tooltip: "Notch",
        };
        ports.tray.add(&look).unwrap();
        assert_eq!(fakes.tray.icon(), Some(look));

        ports
            .hotkeys
            .register(Action::Toggle, Shortcut::TOGGLE)
            .unwrap();
        assert_eq!(
            fakes.hotkeys.registered(),
            [(Action::Toggle, Shortcut::TOGGLE)]
        );

        ports.screen.listen();
        assert!(fakes.screen.is_listening());

        let mut autostart = Autostart::new(ports.run_key, Path::new(r"C:\Apps\notch.exe"));
        autostart.switch(true).unwrap();
        assert!(fakes.run_key.value(VALUE_NAME).is_some());
        autostart.switch(false).unwrap();
        assert_eq!(fakes.run_key.value(VALUE_NAME), None);

        let data = DataDir::new(Path::new(env!("CARGO_TARGET_TMPDIR")).join("ports-menu"));
        let exe = Path::new(r"C:\Apps\notch.exe");
        let mut menu = ExplorerMenu::new(ports.classes, data, exe);
        menu.enable(Lang::Nl).unwrap();
        assert_eq!(menu.status(Lang::Nl), Ok(Status::On));
        assert!(fakes.classes.key(r"*\shell\Notch.Keep").is_some());
        menu.disable().unwrap();
        assert!(fakes.classes.paths().is_empty());
    });
}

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
