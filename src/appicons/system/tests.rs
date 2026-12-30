//! The background loading, with icons that come from the test itself.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::*;

/// Longest wait for the worker before a test gives up.
const PATIENCE: Duration = Duration::from_secs(20);

/// What the tests count.
#[derive(Default)]
struct Counts {
    /// How often a worker made its source of icons: once per thread.
    made: AtomicUsize,
    fetched: AtomicUsize,
}

/// Gives a red square for every name, except that a name with `missing`
/// in it has no icon and one with `blank` has an icon that shows nothing.
struct Fake {
    counts: Arc<Counts>,
    /// When there is a gate, every icon waits for a go from the test.
    gate: Option<Arc<Mutex<Receiver<()>>>>,
}

impl Fetch for Fake {
    fn fetch(&mut self, wanted: &Wanted) -> Option<Picture> {
        if let Some(gate) = &self.gate {
            // An error means the test let go of the gate: go on.
            let _ = gate.lock().unwrap().recv();
        }
        self.counts.fetched.fetch_add(1, Ordering::SeqCst);
        let Source::Shell(name) = &wanted.source else {
            return None;
        };
        if name.contains("missing") {
            return None;
        }
        let pixel = if name.contains("blank") {
            [0, 0, 0, 0]
        } else {
            [0, 0, 255, 255]
        };
        let pixels = (wanted.side * wanted.side) as usize;
        Picture::new(wanted.side, wanted.side, pixel.repeat(pixels))
    }
}

struct Harness {
    // Before `icons`: dropping the icons waits for the worker, and a
    // worker at the gate only goes on once the gate is gone.
    gate: Option<Sender<()>>,
    icons: Icons,
    counts: Arc<Counts>,
    ready: Receiver<()>,
}

fn harness(gated: bool) -> Harness {
    let counts = Arc::new(Counts::default());
    let (open, gate) = mpsc::channel();
    let gate = gated.then(|| Arc::new(Mutex::new(gate)));
    let (tell, ready) = mpsc::channel();
    let make = {
        let counts = Arc::clone(&counts);
        move || {
            counts.made.fetch_add(1, Ordering::SeqCst);
            Box::new(Fake {
                counts: Arc::clone(&counts),
                gate: gate.clone(),
            }) as Box<dyn Fetch>
        }
    };
    let icons = Icons::new(Arc::new(make), move || {
        let _ = tell.send(());
    });
    Harness {
        gate: gated.then_some(open),
        icons,
        counts,
        ready,
    }
}

impl Harness {
    /// Waits until the worker has answered `count` more times.
    fn wait(&self, count: usize) {
        for _ in 0..count {
            self.ready.recv_timeout(PATIENCE).unwrap();
        }
    }

    /// Lets the worker go on with `count` icons.
    fn open(&self, count: usize) {
        for _ in 0..count {
            self.gate.as_ref().unwrap().send(()).unwrap();
        }
    }

    fn fetched(&self) -> usize {
        self.counts.fetched.load(Ordering::SeqCst)
    }
}

fn wanted(name: &str, side: u32) -> Wanted {
    Wanted {
        source: Source::Shell(name.to_owned()),
        side,
    }
}

#[test]
fn a_program_or_a_shortcut_is_found_by_its_full_path_only() {
    let shell = |path: &str| Some(Source::Shell(path.to_owned()));
    let program = |path: &str| Source::of(&AppIdentity::Program(path.to_owned()));
    let shortcut = |path: &str| Source::of(&AppIdentity::Shortcut(path.to_owned()));
    assert_eq!(
        program(r"C:\Windows\explorer.exe"),
        shell(r"C:\Windows\explorer.exe")
    );
    assert_eq!(program(r"  C:\Apps\App.exe "), shell(r"C:\Apps\App.exe"));
    assert_eq!(
        program(r"\\server\share\app.exe"),
        shell(r"\\server\share\app.exe")
    );
    assert_eq!(shortcut(r"C:\Start\App.lnk"), shell(r"C:\Start\App.lnk"));
    for path in [
        "",
        "explorer.exe",
        r"apps\explorer.exe",
        r".\explorer.exe",
        r"C:\Windows\..\explorer.exe",
        "C:/Windows/../explorer.exe",
        "C:\\Windows\\ex\"plorer.exe",
        "C:\\Windows\\ex\nplorer.exe",
    ] {
        assert_eq!(program(path), None, "{path:?}");
        assert_eq!(shortcut(path), None, "{path:?}");
    }
}

