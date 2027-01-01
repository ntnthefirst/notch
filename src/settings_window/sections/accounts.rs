//! The accounts with calendars: adding one, which of its calendars show,
//! how the last sync went, and where new events go.

use super::super::block::{Below, Block, Lead, Line, Press, Widget};
use super::super::fields::{PASSWORD, SERVER, USER};
use super::super::state::{AccountForm, Pending, Pick};
use super::{Cx, calendar};
use crate::accounts::Provider;
use crate::app::calendar::{AccountEntry, AccountState, JoinState, LinkedEntry};
use crate::calendar::sync::Failure;
use crate::icons::Icon;
use crate::pages::format;
use crate::strings::Text;
use crate::ui::{Emphasis, Id};

mod acts;

pub(in crate::settings_window) use acts::leave;
pub(super) use acts::{activate, entered};

const ADD: Id = Id::new("settings.account.add");
const PICK: Id = Id::new("settings.account.pick");
const SITE: Id = Id::new("settings.account.site");
const TO_LINK: Id = Id::new("settings.account.link");
const FORM: Id = Id::new("settings.account.form");
const CONNECT: Id = Id::new("settings.account.connect");
const LEAVE: Id = Id::new("settings.account.leave");
const ROW: Id = Id::new("settings.account.row");
const SYNC: Id = Id::new("settings.account.sync");
const RENEW: Id = Id::new("settings.account.renew");
const REMOVE: Id = Id::new("settings.account.remove");
const SURE: Id = Id::new("settings.account.sure");
const KEEP: Id = Id::new("settings.account.keep");
const SHOWN: Id = Id::new("settings.account.shown");
const TARGET: Id = Id::new("settings.account.target");

const PICKS: [Pick; 6] = [
    Pick::With(Provider::Icloud),
    Pick::Google,
    Pick::Microsoft,
    Pick::With(Provider::Fastmail),
    Pick::With(Provider::Nextcloud),
    Pick::With(Provider::Other),
];

fn provider_name(cx: &Cx<'_>, provider: Provider) -> String {
    match provider {
        Provider::Icloud => "iCloud".to_owned(),
        Provider::Fastmail => "Fastmail".to_owned(),
        Provider::Nextcloud => "Nextcloud".to_owned(),
        Provider::Other => cx.say(Text::AccountOther),
    }
}

/// The page where the app password is made, or the link is found.
const fn site(pick: Pick) -> Option<(&'static str, Text)> {
    match pick {
        Pick::With(Provider::Icloud) => {
            Some(("https://account.apple.com/", Text::AccountOpenApple))
        }
        Pick::With(Provider::Fastmail) => Some((
            "https://app.fastmail.com/settings/security",
            Text::AccountOpenFastmail,
        )),
        Pick::With(_) => None,
        Pick::Google => Some((
            "https://calendar.google.com/calendar/r/settings",
            Text::AccountOpenGoogle,
        )),
        Pick::Microsoft => Some((
            "https://outlook.live.com/calendar/0/options/calendar/SharedCalendars",
            Text::AccountOpenOutlook,
        )),
    }
}

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let mut blocks = vec![cx.head(Text::AccountsTitle)];
    for entry in &cx.model.accounts {
        blocks.push(row(cx, entry).into());
        blocks.extend(entry.calendars.iter().map(|one| shown(cx, one).into()));
    }
    match cx.state.account {
        Some(AccountForm::Add(pick)) => blocks.extend(form(cx, pick)),
        _ => blocks.push(
            Line::new(ADD, cx.say(Text::AccountAdd))
                .note(cx.say(Text::AccountAddNote))
                .buttons(vec![Press::new(ADD, cx.say(Text::PrefsAdd))])
                .into(),
        ),
    }
    blocks.extend(target(cx));
    blocks
}

fn field(id: Id, name: String) -> Below {
    Below::Field {
        id,
        placeholder: name.clone(),
        name,
    }
}

