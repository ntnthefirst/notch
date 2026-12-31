//! What the smart layer shows on the small notch: a few words, and round
//! buttons with what can be done. The last one always waves it away. Only
//! where no button says what it is about there is a mark at the start: the
//! name of a file needs the room. A click beside them opens the panel.

use super::super::context::Context;
use super::super::effect::Effect;
use super::super::focus::FocusEffect;
use super::super::format;
use super::super::notice::{Notice, SmartEffect, is_muted};
use super::NOTCH;
use super::draw::{FIGURE, WORDS, mark, slot, trailing, words};
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::render::Result;
use crate::smart::context::Offer;
use crate::smart::restraint::DownloadAction;
use crate::strings::Text;
use crate::theme::small::{BUTTON, BUTTON_GAP, BUTTON_PAD, GAP, PAD};
use crate::ui::layout::Insets;
use crate::ui::{Button, Id, Tone, Ui};

pub(in super::super) const DISMISS: Id = NOTCH.child("dismiss");
pub(in super::super) const BACK: Id = NOTCH.child("back");
const ACTION: Id = NOTCH.child("notice");

/// The button for what can be done with a download.
pub(in super::super) const fn download(action: DownloadAction) -> Id {
    ACTION.item(match action {
        DownloadAction::Open => 0,
        DownloadAction::Keep => 1,
        DownloadAction::Convert => 2,
    })
}

/// The button for an offer that fits the app in front.
pub(in super::super) const fn offer(offer: Offer) -> Id {
    ACTION.child("offer").item(offer as u64)
}

/// A round button.
struct Round {
    id: Id,
    icon: Icon,
    label: Text,
}

/// The icon and the words of an offer, as the microphone stands now.
pub(in super::super) fn look(offer: Offer, cx: &Context<'_>) -> (Icon, Text) {
    let icon = match offer {
        Offer::SmallScreen => Icon::Pip,
        Offer::Convert => Icon::Convert,
        Offer::SaveAsPdf => Icon::Pdf,
        Offer::MuteMicrophone if is_muted(cx) => {
            return (Icon::Microphone, Text::MicrophoneUnmute);
        }
        Offer::MuteMicrophone => Icon::MicrophoneOff,
        Offer::Mirror => Icon::Mirror,
    };
    (icon, offer.label())
}

fn buttons(notice: Notice<'_>, cx: &Context<'_>) -> Vec<Round> {
    let of_download = |action: &DownloadAction| Round {
        id: download(*action),
        icon: match action {
            DownloadAction::Open => Icon::Eye,
            DownloadAction::Keep => Icon::Tray,
            DownloadAction::Convert => Icon::Convert,
        },
        label: action.label(),
    };
    let of_app = |fits: &Offer| {
        let (icon, label) = look(*fits, cx);
        let id = offer(*fits);
        Round { id, icon, label }
    };
    let mut buttons: Vec<Round> = match notice {
        Notice::Question { .. } => Vec::new(),
        Notice::Download { actions, .. } => actions.iter().map(of_download).collect(),
        Notice::Nudge => way_back(cx)
            .map(|_| Round {
                id: BACK,
                icon: Icon::Undo,
                label: Text::FocusBack,
            })
            .into_iter()
            .collect(),
        Notice::Offers(app) => app.offers.iter().map(of_app).collect(),
    };
    buttons.push(Round {
        id: DISMISS,
        icon: Icon::Close,
        label: Text::NoticeDismiss,
    });
    buttons
}

/// The window the user was at work in before the app that distracts.
fn way_back(cx: &Context<'_>) -> Option<crate::calls::WindowId> {
    cx.models.focus_board.and_then(|board| board.back)
}

