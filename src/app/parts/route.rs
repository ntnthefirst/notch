//! Which part carries out which effect. The one place that knows.

use super::home::Home;
use super::{Ask, Set, With};
use crate::goto::AppTarget;
use crate::pages::drops::Carried;
use crate::pages::effect::Copied;
use crate::pages::notifications::NotificationsEffect;
use crate::pages::{Effect, PageId, Want};
use crate::settings::general::Mode;
use crate::shelf::carry::DragEnd;
use crate::shelf::targets::Action;

impl Set {
    /// Has the part it is for carry out what a page asks for.
    pub fn carry_out(&mut self, effect: Effect, with: &mut With<'_>) {
        match effect {
            Effect::Media { .. } | Effect::MediaPage(_) => self.media.carry_out(&effect, with),
            Effect::SetVolume(_) | Effect::SetMuted(_) => self.volume(&effect, with),
            Effect::OpenLink(link) => self.home.open_link(&link),
            Effect::ShowApp(window) => {
                if !self.calls.show_app(window, with) {
                    self.home.show_app(window, with);
                }
            }
            // The panel makes way, as after anything that leaves it.
            Effect::GoToApp(target) => {
                self.home.go_to(&target, with.calls);
                with.ask(Ask::Close);
            }
            Effect::CopyText(text) => self.clipboard.copy_text(&text, with),
            Effect::PasteText => self.clipboard.paste_text(with),
            // The host shows a page itself. From a part it is a wish to
            // open the panel there.
            Effect::GoTo(page) => with.ask(Ask::Open(Some(page))),
            Effect::Open => with.ask(Ask::Open(None)),
            Effect::Close => with.ask(Ask::Close),
            Effect::ShowSettings => {
                with.ask(Ask::Close);
                with.ask(Ask::ShowSettings);
            }
            Effect::Pin(on) => with.ask(Ask::Settings(Box::new(move |settings| {
                settings.general.mode = if on {
                    Mode::AlwaysVisible
                } else {
                    Mode::AutoHide
                };
            }))),
            Effect::Calendar(effect) => self.calendar.carry_out(effect, with),
            Effect::Calls(_) => self.calls.carry_out(&effect, with),
            // A window of the app that is open already comes in front;
            // without one the notifications part starts the app and says
            // when that fails.
            Effect::Notifications(NotificationsEffect::Open(ref app))
                if Home::raise(&AppTarget::new(app), with.calls) =>
            {
                with.ask(Ask::Close);
            }
            Effect::Notifications(NotificationsEffect::Open(_)) => {
                self.notifications.carry_out(&effect, with);
                with.ask(Ask::Close);
            }
            Effect::Notifications(_) => self.notifications.carry_out(&effect, with),
            Effect::Widgets(effect) => self.widgets.carry_out(&effect, with),
            Effect::Take(action) => self.take(action, with),
            Effect::Carry(carried) => with.ask(Ask::Carry(carried)),
            Effect::CarryText(text) => with.ask(Ask::CarryText(text)),
            Effect::Tray(effect) => self.tray.carry_out(effect, with),
            Effect::Clipboard(effect) => self.clipboard.carry_out(effect, with),
            Effect::Notes(effect) => self.notes.carry_out(effect, with),
            Effect::Focus(_) => self.focus.carry_out(&effect, with),
            Effect::Ai(effect) => self.ai.carry_out(effect, with),
            Effect::Smart(effect) => {
                self.smart.carry_out(effect, self.calls.is_muted(), with);
            }
        }
    }

    /// On the system page a volume that cannot be changed says so there,
    /// and everywhere else on the media page.
    fn volume(&mut self, effect: &Effect, with: &mut With<'_>) {
        if !(with.wants.has(Want::System) && self.focus.volume(effect, with)) {
            self.media.carry_out(effect, with);
        }
    }

    /// Files are for the tray and text for the notes, which then show what
    /// they made of it.
    fn take(&mut self, action: Action, with: &mut With<'_>) {
        let (taken, page) = match action {
            Action::Note(_) => (self.notes.take(action, with), PageId::Notes),
            Action::Keep(_) | Action::Convert(_) | Action::SendToPhone(_) => {
                (self.tray.take(action, with), PageId::Tray)
            }
        };
        if taken {
            with.ask(Ask::Open(Some(page)));
        }
    }

    /// Whether what is meant for `page` has somewhere to go. Until then
    /// the pointer shows that a drop does nothing, and files from the menu
    /// of Explorer are turned down.
    pub fn takes_drops(&self, page: PageId) -> bool {
        match page {
            PageId::Tray => self.tray.takes_files(),
            PageId::Notes => self.notes.takes_text(),
            _ => false,
        }
    }

    /// Files that were dragged out of the panel have landed, or not.
    pub fn carried(&mut self, _: &Carried, end: DragEnd, with: &mut With<'_>) {
        self.tray.dragged_out(end, with);
    }

    /// The same for a text.
    pub fn carried_text(&mut self, _: &Copied, end: DragEnd, with: &mut With<'_>) {
        self.clipboard.dragged_out(end, with);
    }
}
