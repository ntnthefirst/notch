use std::fs;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use super::*;
use crate::net::testing::{FakeFetcher, ok, status};
use crate::net::{FetchError, Response};
use crate::platform::scratch::Scratch;
use crate::testing::noise;
use crate::theme::updates::{FIRST_LOOK_MS, LOOK_AGAIN_MS, LOOK_EVERY_MS};
use crate::updates::Version;
use crate::updates::program::made_up_head;
use crate::updates::testing::answer;

const START: u64 = 1_800_000_000_000;
/// Long enough for a busy machine; no test that passes waits for it.
const PATIENCE: Duration = Duration::from_secs(60);

/// A program that is none, but passes for one.
fn program() -> Vec<u8> {
    let mut bytes = made_up_head();
    bytes.extend(noise(200_000, 7));
    bytes
}

fn whole(body: &[u8]) -> Result<Response, FetchError> {
    Ok(Response {
        status: 200,
        body: body.to_vec(),
        ..Response::default()
    })
}

struct Bench {
    folder: Scratch,
    network: FakeFetcher,
    app: UpdatesApp,
    woken: Receiver<()>,
}

impl Bench {
    fn new(tag: &str) -> Self {
        let folder = Scratch::new(tag);
        fs::write(folder.path().join("notch.exe"), b"old").unwrap();
        let network = FakeFetcher::default();
        let (app, woken) = start(folder.path(), &network);
        Self {
            folder,
            network,
            app,
            woken,
        }
    }

    /// The app ends and starts again.
    fn restart(&mut self) {
        (self.app, self.woken) = start(self.folder.path(), &self.network);
    }

    fn finds(&self, version: &str, program: &[u8]) {
        self.network.answer(ok(&answer(version, program).unwrap()));
    }

    /// Waits until nothing goes on any more.
    fn finish(&mut self) -> Option<Placed> {
        let mut placed = None;
        while matches!(self.app.stage(), Stage::Looking | Stage::Fetching(_)) {
            self.woken.recv_timeout(PATIENCE).unwrap();
            placed = self.app.take_in(START).1.or(placed);
        }
        placed
    }

    fn look(&mut self) {
        self.app.act(UpdateAct::Look, START);
        assert_eq!(self.app.stage(), Stage::Looking);
        assert!(self.finish().is_none());
    }

    fn install(&mut self) -> Option<Placed> {
        self.app.act(UpdateAct::Install, START);
        self.finish()
    }

    fn view(&self) -> UpdateView {
        let now = Timestamp::from_unix_seconds((START / 1_000) as i64).utc();
        self.app.view(now, Timestamp::utc)
    }

    fn assert_untouched(&self) {
        let at = self.folder.path().join("notch.exe");
        assert_eq!(fs::read(at).unwrap(), b"old");
        let files = fs::read_dir(self.folder.path()).unwrap();
        let of_program = files
            .flatten()
            .filter(|file| file.file_name().to_string_lossy().contains(".exe"));
        assert_eq!(of_program.count(), 1);
    }
}

fn start(folder: &Path, network: &FakeFetcher) -> (UpdatesApp, Receiver<()>) {
    let (tell, woken) = mpsc::channel();
    let wake = Arc::new(move || {
        let _ = tell.send(());
    });
    let data = DataDir::new(folder.join("data"));
    let program = Some(folder.join("notch.exe"));
    let app = UpdatesApp::start(data, Arc::new(network.clone()), program, wake, START);
    (app, woken)
}

#[test]
fn the_newest_version_is_told_with_the_time() {
    let mut bench = Bench::new("updates-current");
    assert_eq!(bench.view(), UpdateView::default());
    for version in [OWN.to_string(), "0.0.1".to_owned()] {
        bench.finds(&version, b"");
        bench.look();
        let view = bench.view();
        assert_eq!((view.newer, view.trouble), (None, None));
        assert!(view.looked.is_some_and(|looked| looked.today));
    }
    assert!(!bench.app.has_newer());
    assert_eq!(bench.app.next_look(START), Some(START + LOOK_EVERY_MS));
}

#[test]
fn a_newer_version_is_told_and_kept_but_never_installed_by_itself() {
    let mut bench = Bench::new("updates-newer");
    bench.finds("99.0.0", &program());
    bench.app.look(START);
    assert!(bench.finish().is_none());
    let newer = bench.view().newer.unwrap();
    assert_eq!(newer.version.to_string(), "99.0.0");
    assert_eq!(newer.notes, "\u{2022} A new thing");
    assert!(newer.installable);
    bench.restart();
    assert_eq!(bench.view().newer, Some(newer));
    // Only the question was asked, and nothing was fetched.
    assert_eq!(bench.network.asked().len(), 1);
    bench.assert_untouched();
}

#[test]
fn the_button_puts_the_new_version_in_place() {
    let mut bench = Bench::new("updates-install");
    let bytes = program();
    bench.finds("99.0.0", &bytes);
    bench.look();
    bench.finds("99.0.0", &bytes);
    bench.network.answer(whole(&bytes));
    let placed = bench.install().unwrap();
    assert_eq!(bench.app.stage(), Stage::Restarting);
    assert!(fs::read(placed.program()).unwrap() == bytes);
    // Nothing is asked any more from here.
    assert_eq!(bench.app.next_look(START), None);
    bench.app.act(UpdateAct::Look, START);
    assert_eq!(bench.app.stage(), Stage::Restarting);
    assert!(placed.undo());
    bench.assert_untouched();
}

