//! Where each AI tool keeps its settings.
//!
//! Working this out is a pure function of a few folders, so tests can
//! point it anywhere. Only [`Roots::from_env`] looks at the real user.

use std::path::{Path, PathBuf};

use crate::ai::Tool;

/// The folders everything is found from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Roots {
    /// The user's profile folder.
    pub home: Option<PathBuf>,
    /// The user's roaming application data.
    pub roaming: Option<PathBuf>,
    /// Where Claude Code was told to keep its settings instead of in the
    /// profile folder.
    pub claude_config_dir: Option<PathBuf>,
    /// Where Codex was told to keep its settings instead.
    pub codex_home: Option<PathBuf>,
}

impl Roots {
    /// The folders of the user who runs this process.
    pub fn from_env() -> Self {
        let folder = |name| {
            std::env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        Self {
            home: folder("USERPROFILE"),
            roaming: folder("APPDATA"),
            claude_config_dir: folder("CLAUDE_CONFIG_DIR"),
            codex_home: folder("CODEX_HOME"),
        }
    }

    /// Folders that belong to a test profile, below its data folder. The
    /// tools of the user are not in them.
    #[cfg(any(test, feature = "dev"))]
    pub fn below(folder: &Path) -> Self {
        Self {
            home: Some(folder.join("home")),
            roaming: Some(folder.join("roaming")),
            claude_config_dir: None,
            codex_home: None,
        }
    }
}

/// The files of one tool that linking touches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    /// What has to exist for the tool to count as installed.
    pub sign: PathBuf,
    /// The file that lists MCP servers.
    pub servers: PathBuf,
    /// The file that lists hooks, when that is another file.
    pub hooks: Option<PathBuf>,
}

/// Where `tool` keeps its settings. Nothing when the folder it would be
/// under is not known.
pub fn places(tool: Tool, roots: &Roots) -> Option<Places> {
    match tool {
        Tool::ClaudeCode => {
            // With a settings folder of its own, both files live in it.
            let (servers, hooks) = match &roots.claude_config_dir {
                Some(folder) => (folder.join(".claude.json"), folder.join("settings.json")),
                None => {
                    let home = roots.home.as_deref()?;
                    (
                        home.join(".claude.json"),
                        home.join(".claude").join("settings.json"),
                    )
                }
            };
            Some(Places {
                sign: servers.clone(),
                servers,
                hooks: Some(hooks),
            })
        }
        Tool::ClaudeDesktop => {
            let folder = roots.roaming.as_deref()?.join("Claude");
            Some(Places {
                servers: folder.join("claude_desktop_config.json"),
                sign: folder,
                hooks: None,
            })
        }
        Tool::Codex => {
            let folder = match &roots.codex_home {
                Some(folder) => folder.clone(),
                None => roots.home.as_deref()?.join(".codex"),
            };
            Some(Places {
                servers: folder.join("config.toml"),
                sign: folder,
                hooks: None,
            })
        }
    }
}

impl Places {
    /// Whether the tool is on this PC, as far as its settings show.
    pub fn installed(&self) -> bool {
        self.sign.exists()
    }

    /// The folder a settings file is in.
    pub(super) fn folder_exists(file: &Path) -> bool {
        file.parent().is_some_and(Path::is_dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roots() -> Roots {
        Roots {
            home: Some(PathBuf::from(r"C:\Users\someone")),
            roaming: Some(PathBuf::from(r"C:\Users\someone\AppData\Roaming")),
            claude_config_dir: None,
            codex_home: None,
        }
    }

    #[test]
    fn each_tool_has_its_usual_places() {
        let code = places(Tool::ClaudeCode, &roots()).unwrap();
        assert_eq!(code.servers, Path::new(r"C:\Users\someone\.claude.json"));
        assert_eq!(
            code.hooks.as_deref(),
            Some(Path::new(r"C:\Users\someone\.claude\settings.json"))
        );
        assert_eq!(code.sign, code.servers);

        let desktop = places(Tool::ClaudeDesktop, &roots()).unwrap();
        assert_eq!(
            desktop.servers,
            Path::new(r"C:\Users\someone\AppData\Roaming\Claude\claude_desktop_config.json")
        );
        assert_eq!(
            desktop.sign,
            Path::new(r"C:\Users\someone\AppData\Roaming\Claude")
        );
        assert_eq!(desktop.hooks, None);

        let codex = places(Tool::Codex, &roots()).unwrap();
        assert_eq!(
            codex.servers,
            Path::new(r"C:\Users\someone\.codex\config.toml")
        );
        assert_eq!(codex.sign, Path::new(r"C:\Users\someone\.codex"));
        assert_eq!(codex.hooks, None);
    }

    #[test]
    fn a_tool_told_to_keep_its_settings_elsewhere_is_found_there() {
        let moved = Roots {
            claude_config_dir: Some(PathBuf::from(r"D:\cfg\claude")),
            codex_home: Some(PathBuf::from(r"D:\cfg\codex")),
            ..roots()
        };
        let code = places(Tool::ClaudeCode, &moved).unwrap();
        assert_eq!(code.servers, Path::new(r"D:\cfg\claude\.claude.json"));
        assert_eq!(
            code.hooks.as_deref(),
            Some(Path::new(r"D:\cfg\claude\settings.json"))
        );
        let codex = places(Tool::Codex, &moved).unwrap();
        assert_eq!(codex.servers, Path::new(r"D:\cfg\codex\config.toml"));
        // The desktop app has no such setting.
        assert_eq!(
            places(Tool::ClaudeDesktop, &moved),
            places(Tool::ClaudeDesktop, &roots())
        );
    }

    #[test]
    fn without_the_folder_it_would_be_under_a_tool_has_no_places() {
        let nothing = Roots::default();
        for tool in Tool::ALL {
            assert_eq!(places(tool, &nothing), None);
        }
        let only_moved = Roots {
            claude_config_dir: Some(PathBuf::from(r"D:\cfg\claude")),
            codex_home: Some(PathBuf::from(r"D:\cfg\codex")),
            ..Roots::default()
        };
        assert!(places(Tool::ClaudeCode, &only_moved).is_some());
        assert!(places(Tool::Codex, &only_moved).is_some());
        assert_eq!(places(Tool::ClaudeDesktop, &only_moved), None);
    }
}
