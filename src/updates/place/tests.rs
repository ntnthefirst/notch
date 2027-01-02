use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;

use super::*;
use crate::platform::scratch::Scratch;

/// A folder with a program in it.
struct Bench {
    folder: Scratch,
    program: PathBuf,
}

impl Bench {
    fn new(tag: &str) -> Self {
        let folder = Scratch::new(tag);
        let program = folder.path().join("notch.exe");
        fs::write(&program, b"old").unwrap();
        Self { folder, program }
    }

    fn held(&self) -> (Names, HeldFile) {
        let names = Names::beside(&self.program).unwrap();
        let mut new = HeldFile::create(&names.new).unwrap();
        new.write(b"new").unwrap();
        (names, new)
    }

    fn swapped(&self) -> Result<Placed, Trouble> {
        let (names, new) = self.held();
        swap(&self.program, names, new)
    }

    fn files(&self) -> Vec<String> {
        let files = fs::read_dir(self.folder.path()).unwrap();
        let name = |file: io::Result<fs::DirEntry>| file.unwrap().file_name();
        let mut names: Vec<String> = files
            .map(|file| name(file).into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn program(&self) -> Vec<u8> {
        fs::read(&self.program).unwrap()
    }
}

/// Opens a file as a program that is in the way of everybody.
fn in_the_way(path: &Path) -> fs::File {
    OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .unwrap()
}

#[test]
fn the_new_program_takes_the_place_and_the_old_one_steps_aside() {
    let bench = Bench::new("place-swap");
    let placed = bench.swapped().unwrap();
    assert_eq!(placed.program(), bench.program);
    assert_eq!(bench.program(), b"new");
    assert_eq!(fs::read(&placed.names.old).unwrap(), b"old");
    assert_eq!(bench.files().len(), 2);
}

#[test]
fn undone_everything_is_as_it_was() {
    let bench = Bench::new("place-undo");
    assert!(bench.swapped().unwrap().undo());
    assert_eq!(bench.program(), b"old");
    assert_eq!(bench.files(), ["notch.exe"]);
    // Also when somebody took the new one away meanwhile.
    let placed = bench.swapped().unwrap();
    fs::remove_file(&bench.program).unwrap();
    assert!(placed.undo());
    assert_eq!(bench.program(), b"old");
}

#[test]
fn a_program_that_cannot_step_aside_stays_and_the_download_goes() {
    let bench = Bench::new("place-locked");
    let lock = in_the_way(&bench.program);
    assert_eq!(bench.swapped().unwrap_err(), Trouble::NotPlaced);
    drop(lock);
    assert_eq!(bench.program(), b"old");
    assert_eq!(bench.files(), ["notch.exe"]);
}

#[test]
fn when_the_new_program_cannot_take_the_place_the_old_one_comes_back() {
    let bench = Bench::new("place-second-step");
    let (names, new) = bench.held();
    let refuse = |program: &Path| {
        assert!(!program.exists());
        Err(io::ErrorKind::PermissionDenied.into())
    };
    let result = swap_with(&bench.program, names, refuse);
    assert_eq!(result.unwrap_err(), Trouble::NotPlaced);
    drop(new);
    assert_eq!(bench.program(), b"old");
    assert_eq!(bench.files(), ["notch.exe"]);
}

#[test]
fn a_file_that_somebody_puts_at_the_path_is_not_written_over() {
    let bench = Bench::new("place-foreign");
    let (names, new) = bench.held();
    let old = names.old.clone();
    let result = swap_with(&bench.program, names, |program| {
        fs::write(program, b"somebody else's").unwrap();
        new.settle(program)
    });
    assert_eq!(result.unwrap_err(), Trouble::NotPlaced);
    assert_eq!(bench.program(), b"somebody else's");
    // The old program is kept under its other name.
    assert_eq!(fs::read(old).unwrap(), b"old");
    assert_eq!(bench.files().len(), 2);
}

#[test]
fn a_scanner_that_has_the_new_program_open_only_delays_the_way_back() {
    let bench = Bench::new("place-scanner");
    let placed = bench.swapped().unwrap();
    let scanner = in_the_way(&bench.program);
    let closer = thread::spawn(move || {
        thread::sleep(3 * PUT_BACK_PAUSE);
        drop(scanner);
    });
    assert!(placed.undo());
    closer.join().unwrap();
    assert_eq!(bench.program(), b"old");
}

#[test]
fn a_program_that_runs_can_step_aside_and_come_back() {
    let bench = Bench::new("place-running");
    let system = crate::platform::folders::system().unwrap();
    fs::remove_file(&bench.program).unwrap();
    fs::copy(system.join("ping.exe"), &bench.program).unwrap();
    let old = bench.program();
    let running = crate::platform::process::Command::new(&bench.program)
        .arg("-n")
        .arg("30")
        .arg("127.0.0.1")
        .start_apart()
        .unwrap();
    // Nobody can remove it, and it is not written over.
    assert!(fs::remove_file(&bench.program).is_err());
    let placed = bench.swapped().unwrap();
    assert_eq!(bench.program(), b"new");
    tidy(&bench.program);
    assert_eq!(fs::read(&placed.names.old).unwrap(), old);
    assert!(placed.undo());
    assert!(bench.program() == old);
    assert!(running.stop(std::time::Duration::from_secs(30)));
}

#[test]
fn what_an_update_left_behind_is_tidied_and_nothing_else() {
    let bench = Bench::new("place-tidy");
    let put = |name: &str| fs::write(bench.folder.path().join(name), b"x").unwrap();
    let ours = [
        "notch.exe.update-0123456789abcdef",
        "notch.exe.old-fedcba9876543210",
    ];
    let others = [
        "notch.exe.old",
        "notch.exe.old-1",
        "notch.exe.old-2026-09-24-backup",
        "notch.exe.old-fedcba987654321",
        "notch.exe.old-fedcba98765432100",
        "notch.exe.old-FEDCBA9876543211",
        "notch.exe.update-0123456789abcdef.txt",
        "notch.exe.update-0123456789abcdeg",
        "my notch.exe.old-fedcba9876543210",
        "other.exe.old-fedcba9876543210",
        "notch.old-fedcba9876543210",
    ];
    ours.iter().chain(&others).for_each(|name| put(name));
    let folder = "notch.exe.old-0000000000000000";
    fs::create_dir(bench.folder.path().join(folder)).unwrap();
    tidy(&bench.program);
    let left = bench.files();
    assert!(ours.iter().all(|name| !left.contains(&(*name).to_owned())));
    assert!(others.iter().all(|name| left.contains(&(*name).to_owned())));
    assert!(left.contains(&folder.to_owned()));
    assert!(left.contains(&"notch.exe".to_owned()));
    assert_eq!(left.len(), others.len() + 2);
}

#[test]
fn a_leftover_that_is_in_use_waits_for_the_next_time() {
    let bench = Bench::new("place-in-use");
    let names = Names::beside(&bench.program).unwrap();
    fs::write(&names.old, b"x").unwrap();
    let user = in_the_way(&names.old);
    tidy(&bench.program);
    assert!(names.old.exists());
    drop(user);
    tidy(&bench.program);
    assert!(!names.old.exists());
}

#[test]
fn names_stand_beside_the_program_and_are_new_each_time() {
    let program = Path::new("C:\\Apps\\Notch \u{e9}\\my notch.exe");
    let (one, other) = (
        Names::beside(program).unwrap(),
        Names::beside(program).unwrap(),
    );
    assert_ne!(one, other);
    for path in [&one.new, &one.old] {
        assert_eq!(path.parent(), program.parent());
        let name = path.file_name().unwrap();
        assert!(is_leftover(name, program.file_name().unwrap()));
    }
    assert!(Names::beside(Path::new(r"C:\")).is_err());
}
