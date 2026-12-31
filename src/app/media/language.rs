//! What the media part says, and in which language.

use super::{MediaPart, Trouble};
use crate::strings::Lang;
use crate::theme::media_page::TROUBLE_MS;

impl MediaPart {
    pub(super) fn say(&mut self, sentence: String, now_ms: u64) {
        self.trouble = Some(Trouble {
            sentence,
            until_ms: now_ms.saturating_add(TROUBLE_MS),
        });
    }

    /// Sentences from now on are in `lang`, and so are those that stay for
    /// as long as their cause does: they have no next time.
    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
        if let Some((why, said)) = &mut self.blind {
            *said = why.sentence(lang);
        }
        self.live.set_lang(lang);
    }
}
