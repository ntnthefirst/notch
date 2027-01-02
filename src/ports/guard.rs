//! Keeps every real port out of reach of every test.
//!
//! The real ports are made in one place, where the ports of a profile are
//! chosen, and a test profile gets the fakes there. These tests read the
//! sources to make sure it stays that way: nothing that runs in a test,
//! and nothing of the dev tooling, names a real port or makes the calls
//! behind it. The clipboard has a stricter guard of its own beside its
//! port, see `src/clipboard/port/guard.rs`.

use std::fs;

use crate::testing::sources::{root, sources, test_code};

/// A real port and how it reaches Windows. The names are spelled in
/// pieces, so that this file does not hold them.
struct Real {
    name: &'static str,
    /// The file that declares it, under the sources.
    file: &'static str,
    /// The module that passes it on, when that is not the file.
    passed_on_by: &'static str,
    /// The module of the platform layer behind it.
    platform: &'static str,
    /// What in that module reads from the PC of the user or changes it. A
    /// bare name is a function of the module, any other is taken as it is.
    calls: &'static [&'static str],
}

const REAL: [Real; 25] = [
    Real {
        name: concat!("Shell", "Tray"),
        file: "tray/system.rs",
        passed_on_by: "tray/mod.rs",
        platform: "platform/notify_icon",
        calls: &[],
    },
    Real {
        name: concat!("System", "Hotkeys"),
        file: "hotkeys/system.rs",
        passed_on_by: "hotkeys/mod.rs",
        platform: "platform/hotkey",
        calls: &[],
    },
    Real {
        name: concat!("System", "Screen"),
        file: "fullscreen/system.rs",
        passed_on_by: "fullscreen/mod.rs",
        platform: "platform/window_facts",
        calls: &["foreground"],
    },
    Real {
        name: concat!("System", "RunKey"),
        file: "autostart/system.rs",
        passed_on_by: "autostart/mod.rs",
        platform: "platform/registry_value",
        calls: &[],
    },
    Real {
        name: concat!("System", "Classes"),
        file: "explorer_menu/system.rs",
        passed_on_by: "explorer_menu/mod.rs",
        platform: "platform/registry_keys",
        calls: &[],
    },
    Real {
        name: concat!("System", "Sound"),
        file: "sound/system.rs",
        passed_on_by: "sound/mod.rs",
        platform: "platform/audio",
        calls: &[concat!("Devices::", "open"), "open_sound_settings"],
    },
    Real {
        name: concat!("System", "Players"),
        file: "media/players/system.rs",
        passed_on_by: "media/players/mod.rs",
        platform: "platform/media_sessions",
        calls: &[concat!("MediaSessions::", "watch")],
    },
    Real {
        name: concat!("System", "Listening"),
        file: "media/listening/system.rs",
        passed_on_by: "media/listening/mod.rs",
        platform: "platform/loopback",
        calls: &[concat!("Loopback::", "start")],
    },
    Real {
        name: concat!("System", "Inbox"),
        file: "notifications/inbox/system.rs",
        passed_on_by: "notifications/inbox/mod.rs",
        platform: "platform/notification_listener",
        calls: &[concat!("Listener::", "open"), "watch"],
    },
    Real {
        name: concat!("System", "Dimmer"),
        file: "system/dimmer/system.rs",
        passed_on_by: "system/dimmer/mod.rs",
        platform: "platform/brightness",
        calls: &[concat!("Screens::", "open")],
    },
    Real {
        name: concat!("System", "Meters"),
        file: "system/meters/system.rs",
        passed_on_by: "system/meters/mod.rs",
        platform: "platform/power",
        calls: &["read", concat!("Subscription::", "register")],
    },
    Real {
        name: concat!("System", "Installed"),
        file: "system/installed/system.rs",
        passed_on_by: "system/installed/mod.rs",
        platform: "platform/apps",
        calls: &["list"],
    },
    Real {
        name: concat!("System", "Icons"),
        file: "appicons/shell.rs",
        passed_on_by: "appicons/mod.rs",
        platform: "platform/app_icon",
        calls: &[concat!("Shell", "Icons")],
    },
    Real {
        name: concat!("System", "Opener"),
        file: "opener/system.rs",
        passed_on_by: "opener/mod.rs",
        platform: "platform/shell_open",
        calls: &["open_file", "open_link", "open"],
    },
    Real {
        name: concat!("System", "Calls"),
        file: "calls/port/system.rs",
        passed_on_by: "calls/port/mod.rs",
        platform: "platform/windows_list",
        calls: &["visible", "bring_to_front"],
    },
    Real {
        name: concat!("System", "LiveView"),
        file: "live_view/port/system.rs",
        passed_on_by: "live_view/port/mod.rs",
        platform: "platform/live_window",
        calls: &[concat!("LiveWindow::", "open")],
    },
    Real {
        name: concat!("System", "Camera"),
        file: "calls/mirror/system.rs",
        passed_on_by: "calls/mirror/mod.rs",
        platform: "platform/camera",
        calls: &[concat!("Capture::", "open")],
    },
    Real {
        name: concat!("System", "Front"),
        file: "smart/front/system.rs",
        passed_on_by: "smart/front/mod.rs",
        platform: "platform/foreground",
        calls: &["current", "selected_files"],
    },
    Real {
        name: concat!("System", "Document"),
        file: "smart/document/system.rs",
        passed_on_by: "smart/document/mod.rs",
        platform: "platform/office",
        calls: &["document_in_front"],
    },
    Real {
        name: concat!("System", "Downloads"),
        file: "smart/downloads/system.rs",
        passed_on_by: "smart/downloads/mod.rs",
        // Asking where the folder is reads nothing in it.
        platform: "platform/folders",
        calls: &[],
    },
    Real {
        name: concat!("WinHttp", "Fetcher"),
        file: "platform/http.rs",
        passed_on_by: "platform/http.rs",
        platform: "platform/http",
        calls: &[],
    },
    Real {
        name: concat!("System", "Sharing"),
        file: "phone/sharing/system.rs",
        passed_on_by: "phone/sharing/mod.rs",
        platform: "platform/adapters",
        calls: &["list"],
    },
    Real {
        name: concat!("System", "Children"),
        file: "children/system.rs",
        passed_on_by: "children/mod.rs",
        platform: "platform/process",
        calls: &[],
    },
    Real {
        name: concat!("System", "Carry"),
        file: "shelf/carry/system.rs",
        passed_on_by: "shelf/carry/mod.rs",
        platform: "platform/dragdrop",
        calls: &[concat!("FileDrag::", "run")],
    },
    Real {
        name: concat!("System", "Dial"),
        file: "mail/port/system.rs",
        passed_on_by: "mail/port.rs",
        platform: "platform/tls_stream",
        calls: &[],
    },
];

