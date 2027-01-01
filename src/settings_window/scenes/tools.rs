//! Made-up AI tools and their address.

use crate::ai::Tool;
use crate::ai::link::Route;
use crate::pages::ai::Connected;
use crate::settings_window::{Model, ToolState};

/// One that is linked, one that could be and one that is not there.
pub(super) fn linked() -> Vec<ToolState> {
    let tools = Tool::ALL.into_iter();
    tools
        .map(|tool| ToolState {
            tool,
            installed: tool != Tool::Codex,
            linked: tool == Tool::ClaudeCode,
            busy: false,
            route: (tool == Tool::ClaudeCode).then_some(Route::Address),
            files: files(tool),
        })
        .collect()
}

/// The files linking each tool changes, written as the app writes them.
fn files(tool: Tool) -> Vec<String> {
    let files: &[&str] = match tool {
        Tool::ClaudeCode => &[r"~\.claude.json", r"~\.claude\settings.json"],
        Tool::ClaudeDesktop => &[r"~\AppData\Roaming\Claude\claude_desktop_config.json"],
        Tool::Codex => &[r"~\.codex\config.toml"],
    };
    files.iter().map(|&file| file.to_owned()).collect()
}

pub(super) fn connection() -> Connected {
    Connected {
        on: true,
        url: Some("http://127.0.0.1:47600/mcp".to_owned()),
    }
}

/// The address is off, which a linked tool notices.
pub(super) fn switch_off(model: &mut Model) {
    model.connection = Some(Connected {
        on: false,
        url: None,
    });
    model.tools[0].route = Some(Route::OldAddress);
}

/// One link has the key of before, another starts a program.
pub(super) fn grow_old(model: &mut Model) {
    for (at, route) in [
        (0, Route::OldAddress),
        (1, Route::Program),
        (2, Route::Program),
    ] {
        let tool = &mut model.tools[at];
        (tool.installed, tool.linked, tool.route) = (true, true, Some(route));
    }
}