#[test]
fn an_app_id_is_found_in_the_apps_folder() {
    let app = |id: &str| Source::of(&AppIdentity::AppId(id.to_owned()));
    assert_eq!(
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"),
        Some(Source::Shell(
            r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".to_owned()
        ))
    );
    assert_eq!(app(""), None);
    assert_eq!(app(r"..\..\Windows"), None);
}

#[test]
fn a_family_is_found_when_it_can_be_a_family_name() {
    let family = |name: &str| Source::of(&AppIdentity::Family(name.to_owned()));
    assert_eq!(
        family(" Microsoft.WindowsCalculator_8wekyb3d8bbwe "),
        Some(Source::Family(
            "Microsoft.WindowsCalculator_8wekyb3d8bbwe".to_owned()
        ))
    );
    for name in ["", "  ", "two words", r"a\b", "a!b", "caf\u{e9}_x"] {
        assert_eq!(family(name), None, "{name:?}");
    }
}

#[test]
fn an_icon_is_loading_at_first_and_ready_once_the_worker_has_it() {
    let mut h = harness(false);
    let app = wanted("app", 8);
    assert_eq!(h.icons.get(&app), Answer::Loading);
    h.wait(1);
    let Answer::Ready(picture) = h.icons.get(&app) else {
        panic!("the icon is ready after the worker said so");
    };
    assert_eq!((picture.width(), picture.height()), (8, 8));
    assert_eq!(h.icons.kept(), (1, 8 * 8 * 4));
}

#[test]
fn the_icon_comes_back_in_gray() {
    let mut h = harness(false);
    let app = wanted("app", 4);
    h.icons.get(&app);
    h.wait(1);
    let Answer::Ready(picture) = h.icons.get(&app) else {
        panic!("the icon is ready after the worker said so");
    };
    // The fake gives pure red.
    for pixel in picture.bytes().chunks_exact(4) {
        assert_eq!(pixel[0], pixel[2]);
        assert_eq!(pixel[1], pixel[2]);
        assert_eq!(pixel[3], 255);
    }
}

#[test]
fn an_icon_is_fetched_once_however_often_it_is_asked_for() {
    let mut h = harness(true);
    let app = wanted("app", 8);
    for _ in 0..5 {
        assert_eq!(h.icons.get(&app), Answer::Loading);
    }
    h.open(1);
    h.wait(1);
    for _ in 0..5 {
        assert!(matches!(h.icons.get(&app), Answer::Ready(_)));
    }
    assert_eq!(h.fetched(), 1);
    assert_eq!(h.counts.made.load(Ordering::SeqCst), 1);
}

#[test]
fn an_app_without_an_icon_is_remembered_as_such() {
    let mut h = harness(false);
    for name in ["missing", "blank"] {
        let app = wanted(name, 8);
        assert_eq!(h.icons.get(&app), Answer::Loading);
        h.wait(1);
        assert_eq!(h.icons.get(&app), Answer::Nothing);
        assert_eq!(h.icons.get(&app), Answer::Nothing);
    }
    assert_eq!(h.fetched(), 2);
    assert_eq!(h.icons.kept(), (2, 0));
}

#[test]
fn the_same_app_at_two_sizes_is_two_icons() {
    let mut h = harness(false);
    h.icons.get(&wanted("app", 8));
    h.icons.get(&wanted("app", 16));
    h.wait(2);
    assert!(matches!(h.icons.get(&wanted("app", 8)), Answer::Ready(p) if p.width() == 8));
    assert!(matches!(h.icons.get(&wanted("app", 16)), Answer::Ready(p) if p.width() == 16));
    assert_eq!(h.fetched(), 2);
}

#[test]
fn no_more_than_the_limit_wait_at_once() {
    let mut h = harness(true);
    let name = |index: usize| format!("app {index}");
    for index in 0..tokens::PENDING_MAX {
        assert_eq!(h.icons.get(&wanted(&name(index), 4)), Answer::Loading);
    }
    // One too many: not asked for, and not remembered as missing either.
    let extra = wanted("one more", 4);
    assert_eq!(h.icons.get(&extra), Answer::Nothing);
    assert_eq!(h.icons.get(&extra), Answer::Nothing);
    h.open(tokens::PENDING_MAX);
    h.wait(tokens::PENDING_MAX);
    assert_eq!(h.fetched(), tokens::PENDING_MAX);
    // With room again it is asked for after all.
    assert_eq!(h.icons.get(&extra), Answer::Loading);
    h.open(1);
    h.wait(1);
    assert!(matches!(h.icons.get(&extra), Answer::Ready(_)));
}

