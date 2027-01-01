//! A test profile never gets Windows: each of its ports is asked to do
//! something, and the fake that was handed out beside it has it on
//! record.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use notch::ai::link::Roots;
use notch::appicons::{AppIcons, AppIdentity};
use notch::autostart::{Autostart, VALUE_NAME};
use notch::calls::{NotRaised, WindowId};
use notch::children::Command;
use notch::explorer_menu::{ExplorerMenu, Status};
use notch::hotkeys::Action;
use notch::media::{Command as MediaCommand, SessionId};
use notch::net::{FetchError, HttpsUrl, Purpose, Request};
use notch::notifications::{Access, Demand};
use notch::phone::server::Config;
use notch::phone::session::Limits;
use notch::phone::token::Token;
use notch::platform::px::PxSize;
use notch::platform::window::WindowId as PanelId;
use notch::ports::{Fakes, Ports};
use notch::profile::Profile;
use notch::settings::shortcut::Shortcut;
use notch::shelf::carry::DragEnd;
use notch::smart::document::Program;
use notch::smart::downloads::Downloads;
use notch::storage::DataDir;
use notch::strings::Lang;
use notch::system::brightness::{Percent, Refusal};
use notch::system::dimmer::fake::Call as DimmerCall;
use notch::tray::{Look, Taskbar};

use crate::support::{on_hidden_desktop, service_window};

/// Long enough for a thread to answer; running out only ends a test that
/// hangs.
const PATIENCE: Duration = Duration::from_secs(120);

/// The ports of a test profile with a folder of its own, and their fakes.
fn ports(tag: &str) -> (Ports, Fakes) {
    let data = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("ports-{tag}"));
    let window = service_window(tag);
    let ports = Ports::for_profile(&Profile::test(&data), window.handle());
    let fakes = ports.fakes.clone().unwrap();
    (ports, fakes)
}

/// Names every port. A new one does not compile here until it is named,
/// which is the moment to add it to a test below.
#[test]
fn no_port_is_forgotten() {
    on_hidden_desktop(|| {
        let (ports, _) = ports("all");
        let Ports {
            // The desktop.
            tray: _,
            hotkeys: _,
            screen: _,
            run_key: _,
            classes: _,
            clipboard: _,
            carry: _,
            // Sound.
            sound: _,
            players: _,
            listening: _,
            // The PC.
            dimmer: _,
            meters: _,
            installed: _,
            icons: _,
            opener: _,
            children: _,
            // The user.
            inbox: _,
            calls: _,
            live_view: _,
            camera: _,
            front: _,
            document: _,
            downloads: _,
            ai_tools: _,
            ai_gate: _,
            // The network.
            network: _,
            sharing: _,
            dial: _,
            program: _,
            fakes,
        } = ports;
        assert!(fakes.is_some());
    });
}

#[test]
fn the_desktop_is_a_fake() {
    on_hidden_desktop(|| {
        let (mut ports, fakes) = ports("desktop");
        let look = Look {
            taskbar: Taskbar::Dark,
            tooltip: "Notch",
        };
        ports.tray.add(&look).unwrap();
        assert_eq!(fakes.tray.icon(), Some(look));

        let toggle = (Action::Toggle, Shortcut::TOGGLE);
        ports.hotkeys.register(toggle.0, toggle.1).unwrap();
        assert_eq!(fakes.hotkeys.registered(), [toggle]);

        ports.screen.listen();
        assert!(fakes.screen.is_listening());

        ports.clipboard.write(&[]).unwrap();
        assert_eq!(fakes.clipboard.written().len(), 1);

        fakes.carry.end_with(DragEnd::Linked);
        assert_eq!(ports.carry.carry(&[], None), DragEnd::Linked);
        assert_eq!(fakes.carry.carried().len(), 1);
    });
}

#[test]
fn the_registry_is_a_fake() {
    on_hidden_desktop(|| {
        let (ports, fakes) = ports("registry");
        let exe = Path::new(r"C:\Apps\notch.exe");
        let mut autostart = Autostart::new(ports.run_key, exe);
        autostart.switch(true).unwrap();
        assert!(fakes.run_key.value(VALUE_NAME).is_some());
        autostart.switch(false).unwrap();
        assert_eq!(fakes.run_key.value(VALUE_NAME), None);

        let data = DataDir::new(Path::new(env!("CARGO_TARGET_TMPDIR")).join("ports-menu"));
        let mut menu = ExplorerMenu::new(ports.classes, data, exe);
        menu.enable(Lang::Nl).unwrap();
        assert_eq!(menu.status(Lang::Nl), Ok(Status::On));
        assert!(fakes.classes.key(r"*\shell\Notch.Keep").is_some());
        menu.disable().unwrap();
        assert!(fakes.classes.paths().is_empty());
    });
}

#[test]
fn the_document_and_the_downloads_are_fakes() {
    on_hidden_desktop(|| {
        let (ports, fakes) = ports("files");
        let file = Path::new(r"C:\Sample\a.docx");
        fakes.document.put(Ok(file.to_owned()));
        assert_eq!(ports.document.find(Program::Word), Ok(file.to_owned()));
        assert_eq!(fakes.document.asked(), [Program::Word]);

        let folder = ports.downloads.folder().unwrap();
        assert!(folder.starts_with(env!("CARGO_TARGET_TMPDIR")));
        assert_eq!(fakes.downloads.folder(), Some(folder));
    });
}