/// Which provider, how to get what it asks for, and the fields.
fn form(cx: &Cx<'_>, pick: Pick) -> Vec<Block> {
    let chips = PICKS.iter().enumerate().map(|(at, one)| {
        let label = match one {
            Pick::With(provider) => provider_name(cx, *provider),
            Pick::Google => "Google".to_owned(),
            Pick::Microsoft => "Microsoft".to_owned(),
        };
        Press::new(PICK.item(at as u64), label).toggled(*one == pick)
    });
    let who = Line::new(PICK, cx.say(Text::AccountWho)).buttons(chips.collect());
    let (title, steps) = match pick {
        Pick::With(Provider::Icloud) => (Text::AccountSteps, Text::AccountStepsIcloud),
        Pick::With(Provider::Fastmail) => (Text::AccountSteps, Text::AccountStepsFastmail),
        Pick::With(Provider::Nextcloud) => (Text::AccountSteps, Text::AccountStepsNextcloud),
        Pick::With(Provider::Other) => (Text::AccountSteps, Text::AccountStepsOther),
        Pick::Google => (Text::AccountGoogle, Text::AccountGoogleNote),
        Pick::Microsoft => (Text::AccountMicrosoft, Text::AccountMicrosoftNote),
    };
    let mut buttons = Vec::new();
    if let Some((_, label)) = site(pick) {
        buttons.push(Press::new(SITE, cx.say(label)));
    }
    let leave = Press::new(LEAVE, cx.say(Text::PrefsCancel)).emphasis(Emphasis::Quiet);
    let Pick::With(provider) = pick else {
        let to_link = Press::new(TO_LINK, cx.say(Text::AccountToLink));
        buttons.extend([to_link.emphasis(Emphasis::Primary), leave]);
        let how = Line::new(SITE, cx.say(title)).note(cx.say(steps));
        return vec![who.into(), how.buttons(buttons).into()];
    };
    let how = Line::new(SITE, cx.say(title)).note(cx.say(steps));
    let how = if buttons.is_empty() {
        how
    } else {
        how.buttons(buttons)
    };
    vec![who.into(), how.into(), details(cx, provider, leave).into()]
}

/// The fields of a new account.
fn details(cx: &Cx<'_>, provider: Provider, leave: Press) -> Line {
    let mut line = Line::new(FORM, provider_name(cx, provider));
    if provider.asks_server() {
        line = line.below(field(SERVER, cx.say(Text::AccountServer)));
    }
    let user = match provider {
        Provider::Icloud => Text::AccountAppleUser,
        Provider::Fastmail => Text::AccountMailUser,
        Provider::Nextcloud | Provider::Other => Text::AccountUser,
    };
    line = line
        .below(field(USER, cx.say(user)))
        .below(field(PASSWORD, cx.say(Text::AccountPassword)));
    let busy = cx.state.joined && cx.model.joining == JoinState::Busy;
    let label = if busy {
        Text::AccountConnecting
    } else {
        Text::AccountConnect
    };
    let connect = Press::new(CONNECT, cx.say(label))
        .emphasis(Emphasis::Primary)
        .disabled(busy);
    line = line.buttons(vec![connect, leave]);
    let failed = match cx.model.joining {
        JoinState::Failed(failure) if cx.state.joined => Some(problem(failure, cx)),
        _ => None,
    };
    match cx.state.bad_account.map(|text| cx.say(text)).or(failed) {
        Some(words) => line.warn(words),
        None => line,
    }
}

/// Why an account was not added, in a sentence about an address and not
/// about a link.
fn problem(failure: Failure, cx: &Cx<'_>) -> String {
    match failure {
        Failure::BadLink | Failure::Gone | Failure::NotACalendar => {
            cx.say(Text::AccountNothingThere)
        }
        other => other.sentence(cx.lang).to_owned(),
    }
}

