//! Does what the user pressed for the app in front. The system page offers
//! it there, the home page and the small notch when the panel comes.

use super::{Ask, With};
use crate::app::smart::InFront;
use crate::pages::calls::CallsEffect;
use crate::pages::media::MediaEffect;
use crate::pages::{Effect, TrayEffect};
use crate::settings::pages::Page;
use crate::shelf::targets::Action;
use crate::smart::context::Offer;

/// Carries out `offer` for `app`. `muted` is whether the microphone is
/// muted now. Every one of them belongs to another part; the page that goes
/// with it opens.
pub(super) fn carry_out(offer: Offer, app: InFront, muted: bool, with: &mut With<'_>) {
    let (effect, page) = match offer {
        Offer::SmallScreen => {
            let Some(session) = app.video else {
                return;
            };
            let watch = MediaEffect::SmallScreen(session);
            (Some(Effect::MediaPage(watch)), Some(Page::Media))
        }
        // The tray opens by itself for these.
        Offer::Convert => (Some(Effect::Take(Action::Convert(app.files))), None),
        Offer::SaveAsPdf => {
            let program = app.office().map(TrayEffect::SaveOpenDocument);
            (program.map(Effect::Tray), Some(Page::Tray))
        }
        Offer::MuteMicrophone => {
            let mute = CallsEffect::MuteMicrophone(!muted);
            (Some(Effect::Calls(mute)), None)
        }
        // The camera only starts on a press on that page.
        Offer::Mirror => (None, Some(Page::Calls)),
    };
    if let Some(effect) = effect {
        with.ask(Ask::Do(effect));
    }
    if page.is_some() {
        with.ask(Ask::Open(page));
    }
}
