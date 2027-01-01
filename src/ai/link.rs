//! Linking Notch into the user's AI tools, and taking it out again.
//!
//! A link is a few lines in the settings of another program: the MCP
//! server, and the hooks where the program has them. Those files are not
//! ours. So before any change the file is copied aside, everything in it
//! that this code did not add stays as it is, what was added is written
//! down, and unlinking removes exactly that and only where it still
//! stands as written. A link is only ever made when the user asks for it.
//!
//! A tool that can talk to an [`Address`] gets that, with the key to it.
//! Claude Desktop only starts programs, so it keeps starting one.

mod address;
mod entries;
mod file;
mod json_file;
mod paths;
mod record;
mod toml;

pub use address::{Address, Route, any_address, route, takes_address};
pub use paths::{Places, Roots, places};

use std::path::Path;

use super::Tool;
use crate::json::Value;
use crate::json::patch::{self, Addition, PatchError};
use crate::storage::DataDir;
use crate::strings::Text;
use entries::{address_entry, hook_entries, notify_block, server_block, server_entry};
use file::{FileError, Original};
use record::{Added, FileRecord, RecordError, Records};

/// How a link turned out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Linked {
    /// The MCP server and, where the tool has them, the hooks.
    Full,
    /// The MCP server only: the tool's hook setting is taken or cannot be
    /// read, and was left alone.
    WithoutHooks,
}

/// How an unlink turned out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlinked {
    /// Everything that was added is gone.
    Done,
    /// What the user changed since was left where it is.
    Partly,
    /// There was no link.
    Nothing,
}

/// Why nothing was linked or unlinked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkError {
    /// The tool is not on this PC.
    Missing,
    AlreadyLinked,
    /// The tool already has an entry by Notch's name that is not ours.
    Occupied,
    /// The settings file is not something this code fully understands.
    Unreadable,
    /// The settings file changed while it was being worked on.
    Changed,
    Write,
    /// The record of what was added cannot be read or written.
    Record,
}

impl Linked {
    /// The sentence for the user.
    pub const fn text(self) -> Text {
        match self {
            Self::Full => Text::AiLinked,
            Self::WithoutHooks => Text::AiLinkedWithoutHooks,
        }
    }
}

impl Unlinked {
    pub const fn text(self) -> Text {
        match self {
            Self::Done => Text::AiUnlinked,
            Self::Partly => Text::AiUnlinkedPartly,
            Self::Nothing => Text::AiNoLink,
        }
    }
}

impl LinkError {
    pub const fn text(self) -> Text {
        match self {
            Self::Missing => Text::AiToolMissing,
            Self::AlreadyLinked => Text::AiAlreadyLinked,
            Self::Occupied => Text::AiLinkOccupied,
            Self::Unreadable => Text::AiLinkUnreadable,
            Self::Changed => Text::AiLinkChanged,
            Self::Write => Text::AiLinkNotSaved,
            Self::Record => Text::AiLinkNoRecord,
        }
    }
}

impl From<FileError> for LinkError {
    fn from(error: FileError) -> Self {
        match error {
            FileError::Unreadable => Self::Unreadable,
            FileError::Changed => Self::Changed,
            FileError::Write => Self::Write,
        }
    }
}

impl From<RecordError> for LinkError {
    fn from(_: RecordError) -> Self {
        Self::Record
    }
}

/// Whether a link to `tool` stands, going by the record in `records`.
pub fn is_linked(tool: Tool, records: &DataDir) -> bool {
    record::load(records).is_ok_and(|all| all.of(tool).is_some())
}

/// How `tool` is linked, going by the record in `records`: in full, or
/// without the part that reports sessions. Nothing when it is not.
pub fn linked(tool: Tool, records: &DataDir) -> Option<Linked> {
    let all = record::load(records).ok()?;
    let files = all.of(tool)?;
    let full = match tool {
        Tool::ClaudeDesktop => true,
        // The settings file with the hooks is the second one.
        Tool::ClaudeCode => files.len() > 1,
        // The signal of each turn goes in as a piece of its own.
        Tool::Codex => files
            .iter()
            .any(|file| matches!(&file.added, Added::Toml(pieces) if pieces.len() > 1)),
    };
    Some(if full {
        Linked::Full
    } else {
        Linked::WithoutHooks
    })
}

