//! A `tar.exe` that is played: the real one belongs to Windows and is
//! never started by a test. What it makes of the arguments it is given is
//! checked by hand, see `docs/manual-checks.md`.

use std::fs;
use std::path::PathBuf;

use crate::children::fake::{FakeChildren, ended};
use crate::children::{Command, Failure, Output};

/// Programs of which `tar.exe` writes, in place of a ZIP, a text with
/// the names of the files it was told to pack.
pub fn tar() -> FakeChildren {
    let scene = FakeChildren::new();
    scene.plays(pack);
    scene
}

/// Does as the arguments say, and fails like the real one when a file it
/// has to pack is not there: with part of the work already written.
fn pack(command: &Command) -> Result<Output, Failure> {
    let home = command.started_in().unwrap();
    let told: Vec<&str> = command
        .args()
        .iter()
        .map(|argument| argument.to_str().unwrap())
        .collect();
    let at = told.iter().position(|argument| *argument == "-cf").unwrap();
    let target = home.join(told[at + 1]);
    let mut folder = PathBuf::from(home);
    let (mut packed, mut code) = (Vec::new(), 0);
    let mut names = told[at + 2..].iter();
    while let Some(name) = names.next() {
        if *name == "-C" {
            folder = PathBuf::from(names.next().unwrap());
        } else if folder.join(name).exists() {
            packed.push(*name);
        } else {
            code = 1;
        }
    }
    fs::write(target, packed.join("\n")).unwrap();
    Ok(ended(code))
}
