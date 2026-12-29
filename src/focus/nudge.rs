//! The gentle nudge: a hint when a distracting app stays in front during a
//! focus session. It is only a value for the host to show. Nothing is
//! blocked, closed or taken away.

use crate::smart::app;
use crate::strings::Text;
use crate::theme::focus as tuning;

/// Which apps count as distracting, and how patient the nudge is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NudgeRules {
    apps: Vec<String>,
    /// A distracting app may stay in front this long first.
    pub after_ms: u64,
    /// The same app is not nudged about again within this time.
    pub interval_ms: u64,
}

impl NudgeRules {
    /// Rules for the apps the user picked, given as program names in any
    /// spelling. Names that cannot be remembered are left out.
    pub fn new<S: AsRef<str>>(apps: &[S], after_ms: u64, interval_ms: u64) -> Self {
        let mut keys: Vec<String> = apps
            .iter()
            .filter_map(|process| app::key(process.as_ref()))
            .collect();
        keys.sort();
        keys.dedup();
        Self {
            apps: keys,
            after_ms,
            interval_ms,
        }
    }

    /// The distracting apps, as [`app::key`] names them, in sorted order.
    pub fn apps(&self) -> &[String] {
        &self.apps
    }

    pub fn is_distracting(&self, process: &str) -> bool {
        app::key(process).is_some_and(|key| self.apps.binary_search(&key).is_ok())
    }
}

impl Default for NudgeRules {
    fn default() -> Self {
        Self::new(
            tuning::DISTRACTING_APPS,
            tuning::NUDGE_AFTER_MS,
            tuning::NUDGE_INTERVAL_MS,
        )
    }
}

/// A hint to show: this app has been in front for a while.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nudge {
    /// The app, as [`app::key`] names it.
    pub app: String,
}

impl Nudge {
    /// What the hint says.
    pub const TEXT: Text = Text::FocusNudge;
}

/// Watches which app is in front and decides when a nudge is due.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nudger {
    rules: NudgeRules,
    /// The distracting app in front, and since when.
    front: Option<(String, u64)>,
    /// When each app was last nudged about.
    nudged_at_ms: Vec<(String, u64)>,
    count: u32,
}

impl Nudger {
    pub const fn new(rules: NudgeRules) -> Self {
        Self {
            rules,
            front: None,
            nudged_at_ms: Vec::new(),
            count: 0,
        }
    }

    /// Tells which app is in front at `now_ms`; `None` when no window is.
    /// Returns a nudge when one is due. Call it when another window comes
    /// in front, and again at [`Nudger::due_at_ms`].
    pub fn observe(&mut self, process: Option<&str>, now_ms: u64) -> Option<Nudge> {
        let Some(key) = process
            .and_then(app::key)
            .filter(|key| self.rules.apps.binary_search(key).is_ok())
        else {
            self.front = None;
            return None;
        };
        let same = self.front.as_ref().is_some_and(|(name, _)| *name == key);
        if !same {
            self.front = Some((key.clone(), now_ms));
        }
        if self.due_at_ms().is_none_or(|due| now_ms < due) {
            return None;
        }
        match self.nudged_at_ms.iter_mut().find(|(name, _)| *name == key) {
            Some((_, at)) => *at = now_ms,
            None => self.nudged_at_ms.push((key.clone(), now_ms)),
        }
        self.count = self.count.saturating_add(1);
        Some(Nudge { app: key })
    }

    /// The user looked away from the screen on purpose, as in a pause: how
    /// long an app has been in front starts over.
    pub fn look_away(&mut self) {
        self.front = None;
    }

    /// When the next nudge is due if the app in front stays there. `None`
    /// while no distracting app is in front.
    pub fn due_at_ms(&self) -> Option<u64> {
        let (name, since) = self.front.as_ref()?;
        let patience_over = since.saturating_add(self.rules.after_ms);
        let quiet_over = self
            .nudged_at_ms
            .iter()
            .find(|(nudged, _)| nudged == name)
            .map_or(0, |(_, at)| at.saturating_add(self.rules.interval_ms));
        Some(patience_over.max(quiet_over))
    }

