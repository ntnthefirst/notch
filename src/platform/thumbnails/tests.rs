//! Thumbnails with a maker the tests control. The ones from the real
//! shell are in [`shell`].

mod shell;

use std::path::PathBuf;
use std::sync::mpsc::TryRecvError;
use std::thread;

use super::*;

/// How long a test waits for the thread before it gives up.
const PATIENCE: Duration = Duration::from_secs(30);
/// How long closing waits in tests, where the maker hangs on purpose.
const SHORT_WAIT: Duration = Duration::from_millis(50);

/// Says so when it is dropped, which for the maker is when its thread
/// lets go of it.
struct SaysWhenGone(Arc<AtomicBool>);

impl Drop for SaysWhenGone {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Thumbnails whose maker does what the test says: it reports every
/// request, then waits to be let through.
struct Rig {
    // Dropped first, while the gate is still there to wait at.
    thumbnails: Thumbnails,
    woken: Receiver<()>,
    asked: Receiver<(PathBuf, u32)>,
    gate: Sender<()>,
    maker_gone: Arc<AtomicBool>,
}

impl Rig {
    fn new() -> Self {
        Self::closing_within(SHORT_WAIT)
    }

    /// A rig that waits this long at most for its thread when it closes.
    fn closing_within(stop_wait: Duration) -> Self {
        let (wake, woken) = mpsc::channel();
        let (report, asked) = mpsc::channel();
        let (gate, at_gate) = mpsc::channel::<()>();
        let maker_gone = Arc::new(AtomicBool::new(false));
        let held = SaysWhenGone(Arc::clone(&maker_gone));
        let make: Maker = Box::new(move |path, edge| {
            let _held = &held;
            report.send((path.to_path_buf(), edge)).ok()?;
            at_gate.recv().ok()?;
            made_up(path, edge)
        });
        let wake: Wake = Box::new(move || {
            let _ = wake.send(());
        });
        Self {
            thumbnails: Thumbnails::start_with(make, wake, stop_wait).unwrap(),
            woken,
            asked,
            gate,
            maker_gone,
        }
    }

    /// Lets the maker finish this many requests.
    fn let_through(&self, requests: usize) {
        for _ in 0..requests {
            self.gate.send(()).unwrap();
        }
    }

    /// Waits until this many answers are ready, then takes them in.
    fn finish(&mut self, answers: usize) -> usize {
        for _ in 0..answers {
            self.woken.recv_timeout(PATIENCE).unwrap();
        }
        self.thumbnails.take_finished()
    }

    /// The next request the maker got, waiting for it if need be.
    fn next_asked(&self) -> (PathBuf, u32) {
        self.asked.recv_timeout(PATIENCE).unwrap()
    }