#[test]
fn sound_is_a_fake() {
    on_hidden_desktop(|| {
        let (mut ports, fakes) = ports("sound");
        // Nothing is plugged in until a script says so.
        assert!(ports.sound.set_volume(0.5).is_err());
        assert_eq!(fakes.sound.calls().len(), 1);

        ports.players.watch(Box::new(|_| {})).unwrap();
        assert!(fakes.players.is_watched());
        ports.players.send(SessionId(1), MediaCommand::Pause);
        assert_eq!(fakes.players.calls().len(), 2);

        ports.listening.start(4, Box::new(|_| {})).unwrap();
        assert_eq!(fakes.listening.bands(), Some(4));
    });
}

#[test]
fn the_pc_is_a_fake() {
    on_hidden_desktop(|| {
        let (mut ports, fakes) = ports("pc");
        let half = Percent::new(50);
        assert_eq!(ports.dimmer.set(0, half), Err(Refusal::NotSupported));
        assert_eq!(fakes.dimmer.calls(), [DimmerCall::Set(0, half)]);

        ports.meters.listen().unwrap();
        assert!(fakes.meters.is_listening());
        assert_eq!(ports.meters.memory(), None);

        assert_eq!(ports.installed.list(), Ok(Vec::new()));
        assert_eq!(fakes.installed.lists(), 1);

        let (tell, ready) = std::sync::mpsc::channel();
        let mut icons = AppIcons::new(ports.icons, move || {
            let _ = tell.send(());
        });
        let app = AppIdentity::Program(r"C:\Sample\sample.exe".to_owned());
        icons.resolve(&app, 32.0, 1.0);
        ready.recv_timeout(PATIENCE).unwrap();
        assert_eq!(fakes.icons.asked().len(), 1);

        ports.opener.app("Sample.App").unwrap();
        assert_eq!(fakes.opener.opened().len(), 1);

        let command = Command::new(r"C:\Sample\sample.exe");
        let cancel = AtomicBool::new(false);
        ports
            .children
            .run(&command, PATIENCE, &cancel, &mut || {})
            .unwrap();
        assert_eq!(fakes.children.asked().len(), 1);
    });
}

#[test]
fn what_is_private_is_a_fake() {
    on_hidden_desktop(|| {
        let (mut ports, fakes) = ports("private");
        ports.inbox.request_access(Box::new(|_| {})).unwrap();
        assert_eq!(fakes.inbox.requests(), 1);
        let (tell, updates) = std::sync::mpsc::channel();
        fakes.inbox.allow(Access::Allowed);
        let on_update = move |update| {
            let _ = tell.send(update);
        };
        let watcher = ports.inbox.watch(Demand::Shown, Box::new(on_update));
        updates.recv_timeout(PATIENCE).unwrap();
        drop(watcher);
        assert!(fakes.inbox.subscriptions() > 0);

        let raised = ports.calls.bring_to_front(WindowId(1));
        assert_eq!(raised, Err(NotRaised::Gone));
        assert!(ports.calls.windows().is_empty());
        assert_eq!(ports.calls.usage(), Ok(Vec::new()));
        let feed = ports.camera.open(Box::new(|| {})).unwrap();
        assert!(fakes.camera.is_on());
        drop(feed);
        assert!(!fakes.camera.is_on());

        let mut live_view = ports.live_view;
        fakes
            .live_view
            .put_window(WindowId(2), PxSize::new(640, 360));
        let shown = live_view.open(PanelId::from_raw(1), WindowId(2));
        assert_eq!(shown, Ok(PxSize::new(640, 360)));
        assert_eq!(fakes.live_view.source(), Some(WindowId(2)));

        assert_eq!(ports.front.current(), None);
        let data = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ports-private");
        assert_eq!(ports.ai_tools, Roots::below(&data));
        // The port the user's own instance asks for stays free.
        assert_eq!(ports.ai_gate.first_port, 0);
        assert!(ports.ai_tools.home.unwrap().starts_with(&data));
        // An update cannot reach the program that runs the test.
        assert!(ports.program.unwrap().starts_with(&data));
    });
}

#[test]
fn the_network_is_a_fake() {
    on_hidden_desktop(|| {
        let (ports, fakes) = ports("network");
        let url = HttpsUrl::parse("https://example.com/", Purpose::Source).unwrap();
        let request = Request {
            url: &url,
            accept: "text/plain",
            etag: None,
            modified: None,
            timeout_ms: 1,
            total_ms: 1,
            max_bytes: 1,
        };
        assert_eq!(ports.network.get(&request), Err(FetchError::Unreachable));
        assert_eq!(fakes.network.asked(), ["https://example.com/"]);

        let config = Config {
            token: Token::from_random([7; 16]),
            receive_folder: r"C:\Sample\Downloads".into(),
            language: Lang::Nl,
            limits: Limits::default(),
            page_active: true,
        };
        let on_event = Box::new(|_| {});
        let server = ports.sharing.start(config, Vec::new(), on_event).unwrap();
        assert!(server.address().ip().is_loopback());
        assert_eq!(fakes.sharing.started().len(), 1);
    });
}

#[test]
fn the_mail_server_is_a_fake() {
    on_hidden_desktop(|| {
        let (ports, fakes) = ports("mail");
        let wire = ports.dial.dial("imap.example.com", Box::new(|_| {}));
        assert!(wire.is_ok());
        assert_eq!(fakes.dial.dialled(), ["imap.example.com"]);
    });
}