/// More calls that lie behind a port, with the module that has them.
const MORE_CALLS: [(&str, &str); 8] = [
    ("platform/app_launch", "open_app"),
    ("platform/app_launch", "resolve"),
    ("platform/app_packages", "app_ids"),
    ("platform/health", "cpu_times"),
    ("platform/health", "memory"),
    ("platform/consent_store", "read"),
    ("platform/consent_store", "watch"),
    ("ai/link/paths", concat!("Roots::", "from_env")),
];

/// The one test that does go out on the internet, when a person asks for
/// it by name. See `docs/manual-checks.md`.
const BY_HAND: &str = "src/platform/http/online_tests.rs";

/// Whether a line of code in `file` makes this call of `module`.
fn makes(line: &str, file: &str, module: &str, call: &str) -> bool {
    if call.contains("::") || call.starts_with(char::is_uppercase) {
        return line.contains(call);
    }
    let name = module.rsplit('/').next().unwrap_or(module);
    if line.contains(&format!("{name}::{call}(")) {
        return true;
    }
    // In its own module a function goes by its bare name.
    let inside = file == format!("src/{module}.rs") || file.starts_with(&format!("src/{module}/"));
    let bare = format!("{call}(");
    inside
        && line.match_indices(&bare).any(|(at, _)| {
            let before = line[..at].chars().next_back();
            before.is_none_or(|c| !c.is_alphanumeric() && !matches!(c, '_' | '.' | ':'))
        })
}

/// The lines of a source that are code, with their numbers.
fn code(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let lines = text.lines().enumerate().map(|(at, line)| (at + 1, line));
    lines.filter(|(_, line)| !line.trim_start().starts_with("//"))
}

fn read(file: &str) -> String {
    let path = root().join("src").join(file);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{file}: {error}"))
}

#[test]
fn no_test_and_no_dev_tool_reaches_a_real_port() {
    let parts = test_code();
    for expected in [
        "src/ports/guard.rs",
        "src/sound/tests.rs",
        "src/dev/desktop.rs",
        "tests/system/every_port.rs",
        BY_HAND,
    ] {
        let searched = parts.iter().any(|(name, _)| name == expected);
        assert!(searched, "{expected} was not searched");
    }
    let calls = calls();
    for (name, text) in parts.iter().filter(|(name, _)| name != BY_HAND) {
        for (at, line) in code(text) {
            for real in &REAL {
                let named = line.contains(real.name);
                assert!(!named, "{name} names {} in line {at}", real.name);
            }
            for (module, call) in &calls {
                let made = makes(line, name, module, call);
                assert!(!made, "{name} calls {module} {call} in line {at}");
            }
        }
    }
}

