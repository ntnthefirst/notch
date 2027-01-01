//! Settings: a fresh install, a viewer who changed everything, and the
//! sentences for a settings file or a shortcut that cannot be used.

use super::{Content, State};
use crate::settings::Settings;
use crate::settings::appearance::Surface;
use crate::settings::general::{Language, Mode};
use crate::settings::pages::{Page, PageOrder, PageSet};
use crate::settings::shortcut::{Shortcut, altgr_clashes, clash_sentence};
use crate::settings::store::{note_sentence, save_failed_sentence};
use crate::storage::Note;
use crate::strings::Lang;

/// Empty is a fresh install: nothing was changed yet. Settings are read
/// before anything shows, so there is nothing to wait for.
pub const STATES: &[State] = &[State::Full, State::Empty, State::Failing, State::Busy];

/// The shortcuts of a viewer who set their own.
const TOGGLE: &str = "Ctrl+Shift+Space";
const CLIPBOARD: &str = "Win+Alt+V";
/// A shortcut that takes a character away from some keyboards.
const CLASHING: &str = "Ctrl+Alt+E";
/// What someone types who forgets that a shortcut needs Ctrl, Alt or Win.
const NOT_A_SHORTCUT: &str = "N";
/// The copy that was kept of a settings file that could not be read.
const KEPT_COPY: &str = "settings.damaged-1.json";
/// The pages a viewer who changed things switched off, and those that
/// are left on when nearly everything is off.
const SWITCHED_OFF: [Page; 2] = [Page::Calls, Page::Ai];
const LEFT_ON: [Page; 2] = [Page::Home, Page::Calendar];

pub struct Sample {
    pub settings: Settings,
    /// What the page says about a file that was not used, a save that
    /// failed, or a shortcut that cannot be set.
    pub problems: Vec<String>,
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let shortcuts = &self.settings.shortcuts;
        let keys = [shortcuts.toggle, shortcuts.clipboard].map(|shortcut| {
            shortcut
                .map(|shortcut| shortcut.to_string())
                .unwrap_or_default()
        });
        self.problems.iter().cloned().chain(keys).collect()
    }
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let mut settings = Settings::default();
    let mut problems = Vec::new();
    match state {
        State::Empty => {}
        State::Full | State::Busy => {
            settings.general.mode = Mode::AlwaysVisible;
            settings.general.language = match lang {
                Lang::Nl => Language::Dutch,
                Lang::En => Language::English,
            };
            settings.general.start_with_windows = true;
            settings.appearance.surface = Surface::Glass;
            settings.shortcuts.toggle = Some(Shortcut::parse(TOGGLE).ok()?);
            settings.shortcuts.clipboard = Some(Shortcut::parse(CLIPBOARD).ok()?);
            let mut order: Vec<Page> = settings.pages.order.pages().to_vec();
            order.reverse();
            settings.pages.order = PageOrder::new(order);
            settings.pages.disabled = PageSet::new(SWITCHED_OFF);
        }
        State::Failing => {
            let damaged = Note::Damaged {
                kept_as: Some(KEPT_COPY.to_owned()),
            };
            problems.push(note_sentence(&damaged, lang));
            problems.push(save_failed_sentence(lang).to_owned());
            let refused = Shortcut::parse(NOT_A_SHORTCUT).err()?;
            problems.push(refused.sentence(lang));
        }
        State::Waiting => return None,
    }
    if state == State::Busy {
        let off = Page::ALL.iter().filter(|page| !LEFT_ON.contains(page));
        settings.pages.disabled = PageSet::new(off.copied());
        settings.appearance.surface = Surface::Solid;
        let clashing = Shortcut::parse(CLASHING).ok()?;
        settings.shortcuts.toggle = Some(clashing);
        problems.extend(clash_sentence(&altgr_clashes(&clashing), lang));
    }
    Some(Sample { settings, problems })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::Object;
    use crate::settings::diff;

    #[test]
    fn a_fresh_install_has_the_defaults() {
        let sample = sample(State::Empty, Lang::Nl).unwrap();
        assert_eq!(sample.settings, Settings::default());
        assert!(sample.problems.is_empty());
    }

    #[test]
    fn changed_settings_differ_in_every_section_and_survive_the_file() {
        for lang in Lang::ALL {
            let sample = sample(State::Full, lang).unwrap();
            let changes = diff(&Settings::default(), &sample.settings);
            assert_eq!(changes.len(), 8, "{changes:?}");
            assert_eq!(sample.settings.pages.visible().len(), Page::ALL.len() - 2);
            let mut file = Object::new();
            sample.settings.write(&mut file);
            assert_eq!(Settings::read(&file), sample.settings);
            assert_eq!(sample.settings.general.language.resolve(Lang::En), lang);
        }
    }

    #[test]
    fn problems_come_with_their_sentences() {
        for lang in Lang::ALL {
            let failing = sample(State::Failing, lang).unwrap();
            assert_eq!(failing.problems.len(), 3);
            assert!(failing.problems[0].contains(KEPT_COPY));
            assert_eq!(failing.settings, Settings::default());
            let busy = sample(State::Busy, lang).unwrap();
            assert_eq!(busy.problems.len(), 1);
            let visible = busy.settings.pages.visible();
            assert_eq!(visible.len(), LEFT_ON.len());
            assert!(visible.iter().all(|page| LEFT_ON.contains(page)));
        }
        assert!(sample(State::Waiting, Lang::Nl).is_none());
    }
}