    /// How many nudges were given.
    pub const fn count(&self) -> u32 {
        self.count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strings::Lang;
    use crate::theme::clock::{MINUTE_MS, SECOND_MS};

    const AFTER: u64 = MINUTE_MS;
    const INTERVAL: u64 = 10 * MINUTE_MS;
    const HOUR: u64 = 60 * MINUTE_MS;

    fn nudger() -> Nudger {
        Nudger::new(NudgeRules::new(
            &["Discord.exe", "steam.exe"],
            AFTER,
            INTERVAL,
        ))
    }

    fn nudge(app: &str) -> Option<Nudge> {
        Some(Nudge {
            app: app.to_owned(),
        })
    }

    #[test]
    fn a_distracting_app_gets_a_nudge_after_the_threshold() {
        let mut nudger = nudger();
        assert_eq!(nudger.due_at_ms(), None);
        assert_eq!(nudger.observe(Some("discord.exe"), 1_000), None);
        assert_eq!(nudger.due_at_ms(), Some(1_000 + AFTER));
        assert_eq!(nudger.observe(Some("discord.exe"), AFTER + 999), None);
        assert_eq!(
            nudger.observe(Some("DISCORD.EXE"), AFTER + 1_000),
            nudge("discord")
        );
        assert_eq!(nudger.count(), 1);
    }

    #[test]
    fn other_apps_are_left_alone() {
        let mut nudger = nudger();
        for minute in 0..30 {
            assert_eq!(nudger.observe(Some("code.exe"), minute * MINUTE_MS), None);
            assert_eq!(nudger.due_at_ms(), None);
        }
        assert_eq!(nudger.observe(None, 31 * MINUTE_MS), None);
        assert_eq!(nudger.count(), 0);
    }

    #[test]
    fn a_short_visit_gets_no_nudge_and_the_patience_starts_over() {
        let mut nudger = nudger();
        nudger.observe(Some("discord.exe"), 0);
        assert_eq!(nudger.observe(Some("code.exe"), AFTER - SECOND_MS), None);
        // Back again: the earlier visit does not count towards this one.
        let back = AFTER + SECOND_MS;
        assert_eq!(nudger.observe(Some("discord.exe"), back), None);
        assert_eq!(nudger.due_at_ms(), Some(back + AFTER));
        assert_eq!(
            nudger.observe(Some("discord.exe"), back + AFTER),
            nudge("discord")
        );
    }

    #[test]
    fn one_app_gets_at_most_one_nudge_per_interval() {
        let mut nudger = nudger();
        nudger.observe(Some("discord.exe"), 0);
        assert_eq!(nudger.observe(Some("discord.exe"), AFTER), nudge("discord"));
        // It stays in front: no second nudge until the interval is over.
        assert_eq!(nudger.due_at_ms(), Some(AFTER + INTERVAL));
        for passed in (0..2 * MINUTE_MS).step_by(15_000) {
            assert_eq!(nudger.observe(Some("discord.exe"), AFTER + passed), None);
        }
        // Leaving and coming back does not get around it either.
        nudger.observe(Some("code.exe"), AFTER + 2 * MINUTE_MS);
        nudger.observe(Some("discord.exe"), AFTER + 3 * MINUTE_MS);
        assert_eq!(nudger.due_at_ms(), Some(AFTER + INTERVAL));
        assert_eq!(
            nudger.observe(Some("discord.exe"), AFTER + 5 * MINUTE_MS),
            None
        );
        assert_eq!(
            nudger.observe(Some("discord.exe"), AFTER + INTERVAL),
            nudge("discord")
        );
        assert_eq!(nudger.count(), 2);
    }

    #[test]
    fn each_app_has_its_own_interval() {
        let mut nudger = nudger();
        nudger.observe(Some("discord.exe"), 0);
        assert_eq!(nudger.observe(Some("discord.exe"), AFTER), nudge("discord"));
        nudger.observe(Some("steam.exe"), AFTER + SECOND_MS);
        assert_eq!(
            nudger.observe(Some("steam.exe"), 2 * AFTER + SECOND_MS),
            nudge("steam")
        );
        assert_eq!(nudger.count(), 2);
    }

    #[test]
    fn looking_away_starts_the_patience_over() {
        let mut nudger = nudger();
        nudger.observe(Some("discord.exe"), 0);
        nudger.look_away();
        assert_eq!(nudger.due_at_ms(), None);
        assert_eq!(nudger.observe(Some("discord.exe"), AFTER), None);
        assert_eq!(
            nudger.observe(Some("discord.exe"), 2 * AFTER),
            nudge("discord")
        );
    }

    #[test]
    fn the_user_picks_the_apps_in_any_spelling() {
        let rules = NudgeRules::new(
            &[
                r"C:\Games\Steam.exe",
                "DISCORD",
                "discord.exe",
                "",
                "bad\tname",
            ],
            AFTER,
            INTERVAL,
        );
        assert_eq!(rules.apps(), ["discord", "steam"]);
        assert!(rules.is_distracting("Discord.exe"));
        assert!(rules.is_distracting("steam"));
        assert!(!rules.is_distracting("steamwebhelper.exe"));
        assert!(!rules.is_distracting(""));

        let nobody: [&str; 0] = [];
        let mut nudger = Nudger::new(NudgeRules::new(&nobody, AFTER, INTERVAL));
        nudger.observe(Some("discord.exe"), 0);
        assert_eq!(nudger.observe(Some("discord.exe"), HOUR), None);
    }

    #[test]
    fn the_rules_out_of_the_box_are_usable() {
        let rules = NudgeRules::default();
        assert_eq!(rules.apps().len(), tuning::DISTRACTING_APPS.len());
        for process in tuning::DISTRACTING_APPS {
            assert!(rules.is_distracting(process), "{process}");
        }
        assert!(rules.after_ms > 0 && rules.interval_ms >= rules.after_ms);
        for lang in Lang::ALL {
            assert!(!Nudge::TEXT.get(lang).is_empty());
        }
    }
}