/// What a button asks the app for.
pub(super) fn pressed(id: Id, cx: &Context<'_>) -> Vec<Effect> {
    let Some(notice) = cx.models.notice else {
        return Vec::new();
    };
    if id == DISMISS {
        return vec![Effect::Smart(SmartEffect::Dismiss)];
    }
    let ask = |effect| vec![Effect::Smart(effect)];
    match notice {
        Notice::Question { .. } => Vec::new(),
        Notice::Download { actions, .. } => {
            let action = actions.iter().find(|action| download(**action) == id);
            action.map_or_else(Vec::new, |action| ask(SmartEffect::Download(*action)))
        }
        Notice::Nudge => match way_back(cx) {
            Some(window) if id == BACK => vec![
                Effect::ShowApp(window),
                Effect::Focus(FocusEffect::IgnoreNudge),
                Effect::Smart(SmartEffect::Taken),
            ],
            _ => Vec::new(),
        },
        Notice::Offers(app) => {
            let chosen = app.offers.iter().find(|fits| offer(**fits) == id);
            chosen.map_or_else(Vec::new, |fits| ask(SmartEffect::Offer(*fits)))
        }
    }
}

/// What a press beside the buttons says, besides opening the panel.
pub(super) fn opened(cx: &Context<'_>) -> Option<Effect> {
    let goes_along = matches!(cx.models.notice?, Notice::Question { .. } | Notice::Nudge);
    goes_along.then_some(Effect::Smart(SmartEffect::Taken))
}

/// Draws the notice in `body`, the whole small notch.
pub(super) fn draw(
    ui: &mut Ui<'_>,
    body: Rect,
    cx: &Context<'_>,
    notice: Notice<'_>,
) -> Result<()> {
    let mut rest = body.inset(Insets {
        left: PAD,
        right: BUTTON_PAD,
        top: 0.0,
        bottom: 0.0,
    });
    let square = Size::new(BUTTON, BUTTON);
    let mut places = Vec::new();
    for button in buttons(notice, cx).into_iter().rev() {
        let gap = if places.is_empty() { 0.0 } else { BUTTON_GAP };
        let (left, place) = rest.split_right(BUTTON + gap, 0.0);
        let place = Rect::new(place.left(), place.top(), BUTTON, place.height());
        places.push((button, place.centered(square)));
        rest = left;
    }
    let (rest, _) = rest.split_right(0.0, GAP);
    say(ui, rest, cx, notice)?;
    for (button, place) in places.into_iter().rev() {
        let look = Button::new(button.label.get(cx.lang));
        ui.icon_button(button.id, place, look, button.icon)?;
    }
    Ok(())
}

/// The words of the notice, and the mark of those that have one.
fn say(ui: &mut Ui<'_>, rest: Rect, cx: &Context<'_>, notice: Notice<'_>) -> Result<()> {
    let lang = cx.lang;
    match notice {
        Notice::Question { tool } => {
            let (lead, rest) = slot(rest);
            mark(ui, lead, Icon::Waiting, Style::Outline, Tone::Warning)?;
            let word = Text::AiQuestion.get(lang);
            let left = trailing(ui, rest, FIGURE, word, Tone::Warning)?;
            let who = tool.map_or(Text::AiUnknownTool.get(lang), |tool| tool.name());
            words(ui, left, WORDS, who, Tone::Primary, false)
        }
        Notice::Download { name, .. } => words(ui, rest, WORDS, name, Tone::Primary, false),
        Notice::Nudge => {
            let (lead, rest) = slot(rest);
            mark(ui, lead, Icon::Focus, Style::Outline, Tone::Accent)?;
            let ask = Text::NudgeShort.get(lang);
            words(ui, rest, WORDS, ask, Tone::Primary, false)
        }
        Notice::Offers(app) => {
            let files;
            let said = match app.offers {
                [Offer::Convert, ..] => {
                    files = format::file_count(lang, app.files);
                    files.as_str()
                }
                [Offer::SmallScreen | Offer::SaveAsPdf, ..] => app.offers[0].label().get(lang),
                _ => app.name,
            };
            words(ui, rest, WORDS, said, Tone::Primary, false)
        }
    }
}

#[cfg(test)]
#[cfg(feature = "dev")]
#[path = "notice_tests.rs"]
mod tests;
