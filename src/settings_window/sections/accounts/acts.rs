//! What the controls of the accounts do.

use super::*;
use crate::accounts::Secret;
use crate::app::calendar::AccountAct;
use crate::settings_window::effect::SettingsEffect;
use crate::settings_window::fields::{LINK, filled};
use crate::settings_window::sections::{Act, segment};

/// Puts the form away. An account that is being asked for does not come.
pub(in crate::settings_window) fn leave(act: &mut Act<'_>) {
    if act.state.joined {
        act.out.push(SettingsEffect::Account(AccountAct::Cancel));
    }
    act.state.close_account();
}

/// Sends off what is in the form, if it does.
fn submit(act: &mut Act<'_>) {
    let Some(form) = act.state.account else {
        return;
    };
    if act.state.joined && act.model.joining == JoinState::Busy {
        return;
    }
    act.state.joined = false;
    let fields = &act.state.fields;
    let (user, server) = (fields.user.text().trim(), fields.server.text());
    let problem = match form {
        AccountForm::Add(Pick::With(provider)) => {
            if provider.server(server).is_err() {
                Some(Text::AccountBadServer)
            } else if user.is_empty() || user.contains(':') {
                Some(Text::AccountBadUser)
            } else {
                None
            }
        }
        AccountForm::Renew(_) => None,
        AccountForm::Add(_) => return,
    };
    let (user, server) = (user.to_owned(), server.to_owned());
    act.state.bad_account = problem;
    if problem.is_some() {
        return;
    }
    let typed = act.state.fields.take_password();
    let Some(secret) = std::str::from_utf8(&typed).ok().and_then(Secret::new) else {
        act.state.bad_account = Some(Text::AccountBadPassword);
        return;
    };
    let wish = match form {
        AccountForm::Add(Pick::With(provider)) => {
            act.state.joined = true;
            AccountAct::Add {
                provider,
                server,
                user,
                secret,
            }
        }
        AccountForm::Renew(id) => {
            act.state.close_account();
            AccountAct::Renew(id, secret)
        }
        AccountForm::Add(_) => return,
    };
    act.out.push(SettingsEffect::Account(wish));
}

pub(in crate::settings_window) fn entered(field: Id, act: &mut Act<'_>) {
    if matches!(field, SERVER | USER | PASSWORD) {
        submit(act);
    }
}

pub(in crate::settings_window) fn activate(id: Id, act: &mut Act<'_>) {
    match id {
        ADD => {
            act.state.close_account();
            act.state.pending = None;
            act.state.account = Some(AccountForm::Add(PICKS[0]));
        }
        CONNECT => submit(act),
        LEAVE => leave(act),
        KEEP => act.state.pending = None,
        TO_LINK => {
            leave(act);
            act.state.fields.link = filled("");
            act.state.focus = Some(LINK);
        }
        SITE => {
            if let Some(AccountForm::Add(pick)) = act.state.account
                && let Some((address, _)) = site(pick)
            {
                act.out.push(SettingsEffect::OpenSite(address));
            }
        }
        _ => {
            pick(id, act);
            of_account(id, act);
            of_calendar(id, act);
        }
    }
}

/// Another provider. The name stays, and the password does not: it is for
/// one of them only.
fn pick(id: Id, act: &mut Act<'_>) {
    let Some(at) = segment(id, PICK, PICKS.len()) else {
        return;
    };
    if act.state.joined {
        act.out.push(SettingsEffect::Account(AccountAct::Cancel));
        act.state.joined = false;
    }
    drop(act.state.fields.take_password());
    act.state.bad_account = None;
    act.state.account = Some(AccountForm::Add(PICKS[at]));
}

fn of_account(id: Id, act: &mut Act<'_>) {
    for entry in &act.model.accounts {
        let n = u64::from(entry.id);
        if id == SYNC.item(n) {
            act.out.push(SettingsEffect::SyncCalendars);
        } else if id == RENEW.item(n) {
            act.state.close_account();
            act.state.account = Some(AccountForm::Renew(entry.id));
            act.state.focus = Some(PASSWORD);
        } else if id == REMOVE.item(n) {
            act.state.close_account();
            act.state.editing = None;
            act.state.pending = Some(Pending::RemoveAccount(entry.id));
        } else if id == SURE.item(n) {
            act.state.pending = None;
            let wish = AccountAct::Remove(entry.id);
            act.out.push(SettingsEffect::Account(wish));
        }
    }
}

fn of_calendar(id: Id, act: &mut Act<'_>) {
    if id == TARGET.item(0) {
        let wish = AccountAct::Target(None);
        act.out.push(SettingsEffect::Account(wish));
    }
    let all = act.model.accounts.iter().flat_map(|entry| &entry.calendars);
    for one in all {
        let wish = if id == SHOWN.item(one.key) {
            AccountAct::Switch(one.key, one.calendar.is_none())
        } else if one
            .calendar
            .is_some_and(|n| id == TARGET.item(u64::from(n)))
        {
            AccountAct::Target(one.calendar)
        } else {
            continue;
        };
        act.out.push(SettingsEffect::Account(wish));
    }
}
