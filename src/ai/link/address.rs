//! The address a tool can be linked to, and whether a link still has the
//! right one.

use super::record;
use crate::ai::Tool;
use crate::mcp::http::Key;
use crate::storage::DataDir;

/// Where the running app serves the tools, and the key to it.
#[derive(Clone, Copy, Debug)]
pub struct Address<'a> {
    pub url: &'a str,
    pub key: &'a Key,
}

/// What a link tells the tool to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// Start a helper program.
    Program,
    /// Talk to the address that is in use now.
    Address,
    /// Talk to an address or with a key that is no longer right.
    OldAddress,
}

/// What the link to `tool` tells it to do, with `now` the address in use.
/// Nothing when there is no link.
pub fn route(tool: Tool, records: &DataDir, now: Option<&Address<'_>>) -> Option<Route> {
    let all = record::load(records).ok()?;
    // The server is always in the first file.
    let server = all.of(tool)?.first()?;
    if !server.secret {
        return Some(Route::Program);
    }
    let right = now.is_some_and(|now| server.says(now.url) && server.says(now.key.expose()));
    Some(if right {
        Route::Address
    } else {
        Route::OldAddress
    })
}

/// Whether a tool is linked to an address, be it an old one. Also when the
/// record cannot be read: then one may be.
pub fn any_address(records: &DataDir) -> bool {
    record::load(records).map_or(true, |all| {
        let first = |tool| all.of(tool).and_then(<[_]>::first);
        Tool::ALL
            .into_iter()
            .filter_map(first)
            .any(|server| server.secret)
    })
}

/// Whether `tool` can talk to an address, or only start a program.
pub const fn takes_address(tool: Tool) -> bool {
    !matches!(tool, Tool::ClaudeDesktop)
}