#[test]
fn a_new_version_in_its_place_is_not_forgotten_when_the_thread_ends() {
    let mut bench = Bench::new("updates-letters");
    let bytes = program();
    bench.finds("99.0.0", &bytes);
    bench.look();
    bench.finds("99.0.0", &bytes);
    bench.network.answer(whole(&bytes));
    bench.app.act(UpdateAct::Install, START);
    let mut letters = Vec::new();
    while !matches!(letters.last(), Some(Told::Done)) {
        bench.woken.recv_timeout(PATIENCE).unwrap();
        letters.extend(bench.app.letters.empty());
    }
    // Every letter on its own, as a quick reader finds them.
    let mut placed = None;
    for told in letters {
        bench.app.letters.put(told);
        placed = bench.app.take_in(START).1.or(placed);
        assert_eq!(bench.app.stage() == Stage::Restarting, placed.is_some());
    }
    assert!(placed.is_some_and(Placed::undo));
    bench.assert_untouched();
}

#[test]
fn another_version_than_the_user_saw_is_shown_first() {
    let mut bench = Bench::new("updates-other");
    let bytes = program();
    bench.finds("99.0.0", &bytes);
    bench.look();
    bench.finds("99.0.1", &bytes);
    assert!(bench.install().is_none());
    assert_eq!(bench.app.stage(), Stage::Idle);
    let newer = bench.view().newer.unwrap();
    assert_eq!(newer.version.to_string(), "99.0.1");
    assert_eq!(bench.network.asked().len(), 2);
    bench.assert_untouched();
}

#[test]
fn a_file_that_is_not_right_changes_nothing() {
    let mut bench = Bench::new("updates-damaged");
    let bytes = program();
    bench.finds("99.0.0", &bytes);
    bench.look();
    let mut other = bytes.clone();
    other[1_000] ^= 1;
    for (reply, trouble) in [
        (whole(&other), Trouble::Damaged),
        (Err(FetchError::Failed), Trouble::Offline),
        (status(404), Trouble::Refused),
    ] {
        bench.finds("99.0.0", &bytes);
        bench.network.answer(reply);
        assert!(bench.install().is_none());
        let view = bench.view();
        assert_eq!((view.stage, view.trouble), (Stage::Idle, Some(trouble)));
        // It can be tried again.
        assert!(view.newer.is_some_and(|newer| newer.installable));
        bench.assert_untouched();
    }
}

#[test]
fn without_a_digest_there_is_nothing_to_install() {
    let mut bench = Bench::new("updates-no-digest");
    let release = answer("99.0.0", &program()).unwrap();
    bench
        .network
        .answer(ok(&release.replace("sha256:", "md5:")));
    bench.look();
    assert!(!bench.view().newer.unwrap().installable);
    assert!(bench.install().is_none());
    assert_eq!(bench.network.asked().len(), 1);
}

#[test]
fn a_failed_look_says_why_and_is_done_again_later() {
    let mut bench = Bench::new("updates-offline");
    assert_eq!(bench.app.next_look(START), Some(START + FIRST_LOOK_MS));
    bench.look();
    assert_eq!(bench.view().trouble, Some(Trouble::Offline));
    assert_eq!(bench.view().looked, None);
    assert_eq!(bench.app.next_look(START), Some(START + LOOK_AGAIN_MS));
    bench.look();
    assert_eq!(bench.app.next_look(START), Some(START + 2 * LOOK_AGAIN_MS));
    bench.network.answer(status(404));
    bench.look();
    assert_eq!(bench.view().trouble, Some(Trouble::NoRelease));
    assert_eq!(bench.app.next_look(START), Some(START + LOOK_EVERY_MS));
}

#[test]
fn a_version_that_did_not_run_is_told_until_the_user_does_something() {
    let mut bench = Bench::new("updates-fell-back");
    let data = DataDir::new(bench.folder.path().join("data"));
    let version = Version::parse("99.0.0").unwrap();
    Record {
        fell_back: Some(version),
        ..Record::default()
    }
    .save(&data);
    bench.restart();
    let told = Some(Trouble::FellBack(version));
    assert_eq!(bench.view().trouble, told);
    bench.finds("99.0.0", b"");
    bench.app.look(START);
    bench.finish();
    assert_eq!(bench.view().trouble, told);
    bench.finds("99.0.0", b"");
    bench.look();
    assert_eq!(bench.view().trouble, None);
    bench.restart();
    assert_eq!(bench.view().trouble, None);
}

#[test]
fn an_app_that_ends_during_a_download_leaves_nothing() {
    let mut bench = Bench::new("updates-ends");
    let bytes = program();
    bench.finds("99.0.0", &bytes);
    bench.look();
    bench.finds("99.0.0", &bytes);
    bench.network.answer(whole(&bytes));
    bench.app.act(UpdateAct::Install, START);
    // The letters go with the app, and with them what was brought.
    bench.restart();
    let started = std::time::Instant::now();
    // The file is there before the program is asked for, which comes after
    // the two looks. From then on it can only go.
    while bench.network.asked().len() < 3 || fs::read_dir(bench.folder.path()).unwrap().count() > 2
    {
        assert!(started.elapsed() < PATIENCE);
        std::thread::sleep(Duration::from_millis(5));
    }
    bench.assert_untouched();
}