#[test]
fn the_tests_that_go_out_on_the_internet_never_run_by_themselves() {
    let text = read(BY_HAND.trim_start_matches("src/"));
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let tests = lines.iter().filter(|line| **line == "#[test]").count();
    let ignored = lines
        .windows(2)
        .filter(|pair| pair[0] == "#[test]" && pair[1].starts_with("#[ignore"))
        .count();
    assert_eq!((tests, ignored), (2, 2));
}

/// Every call that lies behind a port, with the module that has it.
fn calls() -> Vec<(&'static str, &'static str)> {
    let behind = REAL.iter().flat_map(|real| {
        let calls = real.calls.iter();
        calls.map(|call| (real.platform, *call))
    });
    behind.chain(MORE_CALLS).collect()
}

#[test]
fn every_call_that_is_looked_for_exists() {
    let all = sources(&root().join("src"));
    let holds = |module: &str, what: &str| {
        let (file, folder) = (format!("{module}.rs"), format!("{module}/"));
        let own = all
            .iter()
            .filter(|(name, _)| *name == file || name.starts_with(&folder));
        own.into_iter().any(|(_, text)| text.contains(what))
    };
    for real in &REAL {
        assert!(holds(real.platform, ""), "{} is gone", real.platform);
    }
    for (module, call) in calls() {
        let declared = match call.rsplit_once("::") {
            Some((_, method)) => format!("pub fn {method}("),
            None if call.starts_with(char::is_uppercase) => format!("pub struct {call}"),
            None => format!("fn {call}("),
        };
        assert!(holds(module, &declared), "{module} has no {call}");
    }
}

#[test]
fn every_real_port_is_made_in_one_place_only() {
    let all = sources(&root().join("src"));
    for real in &REAL {
        assert!(
            read(real.file).contains(&format!("pub struct {}", real.name)),
            "{} is not declared in {}",
            real.name,
            real.file
        );
        for (name, text) in &all {
            let count = code(text)
                .map(|(_, line)| line.matches(real.name).count())
                .sum::<usize>();
            if name == "ports.rs" {
                // Taken in, and made once.
                assert_eq!(count, 2, "{} in ports.rs", real.name);
            } else if name != real.file && name != real.passed_on_by && !by_hand(name) {
                assert_eq!(count, 0, "src/{name} names {}", real.name);
            }
        }
    }
}

fn by_hand(name: &str) -> bool {
    BY_HAND.strip_prefix("src/") == Some(name)
}

#[test]
fn every_port_of_the_user_is_known_here() {
    let ports = read("ports.rs");
    let made = ports.split("fn system(").nth(1).unwrap();
    // The first one is what it returns.
    let made = made.split("Self {").nth(2).unwrap();
    let mut ports = 0;
    for line in made.lines().skip(1).map(str::trim) {
        if line.starts_with("#[cfg(") {
            break;
        }
        let real = REAL.iter().any(|real| line.contains(real.name));
        // The clipboard has its own guard, and the folders of the AI
        // tools and the path of the program are no trait. The gate reaches the panel of its own profile
        // and nothing else.
        let other = ["clipboard:", "ai_tools:", "ai_gate:", "program:"]
            .iter()
            .any(|own| line.starts_with(own));
        assert!(real || other, "nothing guards `{line}`");
        ports += 1;
    }
    assert_eq!(ports, REAL.len() + 4);
}

#[test]
fn a_call_is_told_from_what_looks_like_it() {
    let list = "platform/apps";
    let own = "src/platform/apps.rs";
    let other = "src/system/launcher.rs";
    let elsewhere = format!("let found = {}list();", "apps::");
    assert!(makes(&elsewhere, other, list, "list"));
    assert!(makes("let found = list().unwrap();", own, list, "list"));
    assert!(!makes("let found = list().unwrap();", other, list, "list"));
    for line in ["shell.list();", "relist();", "fake::list();", "// list"] {
        assert!(!makes(line, own, list, "list"), "{line}");
    }
    let opened = concat!("let screens = Screens::", "open();");
    let open = concat!("Screens::", "open");
    assert!(makes(opened, other, "platform/brightness", open));
}
