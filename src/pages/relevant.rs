//! Which pages have something to show. A page that is switched on but has
//! no use stays out of the row until it does, unless the user asks for it.

use super::ai::{AiView, LinkState};
use super::context::Context;
use super::page::PageId;
use super::tray::TrayModel;
use super::tray::model::Link;

/// Whether `page` has a use as things stand.
pub fn has_use(page: PageId, cx: &Context<'_>) -> bool {
    let models = &cx.models;
    match page {
        // The user starts something there.
        PageId::Home | PageId::Calendar | PageId::Notes | PageId::Focus => true,
        PageId::Media => models.media.is_some_and(|media| media.current().is_some()),
        PageId::Tray => models.tray.as_ref().is_some_and(holds),
        // A paused history stays empty, and the page is where it is
        // taken up again.
        PageId::Clipboard => models
            .clipboard
            .is_some_and(|clip| clip.paused || !clip.history.is_empty()),
        PageId::Calls => models.call.is_some() || models.calls.mirror.is_some(),
        PageId::Notifications => models.has_notifications,
        PageId::Ai => models.ai.is_some_and(is_in_use),
        PageId::Widgets => models.widgets_there,
        PageId::Mail => models.mail.is_some(),
    }
}

fn holds(tray: &TrayModel<'_>) -> bool {
    let sharing = matches!(tray.sharing.stage, Link::Open(_));
    !tray.shelf.is_empty()
        || !tray.conversion.inputs.is_empty()
        || tray.finished.is_some()
        || tray.problem.is_some()
        || sharing
        || !tray.sharing.received.is_empty()
}

fn is_in_use(ai: &AiView) -> bool {
    let linked = |state| matches!(state, Some(LinkState::On { .. }));
    ai.linked
        || ai.tools.iter().any(|tool| linked(tool.state))
        || !ai.sessions.is_empty()
        || !ai.questions.is_empty()
        || !ai.notices.is_empty()
}

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests {
    use super::*;
    use crate::dev::sample::State;
    use crate::pages::scenes::ClipWorld;
    use crate::pages::scenes::TrayWorld;
    use crate::pages::scenes::World;
    use crate::pages::tray::model::View;
    use crate::strings::Lang;

    fn useful(world: &World) -> Vec<PageId> {
        world.lend(1.0, |cx| {
            let all = PageId::ALL.iter().copied();
            all.filter(|page| has_use(*page, cx)).collect()
        })
    }

    #[test]
    fn with_nothing_going_on_only_what_can_be_started_has_a_use() {
        assert_eq!(
            useful(&World::quiet(Lang::Nl)),
            [PageId::Home, PageId::Calendar, PageId::Notes, PageId::Focus]
        );
    }

    #[test]
    fn notifications_wait_while_there_is_none_to_show() {
        for state in [State::Empty, State::Waiting, State::Failing] {
            let world = World::quiet(Lang::Nl).with_notifications(state);
            assert!(!useful(&world).contains(&PageId::Notifications));
        }
    }

    #[test]
    fn a_page_has_a_use_once_it_has_something_to_show() {
        let quiet = || World::quiet(Lang::Nl);
        let cases = [
            (PageId::Media, quiet().with_media(State::Full)),
            (PageId::Calls, quiet().with_call(State::Full)),
            (PageId::Calls, quiet().with_mirror()),
            (PageId::Ai, quiet().with_ai(State::Full)),
            (PageId::Widgets, quiet().with_widgets(State::Full)),
            // An account is enough: an empty inbox says so itself.
            (PageId::Mail, quiet().with_mail(State::Empty)),
            (
                PageId::Notifications,
                quiet().with_notifications(State::Full),
            ),
            (PageId::Tray, quiet().with_tray(tray(State::Full))),
            (
                PageId::Clipboard,
                quiet().with_clipboard(clips(State::Full)),
            ),
        ];
        for (page, world) in cases {
            assert!(useful(&world).contains(&page), "{page:?}");
        }
    }

    #[test]
    fn an_empty_history_waits() {
        let world = World::quiet(Lang::Nl).with_clipboard(clips(State::Empty));
        assert!(!useful(&world).contains(&PageId::Clipboard));
    }

    fn tray(state: State) -> TrayWorld {
        TrayWorld::new(Lang::Nl, View::Shelf, state)
    }

    fn clips(state: State) -> ClipWorld {
        ClipWorld::new(Lang::Nl, state)
    }
}
