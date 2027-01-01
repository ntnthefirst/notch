//! The AI side of the panel: what the user's AI tools are doing and what
//! they ask.
//!
//! [`hub`] is the state the AI page shows. [`service`] is how a request
//! from a helper process changes it, and [`hook`] is the helper process
//! through which a tool reports where a session stands. [`link`] puts
//! Notch into the settings of a tool and takes it out again, and
//! [`connection`] is what is remembered of the address tools can talk to.

pub mod connection;
pub mod hook;
pub mod hub;
pub mod link;
pub mod service;
pub mod text;

/// An AI tool that Notch can be linked to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    ClaudeCode,
    ClaudeDesktop,
    Codex,
}

impl Tool {
    pub const ALL: [Self; 3] = [Self::ClaudeCode, Self::ClaudeDesktop, Self::Codex];

    /// The product name, the same in every language.
    pub const fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::ClaudeDesktop => "Claude",
            Self::Codex => "Codex",
        }
    }

    /// The short code used between processes and in stored records.
    pub const fn code(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::ClaudeDesktop => "claude-desktop",
            Self::Codex => "codex",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.code() == code)
    }

    /// The tool behind the name an MCP client gives when it connects.
    /// Unknown clients are served too; they just have no tool.
    pub fn from_client_name(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        if name.contains("codex") {
            Some(Self::Codex)
        } else if name.contains("claude-code") || name.contains("claude code") {
            Some(Self::ClaudeCode)
        } else if name.contains("claude") {
            Some(Self::ClaudeDesktop)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip_and_are_distinct() {
        for tool in Tool::ALL {
            assert_eq!(Tool::from_code(tool.code()), Some(tool));
        }
        assert_eq!(Tool::from_code("Claude-Code"), None);
        assert_eq!(Tool::from_code(""), None);
    }

    #[test]
    fn clients_are_recognised_by_the_name_they_give() {
        assert_eq!(
            Tool::from_client_name("claude-code"),
            Some(Tool::ClaudeCode)
        );
        assert_eq!(
            Tool::from_client_name("claude-ai"),
            Some(Tool::ClaudeDesktop)
        );
        assert_eq!(
            Tool::from_client_name("codex-mcp-client"),
            Some(Tool::Codex)
        );
        assert_eq!(Tool::from_client_name("Codex CLI"), Some(Tool::Codex));
        assert_eq!(Tool::from_client_name("some-editor"), None);
        assert_eq!(Tool::from_client_name(""), None);
    }
}
