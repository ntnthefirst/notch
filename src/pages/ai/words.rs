//! The words the page says more than once.

use crate::ai::Tool;
use crate::strings::{Lang, Text};
use crate::theme::clock::{HOUR_MS, MINUTE_MS};

/// The name of who asks or works.
pub(super) fn tool_name(tool: Option<Tool>, lang: Lang) -> &'static str {
    tool.map_or(Text::AiUnknownTool.get(lang), Tool::name)
}

/// The parts that say something, with a dot between them.
pub(super) fn joined(parts: &[&str]) -> String {
    let said: Vec<&str> = parts.iter().copied().filter(|p| !p.is_empty()).collect();
    said.join(" \u{b7} ")
}

/// How long something has been going on, to the minute.
pub(super) fn lasted(lang: Lang, ms: u64) -> String {
    let (amount, unit) = match ms {
        _ if ms < MINUTE_MS => return Text::AiJustNow.get(lang).to_owned(),
        _ if ms < HOUR_MS => (ms / MINUTE_MS, Text::UnitMinutes),
        _ => (ms / HOUR_MS, Text::UnitHours),
    };
    format!("{amount} {}", unit.get(lang))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_that_passed_is_counted_down_to_whole_minutes() {
        assert_eq!(lasted(Lang::Nl, 59_999), "net");
        assert_eq!(lasted(Lang::En, 185_000), "3 min");
        assert_eq!(lasted(Lang::Nl, 2 * HOUR_MS + 1), "2 u");
        assert_eq!(joined(&["Codex", "", "site"]), "Codex \u{b7} site");
    }
}