/// Links `tool`: adds the MCP server to its settings at `places`, and `exe`
/// as hooks where the tool has them. The server is `address` for a tool
/// that takes one, and `exe` otherwise. What was added is written down in
/// `records`.
pub fn link(
    tool: Tool,
    places: &Places,
    exe: &Path,
    address: Option<&Address<'_>>,
    records: &DataDir,
    now_unix: u64,
) -> Result<Linked, LinkError> {
    let exe = exe.to_str().ok_or(LinkError::Write)?;
    if !places.installed() {
        return Err(LinkError::Missing);
    }
    let all = record::load(records)?;
    if all.of(tool).is_some() {
        return Err(LinkError::AlreadyLinked);
    }
    let mut job = Job {
        tool,
        records,
        all,
        files: Vec::new(),
        now_unix,
    };
    match tool {
        Tool::ClaudeCode => {
            let entry = address.map_or_else(|| server_entry(exe, true), address_entry);
            job.add_json(&places.servers, &[entry], address.is_some())?;
            // The server is the link. Hooks only add the session states,
            // so a settings file that cannot take them is left alone.
            let hooks = places
                .hooks
                .as_deref()
                .filter(|file| Places::folder_exists(file));
            match hooks.map(|file| job.add_json(file, &hook_entries(exe), false)) {
                Some(Ok(())) => Ok(Linked::Full),
                _ => Ok(Linked::WithoutHooks),
            }
        }
        Tool::ClaudeDesktop => {
            job.add_json(&places.servers, &[server_entry(exe, false)], false)?;
            Ok(Linked::Full)
        }
        Tool::Codex => job.add_codex(&places.servers, exe, address),
    }
}

/// One link in the making.
struct Job<'a> {
    tool: Tool,
    records: &'a DataDir,
    all: Records,
    /// What this link has added so far.
    files: Vec<FileRecord>,
    now_unix: u64,
}

impl Job<'_> {
    /// `secret` says that there is a key in the additions.
    fn add_json(
        &mut self,
        path: &Path,
        additions: &[Addition],
        secret: bool,
    ) -> Result<(), LinkError> {
        let original = file::read(path)?;
        let (mut settings, shape) = json_file::parse(original.bytes())?;
        let undo = patch::apply(&mut settings, additions).map_err(|error| match error {
            PatchError::Occupied { .. } => LinkError::Occupied,
            PatchError::WrongType { .. } => LinkError::Unreadable,
        })?;
        if undo.is_empty() {
            // The same entries are there already and nothing says they
            // are ours, so there is nothing to add and nothing to undo.
            return Err(LinkError::Occupied);
        }
        let content = json_file::render(&settings, shape);
        self.commit(&original, Added::Json(undo), secret, &content)
    }

    fn add_codex(
        &mut self,
        path: &Path,
        exe: &str,
        address: Option<&Address<'_>>,
    ) -> Result<Linked, LinkError> {
        let original = file::read(path)?;
        let text = std::str::from_utf8(original.bytes().unwrap_or_default())
            .map_err(|_| LinkError::Unreadable)?;
        if toml::ends_inside_text(text) {
            return Err(LinkError::Unreadable);
        }
        if toml::has_table(text, entries::SERVERS_TOML, entries::SERVER) {
            return Err(LinkError::Occupied);
        }
        let newline = toml::line_end(text);
        // Codex runs one program when a turn ends. One that is already
        // set is the user's own.
        let hooks = !toml::has_key(text, entries::NOTIFY_TOML);
        let top = hooks.then(|| notify_block(exe, newline));
        let end = server_block(exe, address, newline);
        let (content, pieces) = toml::add(text, top.as_deref(), Some(&end));
        let secret = address.is_some();
        self.commit(&original, Added::Toml(pieces), secret, content.as_bytes())?;
        Ok(if hooks {
            Linked::Full
        } else {
            Linked::WithoutHooks
        })
    }

    /// Writes down what is about to be added, then changes the file.
    fn commit(
        &mut self,
        original: &Original,
        added: Added,
        secret: bool,
        content: &[u8],
    ) -> Result<(), LinkError> {
        let path = original.path().to_str().ok_or(LinkError::Unreadable)?;
        self.files.push(FileRecord {
            path: path.to_owned(),
            added,
            secret,
        });
        self.all.set(self.tool, self.files.clone());
        // The record comes first. A record of something that was never
        // added does no harm; an addition without a record could never
        // be undone.
        if record::save(self.records, &self.all).is_err() {
            self.forget_last();
            return Err(LinkError::Record);
        }
        if let Err(error) = file::replace(original, content, self.now_unix) {
            self.forget_last();
            let _ = record::save(self.records, &self.all);
            return Err(error.into());
        }
        Ok(())
    }

    fn forget_last(&mut self) {
        self.files.pop();
        self.all.set(self.tool, self.files.clone());
    }
}