#[test]
fn the_number_of_icons_kept_is_bounded() {
    let mut h = harness(false);
    let total = tokens::CACHE_ICONS_MAX + 10;
    for index in 0..total {
        h.icons.get(&wanted(&format!("app {index}"), 4));
        h.wait(1);
        // Looking moves what was found from the worker into the cache.
        h.icons.get(&wanted(&format!("app {index}"), 4));
        assert!(h.icons.kept().0 <= tokens::CACHE_ICONS_MAX);
    }
    assert_eq!(h.icons.kept().0, tokens::CACHE_ICONS_MAX);
    // The first ones made room, the last one is there.
    assert_eq!(h.fetched(), total);
    assert!(matches!(
        h.icons.get(&wanted(&format!("app {}", total - 1), 4)),
        Answer::Ready(_)
    ));
    assert_eq!(h.icons.get(&wanted("app 0", 4)), Answer::Loading);
}

#[test]
fn the_bytes_of_pixels_kept_are_bounded() {
    let mut h = harness(false);
    let side = 128;
    let bytes_each = (side * side * 4) as usize;
    let fit = tokens::CACHE_BYTES_MAX / bytes_each;
    assert!(
        fit < tokens::CACHE_ICONS_MAX,
        "the bytes are the tighter bound here"
    );
    for index in 0..fit + 5 {
        let app = wanted(&format!("app {index}"), side);
        h.icons.get(&app);
        h.wait(1);
        h.icons.get(&app);
        assert!(h.icons.kept().1 <= tokens::CACHE_BYTES_MAX);
    }
    assert_eq!(h.icons.kept(), (fit, fit * bytes_each));
}

#[test]
fn release_lets_go_of_everything_and_what_comes_next_starts_afresh() {
    let mut h = harness(false);
    let app = wanted("app", 8);
    h.icons.get(&app);
    h.wait(1);
    assert!(matches!(h.icons.get(&app), Answer::Ready(_)));
    h.icons.release();
    assert_eq!(h.icons.kept(), (0, 0));
    // Released twice is fine.
    h.icons.release();
    assert_eq!(h.icons.get(&app), Answer::Loading);
    h.wait(1);
    assert!(matches!(h.icons.get(&app), Answer::Ready(_)));
    assert_eq!(h.fetched(), 2);
    // A new thread, with a source of icons of its own.
    assert_eq!(h.counts.made.load(Ordering::SeqCst), 2);
}

#[test]
fn release_drops_what_was_still_waiting() {
    let mut h = harness(true);
    for index in 0..6 {
        h.icons.get(&wanted(&format!("app {index}"), 4));
    }
    h.icons.release();
    assert_eq!(h.icons.kept(), (0, 0));
    let counts = Arc::clone(&h.counts);
    // Letting go of the gate lets the worker finish the icon in hand.
    // Dropping the icons then waits for its thread to end.
    drop(h);
    assert!(counts.fetched.load(Ordering::SeqCst) <= 1);
}

#[test]
fn an_answer_that_comes_after_release_is_not_kept() {
    let mut h = harness(true);
    let app = wanted("app", 8);
    h.icons.get(&app);
    h.icons.release();
    h.open(1);
    // The old worker has no one to tell. A new request gets a new worker
    // and a new answer.
    assert_eq!(h.icons.kept(), (0, 0));
    assert_eq!(h.icons.get(&app), Answer::Loading);
    h.open(1);
    h.wait(1);
    assert!(matches!(h.icons.get(&app), Answer::Ready(_)));
    assert_eq!(h.icons.kept().0, 1);
}

#[test]
fn what_the_shell_gave_becomes_a_gray_icon_or_nothing() {
    let red = Picture::new(1, 1, vec![0, 0, 255, 255]).unwrap();
    let Found::Icon(gray) = prepare(Some(red)) else {
        panic!("a picture that shows something is an icon");
    };
    assert_eq!(gray.bytes(), [255, 255, 255, 255]);
    let blank = Picture::new(2, 1, vec![0; 8]).unwrap();
    assert_eq!(prepare(Some(blank)), Found::Nothing);
    assert_eq!(prepare(None), Found::Nothing);
}
