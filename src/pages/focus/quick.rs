//! The right zone of the system view: the few things the panel can do for
//! the window in front.

use super::super::context::Context;
use super::super::effect::{Effect, Reply};
use super::super::text;
use super::parts::{self, caption, sentence};
use super::{FOCUS, FocusEffect, Named, SystemBoard};
use crate::appicons;
use crate::geometry::{Rect, Size};
use crate::goto::{self, AppTarget};
use crate::pages::badge;
use crate::render::Result;
use crate::strings::Text;
use crate::system::quick::{self, Action as Wish, Quick};
use crate::theme::focus::{APP_TILE, GROUP_GAP, MARK_GAP};
use crate::theme::kit::{CONTROL, SPACE_TIGHT};
use crate::ui::{Action, Button, Id, Tone, Ui};

const QUICK: Id = FOCUS.child("quick");
pub(super) const BUTTON: Id = QUICK.child("button");
const HEAD: Id = QUICK.child("head");
const REASON: Id = QUICK.child("reason");
const NONE: Id = QUICK.child("none");

/// The id of the button of an action.
pub(super) fn button_id(wish: Wish) -> Id {
    let place = Wish::ALL.iter().position(|known| *known == wish);
    BUTTON.item(place.unwrap_or_default() as u64)
}

fn label(wish: Wish, board: &SystemBoard) -> Text {
    let muted = board.microphone_muted == Some(true);
    match wish {
        Wish::MuteMicrophone if muted => Text::SystemUnmuteMicrophone,
        other => other.label(),
    }
}

/// The actions to show. Muting is left out on a PC without a microphone.
fn actions(board: &SystemBoard) -> impl Iterator<Item = &Quick> {
    board
        .quick
        .iter()
        .filter(|quick| quick.action != Wish::MuteMicrophone || board.microphone_muted.is_some())
}

pub(super) fn draw(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>) -> Result<()> {
    let board = cx.models.system;
    let small = text::line(ui, parts::style(ui));
    let front = board.and_then(|board| board.front.as_ref());
    // The app the actions are for, or what they are when there is none.
    let head_height = front.map_or(small, |_| small.max(APP_TILE));
    let (head, rest) = zone.split_top(head_height, GROUP_GAP);
    match front {
        Some(front) => {
            let (mark, name) = head.split_left(APP_TILE, MARK_GAP);
            front_tile(ui, mark, front, cx)?;
            let name = name.centered(Size::new(name.width(), small));
            caption(ui, name, &front.name, Tone::Secondary, HEAD)?;
        }
        None => caption(ui, head, quick::TITLE.get(cx.lang), Tone::Secondary, HEAD)?,
    }
    let list: Vec<&Quick> = board.into_iter().flat_map(actions).collect();
    let Some(board) = board.filter(|_| !list.is_empty()) else {
        let words = quick::NONE.get(cx.lang);
        return sentence(ui, rest, words, Tone::Tertiary, NONE).map(drop);
    };
    let mut rest = rest;
    for (index, quick) in list.iter().enumerate() {
        let (button, under) = rest.split_top(CONTROL, SPACE_TIGHT);
        let wording = label(quick.action, board).get(cx.lang);
        let look = Button::new(wording).disabled(!quick.is_ready());
        ui.button(button_id(quick.action), button, look)?;
        rest = under;
        // One sentence under the last of those that miss the same thing.
        let next = list.get(index + 1).and_then(|next| next.blocked);
        if let Some(why) = quick.blocked.filter(|why| Some(*why) != next) {
            let words = why.get(cx.lang);
            let id = REASON.item(index as u64);
            let used = sentence(ui, rest, words, Tone::Tertiary, id)?;
            rest = rest.split_top(used, SPACE_TIGHT).1;
        }
    }
    if let Some(note) = board.quick_note.as_deref() {
        sentence(ui, rest, note, Tone::Warning, REASON)?;
    }
    Ok(())
}

const FRONT: Id = QUICK.child("front");

#[cfg(test)]
pub(super) const fn front_id() -> Id {
    FRONT
}

/// The tile of the app in front, which leads back to it.
fn front_tile(ui: &mut Ui<'_>, mark: Rect, front: &Named, cx: &Context<'_>) -> Result<()> {
    if !goto::reachable(&front.app, cx.models.windows) {
        return parts::tile(ui, mark, Some(&front.tile));
    }
    let square = ui.snap_rect(mark.centered(Size::new(APP_TILE, APP_TILE)));
    let name = badge::label(cx.lang, &front.name);
    let light = ui.palette().is_light();
    badge::draw(ui, FRONT, square, &name, |painter| {
        appicons::paint(painter, &front.tile, square.origin, APP_TILE, light)
    })
}

/// A button of this zone was used. Returns whether `action` was for it.
pub(super) fn act(action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
    let Action::Activate(id) = action else {
        return false;
    };
    let front = cx.models.system.and_then(|board| board.front.as_ref());
    if let Some(front) = front.filter(|_| id == FRONT) {
        reply.ask(Effect::GoToApp(AppTarget::new(&front.app)));
        return true;
    }
    let Some(wish) = Wish::ALL.into_iter().find(|wish| button_id(*wish) == id) else {
        return false;
    };
    // Only what can still be done for the window that is in front now.
    let board = cx.models.system;
    let ready = board
        .into_iter()
        .flat_map(actions)
        .any(|quick| quick.action == wish && quick.is_ready());
    if ready {
        reply.ask(Effect::Focus(FocusEffect::Quick(wish)));
    }
    true
}