/// Unlinks `tool`: takes out of its settings what the record in `records`
/// says was added, wherever that still stands as written.
pub fn unlink(tool: Tool, records: &DataDir, now_unix: u64) -> Result<Unlinked, LinkError> {
    let mut all = record::load(records)?;
    let Some(files) = all.of(tool).map(<[_]>::to_vec) else {
        return Ok(Unlinked::Nothing);
    };
    let mut clean = true;
    let mut failed = None;
    let mut still_linked = Vec::new();
    for file in files {
        match take_out(&file, now_unix) {
            Ok(all_gone) => clean &= all_gone,
            // The record of this file stays, so that it can be tried again.
            Err(error) => {
                failed = Some(error);
                still_linked.push(file);
            }
        }
    }
    all.set(tool, still_linked);
    record::save(records, &all)?;
    match failed {
        Some(error) => Err(error),
        None if clean => Ok(Unlinked::Done),
        None => Ok(Unlinked::Partly),
    }
}

/// Removes from one file what was added to it. False when something of it
/// was left because the user has changed it.
fn take_out(file: &FileRecord, now_unix: u64) -> Result<bool, LinkError> {
    let original = file::read(Path::new(&file.path))?;
    let Some(bytes) = original.bytes() else {
        // The file is gone, and what was added with it.
        return Ok(true);
    };
    match &file.added {
        Added::Json(undo) => {
            let (mut settings, shape) = json_file::parse(Some(bytes))?;
            let report = patch::undo(&mut settings, undo);
            if report.removed > 0 {
                let content = as_before(original.path(), &settings)
                    .unwrap_or_else(|| json_file::render(&settings, shape));
                file::replace(&original, &content, now_unix)?;
            }
            Ok(report.kept.is_empty())
        }
        Added::Toml(pieces) => {
            let text = std::str::from_utf8(bytes).map_err(|_| LinkError::Unreadable)?;
            let removed = toml::remove(text, pieces);
            if removed.removed > 0 {
                file::replace(&original, removed.text.as_bytes(), now_unix)?;
            }
            Ok(removed.kept == 0)
        }
    }
}

/// The bytes of the newest backup beside `path` that says exactly what
/// `settings` says. Writing those back keeps the user's own layout, which
/// rendering the file anew would not.
fn as_before(path: &Path, settings: &Value) -> Option<Vec<u8>> {
    file::backups(path).find_map(|backup| {
        let bytes = file::read(&backup).ok()?.bytes()?.to_vec();
        let (before, _) = json_file::parse(Some(&bytes)).ok()?;
        (before == *settings).then_some(bytes)
    })
}

#[cfg(test)]
mod tests;
