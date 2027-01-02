//! The clipboard history. The app behind it is [`ClipboardApp`].
//!
//! The history is kept from the start of the app on, from what Windows
//! reports: nothing asks or waits in between.
//!
//! Pasting closes the panel first, so that the window the user came from
//! has the keyboard again, and sends the keys a moment later.

use super::{Ask, Changed, Lend, Lends, Name, Part, Start, With};
use crate::app::clipboard::{After, ClipboardApp, Lent, Parts};
use crate::clipboard::port::Port;
use crate::pages::effect::Copied;
use crate::pages::{ClipEffect, Models, Typing};
use crate::settings::pages::Page;
use crate::shelf::carry::DragEnd;
use crate::strings::Text;
use crate::theme::clipboard::PASTE_AFTER_MS;

pub struct Tools {
    pub port: Box<dyn Port>,
}

pub struct Clipboard {
    /// `None` once the app ends.
    app: Option<ClipboardApp>,
    /// When to send the keys of a paste that was asked for.
    paste_at: Option<u64>,
    /// The panel comes back to say why pasting failed. That opening is not
    /// a new visit: it would take the sentence away.
    says_why: bool,
}

impl Clipboard {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self {
        let parts = Parts {
            port: tools.port,
            lang: start.look.lang,
            wake: start.wake(Name::Clipboard),
            page_on: start.settings.pages.is_enabled(Page::Clipboard),
            keep: start.settings.clipboard.keep,
        };
        Self {
            app: Some(ClipboardApp::start(start.service, parts)),
            paste_at: None,
            says_why: false,
        }
    }

    pub fn carry_out(&mut self, effect: ClipEffect, with: &mut With<'_>) {
        let Some(app) = &mut self.app else {
            return;
        };
        if let ClipEffect::Pause(paused) = effect {
            // One truth: the button on the page and the switch under
            // privacy are the same setting, and it outlives a restart.
            with.ask(Ask::Settings(Box::new(move |settings| {
                settings.clipboard.keep = !paused;
            })));
        }
        match app.carry_out(effect) {
            After::Paste => {
                with.ask(Ask::Close);
                self.paste_at = Some(with.now.ms.saturating_add(PASTE_AFTER_MS));
            }
            After::Copied => say_copied(with),
            After::Nothing => {}
        }
        with.redraw();
    }

    /// How many items are pinned, for the question the window asks before
    /// it forgets them.
    pub fn pinned(&self) -> usize {
        self.app.as_ref().map_or(0, ClipboardApp::pinned)
    }

    /// Puts a text of any page on the clipboard.
    pub fn copy_text(&mut self, text: &Copied, with: &mut With<'_>) {
        if let Some(app) = &mut self.app {
            if app.copy_text(text) {
                say_copied(with);
            }
            with.redraw();
        }
    }

    /// Hands the text on the clipboard to the field that has the keyboard,
    /// with [`Ask::Type`].
    pub fn paste_text(&mut self, with: &mut With<'_>) {
        let Some(app) = &mut self.app else {
            return;
        };
        match app.text_to_paste() {
            Some(text) => with.ask(Ask::Type(Typing::Pasted(text))),
            None => with.redraw(),
        }
    }

    /// A text that was dragged out of the panel has landed, or not.
    pub fn dragged_out(&mut self, end: DragEnd, with: &mut With<'_>) {
        if let Some(app) = &mut self.app {
            app.dragged_out(end);
            with.redraw();
        }
    }
}

/// Tells a screen reader that a copy worked, never what was copied. A
/// failure needs no words of its own: the page shows it.
fn say_copied(with: &mut With<'_>) {
    let words = Text::ClipCopied.get(with.lang());
    with.ask(Ask::Announce(words.to_owned()));
}

impl Part for Clipboard {
    fn heard(&mut self, with: &mut With<'_>) {
        let fresh = self.app.as_mut().is_some_and(ClipboardApp::take_in);
        with.redraw_if(fresh);
    }

    fn follow(&mut self, with: &mut With<'_>) {
        if let Some(app) = &mut self.app {
            app.set_wants(with.wants);
        }
    }

    fn due(&self) -> Option<u64> {
        self.paste_at
    }

    fn tick(&mut self, with: &mut With<'_>) {
        // A button that is still down belongs to the click that asked.
        if with.desk.primary_down() {
            self.paste_at = Some(with.now.ms.saturating_add(PASTE_AFTER_MS));
            return;
        }
        self.paste_at = None;
        let Some(app) = &mut self.app else {
            return;
        };
        if !app.paste_now() {
            self.says_why = true;
            with.ask(Ask::Open(Some(Page::Clipboard)));
        }
        with.redraw();
    }

    fn opening(&mut self, _: &mut With<'_>) {
        if std::mem::take(&mut self.says_why) {
            return;
        }
        if let Some(app) = &mut self.app {
            app.opening();
        }
    }

    fn hidden(&mut self, _: &mut With<'_>) {
        self.says_why = false;
    }

    fn changed(&mut self, what: Changed, with: &mut With<'_>) {
        let Some(app) = &mut self.app else {
            return;
        };
        match what {
            Changed::Windows => app.set_lang(with.lang()),
            Changed::Settings => {
                let page_on = with.settings.pages.is_enabled(Page::Clipboard);
                app.allow(page_on, with.settings.clipboard.keep);
                if !page_on {
                    self.paste_at = None;
                }
                with.redraw();
            }
            _ => {}
        }
    }

    /// Ends the listening and forgets the history.
    fn close(&mut self) {
        self.app = None;
        self.paste_at = None;
    }
}

/// The history of one frame.
pub struct History<'a>(Option<Lent<'a>>);

impl Lend for History<'_> {
    fn fill<'a>(&'a self, models: &mut Models<'a>) {
        models.clipboard = self.0.as_ref().map(Lent::model);
    }
}

impl Lends for Clipboard {
    type Lent<'a> = History<'a>;

    fn lend(&self) -> History<'_> {
        History(self.app.as_ref().and_then(ClipboardApp::lend))
    }
}