    fn nothing_more_was_asked(&self) -> bool {
        self.asked.try_recv() == Err(TryRecvError::Empty)
    }
}

/// A picture as wide as was asked, or none for a file named `none`. A
/// file named `dies` takes the thread down with it.
fn made_up(path: &Path, edge: u32) -> Option<Pixels> {
    let name = path.file_stem()?;
    if name == "dies" {
        // Unwinds like a panic, without a message that would look like a
        // failed test.
        std::panic::resume_unwind(Box::new("the maker died"));
    }
    if name == "none" {
        return None;
    }
    Pixels::new(edge, 1, vec![255; edge as usize * 4])
}

fn file(name: &str) -> PathBuf {
    PathBuf::from(format!("C:\\shelf\\{name}"))
}

fn width_of(found: &Found) -> u32 {
    match found {
        Found::Ready(pixels) => pixels.width(),
        Found::Waiting | Found::Failed => panic!("there is no picture yet"),
    }
}

#[test]
fn asking_never_waits_and_the_answer_comes_later() {
    let mut rig = Rig::new();
    let path = file("a.png");
    assert_eq!(rig.thumbnails.get(&path, 8), Found::Waiting);
    // Asking again while it is being made changes nothing.
    assert_eq!(rig.thumbnails.get(&path, 8), Found::Waiting);
    assert_eq!(rig.next_asked(), (path.clone(), 8));
    assert_eq!(rig.thumbnails.take_finished(), 0);

    rig.let_through(1);
    assert_eq!(rig.finish(1), 1);
    let found = rig.thumbnails.get(&path, 8);
    assert_eq!(width_of(&found), 8);
    assert_eq!(rig.thumbnails.kept_bytes(), 32);
    // From memory now: the very same picture, and no new request.
    let (Found::Ready(first), Found::Ready(again)) = (found, rig.thumbnails.get(&path, 8)) else {
        panic!("the picture was not kept");
    };
    assert!(Arc::ptr_eq(&first, &again));
    assert!(rig.nothing_more_was_asked());
}

#[test]
fn a_file_without_a_picture_fails_and_is_not_asked_again() {
    let mut rig = Rig::new();
    let path = file("none.bin");
    assert_eq!(rig.thumbnails.get(&path, 8), Found::Waiting);
    rig.let_through(1);
    assert_eq!(rig.finish(1), 1);
    assert_eq!(rig.thumbnails.get(&path, 8), Found::Failed);
    assert_eq!(rig.thumbnails.get(&path, 8), Found::Failed);
    assert_eq!(rig.next_asked(), (path, 8));
    assert!(rig.nothing_more_was_asked());
    assert_eq!(rig.thumbnails.kept_bytes(), 0);
}

#[test]
fn every_size_is_a_picture_of_its_own() {
    let mut rig = Rig::new();
    let path = file("a.png");
    rig.let_through(2);
    assert_eq!(rig.thumbnails.get(&path, 8), Found::Waiting);
    assert_eq!(rig.thumbnails.get(&path, 64), Found::Waiting);
    assert_eq!(rig.finish(2), 2);
    assert_eq!(width_of(&rig.thumbnails.get(&path, 8)), 8);
    assert_eq!(width_of(&rig.thumbnails.get(&path, 64)), 64);
}

#[test]
fn a_size_beyond_the_largest_is_brought_down_to_it() {
    let mut rig = Rig::new();
    let path = file("a.png");
    rig.let_through(1);
    assert_eq!(rig.thumbnails.get(&path, u32::MAX), Found::Waiting);
    assert_eq!(rig.next_asked(), (path.clone(), THUMBNAIL_MAX_EDGE_PX));
    assert_eq!(rig.finish(1), 1);
    // Both ways to ask for it give the one picture.
    let largest = rig.thumbnails.get(&path, THUMBNAIL_MAX_EDGE_PX);
    assert_eq!(width_of(&largest), THUMBNAIL_MAX_EDGE_PX);
    assert_eq!(rig.thumbnails.get(&path, u32::MAX), largest);
}

#[test]
fn a_forgotten_file_is_asked_anew_and_the_late_answer_is_dropped() {
    let mut rig = Rig::new();
    let path = file("a.png");
    assert_eq!(rig.thumbnails.get(&path, 8), Found::Waiting);
    rig.thumbnails.forget(&path);
    assert_eq!(rig.thumbnails.get(&path, 8), Found::Waiting);

    // The answer to the first request is nobody's any more.
    rig.let_through(1);
    assert_eq!(rig.finish(1), 0);
    assert_eq!(rig.thumbnails.get(&path, 8), Found::Waiting);

    rig.let_through(1);
    assert_eq!(rig.finish(1), 1);
    assert_eq!(width_of(&rig.thumbnails.get(&path, 8)), 8);

    // Forgetting lets go of what was kept, and of a failure too.
    rig.thumbnails.forget(&path);
    assert_eq!(rig.thumbnails.kept_bytes(), 0);
    assert_eq!(rig.thumbnails.get(&path, 8), Found::Waiting);
}

#[test]
fn only_so_many_wait_at_once() {
    let mut rig = Rig::new();
    let extra = 5;
    let paths: Vec<PathBuf> = (0..THUMBNAIL_MAX_WAITING + extra)
        .map(|index| file(&format!("{index}.png")))
        .collect();
    for path in &paths {
        assert_eq!(rig.thumbnails.get(path, 8), Found::Waiting);
    }
    rig.let_through(paths.len());
    assert_eq!(rig.finish(THUMBNAIL_MAX_WAITING), THUMBNAIL_MAX_WAITING);
    for path in &paths[..THUMBNAIL_MAX_WAITING] {
        assert_eq!(rig.next_asked().0, *path);
    }
    // The rest was never handed to the thread. Now there is room.
    assert!(rig.nothing_more_was_asked());
    for path in &paths[THUMBNAIL_MAX_WAITING..] {
        assert_eq!(rig.thumbnails.get(path, 8), Found::Waiting);
    }
    assert_eq!(rig.finish(extra), extra);
}

#[test]
fn clearing_lets_go_of_everything() {
    let mut rig = Rig::new();
    let (kept, pending) = (file("kept.png"), file("pending.png"));
    rig.let_through(1);
    assert_eq!(rig.thumbnails.get(&kept, 8), Found::Waiting);
    assert_eq!(rig.finish(1), 1);
    assert_eq!(rig.thumbnails.get(&pending, 8), Found::Waiting);

    rig.thumbnails.clear();
    assert_eq!(rig.thumbnails.kept_bytes(), 0);
    // What was on its way is no longer wanted either.
    rig.let_through(1);
    assert_eq!(rig.finish(1), 0);
    assert_eq!(rig.thumbnails.kept_bytes(), 0);
}

#[test]
fn a_path_that_is_not_whole_is_never_asked() {
    let mut rig = Rig::new();
    assert_eq!(rig.thumbnails.get(Path::new("a.png"), 8), Found::Failed);
    assert_eq!(
        rig.thumbnails.get(Path::new("C:\\a\0b.png"), 8),
        Found::Failed
    );
    assert!(rig.nothing_more_was_asked());
}

#[test]
fn closing_ends_the_thread() {
    // Nothing hangs here, so a busy computer is all there is to wait for.
    let mut rig = Rig::closing_within(PATIENCE);
    rig.let_through(1);
    assert_eq!(rig.thumbnails.get(&file("a.png"), 8), Found::Waiting);
    assert_eq!(rig.finish(1), 1);
    let Rig {
        thumbnails,
        maker_gone,
        ..
    } = rig;
    assert!(!maker_gone.load(Ordering::SeqCst));
    drop(thumbnails);
    // Closing waited for the thread, which took the maker with it.
    assert!(maker_gone.load(Ordering::SeqCst));
}

#[test]
fn closing_does_not_wait_for_a_maker_that_hangs_nor_make_what_was_waiting() {
    let rig = Rig::new();
    let Rig {
        mut thumbnails,
        asked,
        gate,
        maker_gone,
        ..
    } = rig;
    for name in ["a.png", "b.png", "c.png"] {
        assert_eq!(thumbnails.get(&file(name), 8), Found::Waiting);
    }
    // The maker is at work on the first and stays there.
    assert_eq!(asked.recv_timeout(PATIENCE).unwrap().0, file("a.png"));
    drop(thumbnails);
    assert!(!maker_gone.load(Ordering::SeqCst));

    // Once it comes back, the thread ends without touching the rest.
    // It may be gone already after the first of these.
    for _ in 0..3 {
        let _ = gate.send(());
    }
    let deadline = Instant::now() + PATIENCE;
    while !maker_gone.load(Ordering::SeqCst) {
        assert!(Instant::now() < deadline, "the thread did not end");
        thread::sleep(Duration::from_millis(5));
    }
    assert!(asked.try_recv().is_err());
}

#[test]
fn a_thread_that_died_fails_instead_of_waiting_forever() {
    let mut rig = Rig::new();
    let (dies, other) = (file("dies.png"), file("a.png"));
    assert_eq!(rig.thumbnails.get(&dies, 8), Found::Waiting);
    assert_eq!(rig.thumbnails.get(&other, 8), Found::Waiting);
    rig.let_through(1);

    // A thread that is gone wakes nobody. The next look finds out.
    let deadline = Instant::now() + PATIENCE;
    let mut answered = 0;
    while answered == 0 {
        assert!(Instant::now() < deadline, "the thread did not end");
        thread::sleep(Duration::from_millis(5));
        answered = rig.thumbnails.take_finished();
    }
    assert_eq!(answered, 2);
    assert_eq!(rig.thumbnails.get(&dies, 8), Found::Failed);
    assert_eq!(rig.thumbnails.get(&other, 8), Found::Failed);
}

#[test]
fn a_tile_and_a_preview_follow_the_scaling_of_the_display() {
    assert_eq!(Purpose::Tile.edge_px(1.0), 96);
    assert_eq!(Purpose::Tile.edge_px(1.5), 144);
    assert_eq!(Purpose::Tile.edge_px(1.01), 97);
    assert_eq!(Purpose::Preview.edge_px(1.0), 512);
    assert_eq!(Purpose::Preview.edge_px(1.25), 640);
    // Never more than the shell is ever asked for, never less than one.
    assert_eq!(Purpose::Preview.edge_px(3.0), THUMBNAIL_MAX_EDGE_PX);
    assert_eq!(Purpose::Tile.edge_px(f32::INFINITY), THUMBNAIL_MAX_EDGE_PX);
    assert_eq!(Purpose::Tile.edge_px(0.0), 1);
    assert_eq!(Purpose::Tile.edge_px(-2.0), 1);
    assert_eq!(Purpose::Tile.edge_px(f32::NAN), 1);
}
