//! Moving files: an offered file to the phone, and a file from the phone
//! into the receive folder.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use super::super::http::{Reply, Status};
use super::super::json;
use super::super::names;
use super::super::session::Refusal;
use super::connection::{JSON_TYPE, send};
use super::link::Link;
use crate::platform::files::rename_to_free_name;
use crate::strings::Text;
use crate::theme::phone::CHUNK_BYTES;

const DOWNLOAD_TYPE: &str = "application/octet-stream";
/// A file that is still coming in carries this after its name.
const PART_SUFFIX: &str = ".part";
/// How often a name is looked for again when another upload took it first.
const NAME_ATTEMPTS: usize = 8;

/// The largest step that fits both the buffer and what is left to move.
fn step(buffer: usize, remaining: u64) -> usize {
    buffer.min(usize::try_from(remaining).unwrap_or(usize::MAX))
}

/// Sends the offered file with this index. The index is all a request can
/// name; the path comes from the list the app made.
pub fn send_file(link: &mut Link, index: usize) -> Option<Status> {
    let Some(offered) = link.shared.offered().into_iter().nth(index) else {
        return Some(Status::NotFound);
    };
    let Ok(mut file) = File::open(&offered.path) else {
        return Some(Status::NotFound);
    };
    let length = match file.metadata() {
        Ok(metadata) if metadata.is_file() => metadata.len(),
        _ => return Some(Status::NotFound),
    };

    link.shared
        .session(|session, now| session.transfer_started(link.id, now));
    let reply = Reply {
        download_name: Some(&offered.name),
        ..Reply::with_body(DOWNLOAD_TYPE, length)
    };
    link.write_all(&reply.head())?;
    let mut chunk = vec![0_u8; CHUNK_BYTES];
    let mut remaining = length;
    while remaining > 0 {
        let wanted = step(chunk.len(), remaining);
        // A file that got shorter ends the connection early, so the phone
        // sees a failed download and not a damaged file.
        let count = file
            .read(&mut chunk[..wanted])
            .ok()
            .filter(|count| *count > 0)?;
        link.write_all(&chunk[..count])?;
        remaining -= count as u64;
        // Counted per chunk that is out, not per byte: a phone that takes
        // a byte now and then still runs out of time.
        link.shared
            .session(|session, now| session.progress(link.id, now));
    }
    link.shared
        .session(|session, now| session.downloaded(index, now));
    None
}

/// Receives an upload of `length` bytes. `already` holds the part of the
/// body that arrived together with the head.
pub fn receive_file(
    link: &mut Link,
    raw_name: &str,
    length: u64,
    already: &[u8],
) -> Option<Status> {
    let reserved = link
        .shared
        .session(|session, _| session.reserve(link.id, length));
    if let Err(refusal) = reserved {
        return Some(match refusal {
            Refusal::FileTooLarge => Status::PayloadTooLarge,
            Refusal::SessionFull => Status::InsufficientStorage,
            _ => Status::Unavailable,
        });
    }
    link.shared
        .session(|session, now| session.transfer_started(link.id, now));

    let fallback = Text::PhoneUnnamedFile.get(link.shared.language);
    let wanted = names::sanitize(raw_name, fallback);
    let Some(mut incoming) = Incoming::create(&link.shared.folder, wanted) else {
        return Some(Status::ServerError);
    };
    match incoming.fill(link, length, already) {
        Ok(()) => {}
        // Nobody is left to answer.
        Err(Failure::Client) => return None,
        Err(Failure::Disk) => return Some(Status::ServerError),
    }
    let Some(name) = incoming.keep() else {
        return Some(Status::ServerError);
    };
    let body = json::saved(&name);
    link.shared
        .session(|session, now| session.received(link.id, name, now));
    let reply = Reply {
        status: Status::Created,
        ..Reply::with_body(JSON_TYPE, body.len() as u64)
    };
    send(link, &reply, body.as_bytes())
}

enum Failure {
    /// The phone stopped sending, or was cut off.
    Client,
    /// The file could not be written.
    Disk,
}

/// A file on its way in. It is written under a `.part` name and only gets
/// its real name once it is complete; until then, dropping it removes the
/// partial file again.
struct Incoming {
    folder: PathBuf,
    wanted: String,
    name: String,
    part: PathBuf,
    file: Option<File>,
    kept: bool,
}

/// Whether a name, or the partial file of an upload that wants it, exists.
/// A name that cannot be checked counts as taken.
fn is_taken(folder: &Path, name: &str) -> bool {
    let exists = |path: PathBuf| path.try_exists().unwrap_or(true);
    exists(folder.join(name)) || exists(folder.join(format!("{name}{PART_SUFFIX}")))
}

impl Incoming {
    /// Claims a free name in the folder by creating its partial file.
    fn create(folder: &Path, wanted: String) -> Option<Self> {
        for _ in 0..NAME_ATTEMPTS {
            let name = names::free_name(&wanted, |candidate| is_taken(folder, candidate))?;
            let part = folder.join(format!("{name}{PART_SUFFIX}"));
            // Creating fails when the file exists, so two uploads can never
            // share a partial file.
            match OpenOptions::new().write(true).create_new(true).open(&part) {
                Ok(file) => {
                    return Some(Self {
                        folder: folder.to_owned(),
                        wanted,
                        name,
                        part,
                        file: Some(file),
                        kept: false,
                    });
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(_) => return None,
            }
        }
        None
    }

    /// Writes the body to the partial file.
    fn fill(&mut self, link: &mut Link, length: u64, already: &[u8]) -> Result<(), Failure> {
        let file = self.file.as_mut().ok_or(Failure::Disk)?;
        // Anything beyond the stated length is not part of this file.
        let first = &already[..step(already.len(), length)];
        file.write_all(first).map_err(|_| Failure::Disk)?;
        let mut remaining = length - first.len() as u64;
        let mut chunk = vec![0_u8; CHUNK_BYTES];
        let mut uncounted = 0;
        while remaining > 0 {
            let wanted = step(chunk.len(), remaining);
            let count = link.read(&mut chunk[..wanted]).ok_or(Failure::Client)?;
            file.write_all(&chunk[..count]).map_err(|_| Failure::Disk)?;
            remaining -= count as u64;
            // Counted per chunk that is in, not per byte: a phone that
            // sends a byte now and then still runs out of time.
            uncounted += count;
            if uncounted >= CHUNK_BYTES {
                uncounted = 0;
                link.shared
                    .session(|session, now| session.progress(link.id, now));
            }
        }
        file.flush().map_err(|_| Failure::Disk)
    }

    /// Gives the complete file its real name and returns that name. The
    /// move never replaces a file: when the name was taken in the meantime,
    /// the next free one is used.
    fn keep(mut self) -> Option<String> {
        // Windows does not rename a file that is still open for writing.
        self.file = None;
        for _ in 0..NAME_ATTEMPTS {
            match rename_to_free_name(&self.part, &self.folder.join(&self.name)) {
                Ok(()) => {
                    self.kept = true;
                    return Some(std::mem::take(&mut self.name));
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                    let folder = &self.folder;
                    self.name = names::free_name(&self.wanted, |name| is_taken(folder, name))?;
                }
                Err(_) => return None,
            }
        }
        None
    }
}

impl Drop for Incoming {
    fn drop(&mut self) {
        if !self.kept {
            // Close first: an open file cannot be removed. Only our own
            // partial file is ever deleted.
            self.file = None;
            let _ = fs::remove_file(&self.part);
        }
    }
}
