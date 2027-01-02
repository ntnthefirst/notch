//! Asking GitHub, and bringing the program of a release in. Runs on a
//! thread of its own: every call here can take its time.

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use super::place::{self, Names, Placed};
use super::program::{self, HEAD_BYTES};
use super::release::{Asset, Digest, Release};
use super::{Trouble, source};
use crate::net::{Fetcher, FollowError, HttpsUrl, Purpose, Request, follow_among};
use crate::platform::held_file::HeldFile;
use crate::platform::sha256::Sha256;
use crate::theme::updates::{
    ANSWER_MAX_BYTES, ANSWER_TOTAL_MS, PROGRAM_MAX_BYTES, PROGRAM_TOTAL_MS, STEP_MS,
};

const OK: u16 = 200;
const NOT_FOUND: u16 = 404;
/// How much of the file is read back in one go.
const PIECE_BYTES: usize = 64 * 1024;

/// What GitHub says about the last release.
pub fn look(network: &dyn Fetcher) -> Result<Release, Trouble> {
    let url = HttpsUrl::parse(source::LATEST, Purpose::Source).map_err(|_| Trouble::Strange)?;
    let request = Request {
        url: &url,
        accept: "application/vnd.github+json",
        etag: None,
        modified: None,
        timeout_ms: STEP_MS,
        total_ms: ANSWER_TOTAL_MS,
        max_bytes: ANSWER_MAX_BYTES,
    };
    let answer = follow_among(&request, &source::answers, &mut |request| {
        network.get(request)
    })?;
    match answer.status {
        OK => Release::read(&answer.body),
        NOT_FOUND => Err(Trouble::NoRelease),
        _ => Err(Trouble::Refused),
    }
}

/// A new version beside the program, checked and held, ready to take its
/// place. Dropping it removes the file.
#[derive(Debug)]
pub struct Ready {
    program: PathBuf,
    names: Names,
    file: HeldFile,
}

impl Ready {
    pub fn place(self) -> Result<Placed, Trouble> {
        place::swap(&self.program, self.names, self.file)
    }
}

/// Fetches `asset` to a file beside `program` and checks it there. `told`
/// hears how many bytes there are so far, and ends it with `false`.
pub fn bring(
    network: &dyn Fetcher,
    program: &Path,
    asset: &Asset,
    told: &mut dyn FnMut(u64) -> bool,
) -> Result<Ready, Trouble> {
    let names = Names::beside(program).map_err(|_| Trouble::Disk)?;
    // Before anything is fetched: a folder that Notch may not write in is
    // found out at once.
    let mut file = HeldFile::create(&names.new).map_err(|error| match error.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => Trouble::NoAccess,
        _ => Trouble::Disk,
    })?;
    let size = pour(network, asset, &mut file, told)?;
    if size != asset.size {
        return Err(Trouble::Damaged);
    }
    check(&mut file, size, &asset.sha256)?;
    Ok(Ready {
        program: program.to_path_buf(),
        names,
        file,
    })
}

/// Writes what comes in to the file, and says how much that was.
fn pour(
    network: &dyn Fetcher,
    asset: &Asset,
    file: &mut HeldFile,
    told: &mut dyn FnMut(u64) -> bool,
) -> Result<u64, Trouble> {
    let most = asset.size.min(PROGRAM_MAX_BYTES);
    let request = Request {
        url: &asset.url,
        accept: "application/octet-stream",
        etag: None,
        modified: None,
        timeout_ms: STEP_MS,
        total_ms: PROGRAM_TOTAL_MS,
        max_bytes: usize::try_from(most).unwrap_or(usize::MAX),
    };
    let mut so_far = 0;
    let mut written = true;
    let answer = follow_among(&request, &source::has_files, &mut |request| {
        network.download(request, &mut |piece| {
            written = file.write(piece).is_ok();
            so_far += piece.len() as u64;
            written && told(so_far)
        })
    });
    if !written {
        return Err(Trouble::Disk);
    }
    match answer {
        Ok(answer) if answer.status == OK => Ok(so_far),
        Ok(_) => Err(Trouble::Refused),
        // Longer than GitHub said, or from a server that is not theirs.
        Err(FollowError::Fetch(crate::net::FetchError::TooLarge)) => Err(Trouble::Damaged),
        Err(error) => Err(error.into()),
    }
}

/// Reads the file from the disk and compares it with what it should be.
/// Nobody else can have changed it in between, nor can they after this.
fn check(file: &mut HeldFile, size: u64, expected: &Digest) -> Result<(), Trouble> {
    let disk = |_| Trouble::Disk;
    let from = file.read_back().map_err(disk)?;
    let mut sum = Sha256::new().map_err(|_| Trouble::Disk)?;
    let mut head = Vec::new();
    let mut piece = vec![0_u8; PIECE_BYTES];
    let mut so_far = 0;
    loop {
        let read = from.read(&mut piece).map_err(disk)?;
        if read == 0 {
            break;
        }
        let bytes = &piece[..read];
        let room = HEAD_BYTES - head.len();
        head.extend_from_slice(&bytes[..room.min(read)]);
        sum.add(bytes).map_err(|_| Trouble::Disk)?;
        so_far += read as u64;
    }
    let sum = sum.finish().map_err(|_| Trouble::Disk)?;
    let is_right = so_far == size && sum == *expected && program::is_ours_to_run(&head);
    is_right.then_some(()).ok_or(Trouble::Damaged)
}

#[cfg(test)]
mod tests;