/// An account: who it is, and how the last sync went.
fn row(cx: &Cx<'_>, entry: &AccountEntry) -> Line {
    let n = u64::from(entry.id);
    let line = Line::new(ROW.item(n), entry.user.clone());
    let quiet = |id: Id, text| Press::new(id, cx.say(text)).emphasis(Emphasis::Quiet);
    if cx.state.pending == Some(Pending::RemoveAccount(entry.id)) {
        let sure = Press::new(SURE.item(n), cx.say(Text::PrefsYesRemove));
        return line.note(cx.say(Text::AccountRemoveNote)).buttons(vec![
            sure.emphasis(Emphasis::Danger),
            quiet(KEEP, Text::PrefsCancel),
        ]);
    }
    let who = provider_name(cx, entry.provider);
    let line = match &entry.state {
        AccountState::Failed(failure) => line.warn(format!("{who}. {}", failure.sentence(cx.lang))),
        other => line.note(format!("{who}. {}", standing(cx, other))),
    };
    if cx.state.account == Some(AccountForm::Renew(entry.id)) {
        let line = line.below(field(PASSWORD, cx.say(Text::AccountNewPassword)));
        let line = line.buttons(vec![
            Press::new(CONNECT, cx.say(Text::PrefsSave)).emphasis(Emphasis::Primary),
            quiet(LEAVE, Text::PrefsCancel),
        ]);
        return match cx.state.bad_account {
            Some(text) => line.warn(cx.say(text)),
            None => line,
        };
    }
    let mut buttons = Vec::new();
    if entry.state == AccountState::Failed(Failure::SignIn) {
        buttons.push(Press::new(RENEW.item(n), cx.say(Text::AccountNewPassword)));
    }
    let sync = quiet(SYNC.item(n), Text::AccountSyncNow).icon(Icon::Refresh);
    buttons.push(sync.disabled(entry.state == AccountState::Busy));
    buttons.push(quiet(REMOVE.item(n), Text::PrefsRemove));
    line.buttons(buttons)
}

/// When an account was last brought up to date.
fn standing(cx: &Cx<'_>, state: &AccountState) -> String {
    match state {
        AccountState::Busy => cx.say(Text::AccountSyncing),
        AccountState::Fresh(Some(at)) => {
            let time = format::clock(cx.model.regional, at.time());
            Text::AccountSynced.get(cx.lang).replace("{time}", &time)
        }
        AccountState::Fresh(None) | AccountState::Failed(_) => cx.say(Text::AccountNotYet),
    }
}

/// A calendar of an account, with its switch.
fn shown(cx: &Cx<'_>, one: &LinkedEntry) -> Line {
    let name = calendar::title(cx, &one.name);
    let id = SHOWN.item(one.key);
    let mut line = Line::new(ROW.child("calendar").item(one.key), name.clone());
    line = line.lead(Lead::Dot(one.colour));
    if !one.writable {
        line = line.note(cx.say(Text::AccountLooksOnly));
    }
    let Some(number) = one.calendar else {
        return line.switch(id, false, false);
    };
    if let Some(colour) = calendar::chosen(cx, number) {
        return calendar::styling(cx, line, number, colour);
    }
    let edit = calendar::edit(cx, number).icon(Icon::Edit);
    line.control(super::super::block::Control::Widgets(vec![
        Widget::Press(edit),
        Widget::Switch {
            id,
            name,
            on: true,
            disabled: false,
        },
    ]))
}

/// The calendars new events can go to, when there are any.
fn targets<'m>(cx: &'m Cx<'_>) -> impl Iterator<Item = (&'m LinkedEntry, u32)> {
    let all = cx.model.accounts.iter().flat_map(|entry| &entry.calendars);
    all.filter(|one| one.writable)
        .filter_map(|one| Some((one, one.calendar?)))
}

/// Where new events go, once there is a choice.
fn target(cx: &Cx<'_>) -> Option<Block> {
    let mut chips: Vec<Press> = targets(cx)
        .map(|(one, number)| {
            let name = calendar::title(cx, &one.name);
            Press::new(TARGET.item(u64::from(number)), name).toggled(one.is_target)
        })
        .collect();
    if chips.is_empty() {
        return None;
    }
    let here = chips.iter().all(|chip| chip.toggled != Some(true));
    chips.insert(0, Press::new(TARGET.item(0), "Notch").toggled(here));
    let line = Line::new(TARGET, cx.say(Text::AccountTarget)).buttons(chips);
    Some(line.into())
}

/// Every page this can open.
#[cfg(all(test, feature = "dev"))]
pub(in crate::settings_window) fn sites() -> impl Iterator<Item = &'static str> {
    let all = PICKS.iter().filter_map(|pick| site(*pick));
    all.map(|(address, _)| address)
}
