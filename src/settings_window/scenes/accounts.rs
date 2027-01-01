//! Made-up accounts for the pictures.

use super::stage::Stage;
use crate::accounts::Provider;
use crate::app::calendar::{AccountEntry, AccountState, JoinState, LinkedEntry};
use crate::calendar::date::{Date, Time};
use crate::calendar::sync::Failure;
use crate::settings_window::fields::filled;
use crate::settings_window::state::{AccountForm, Pick};

fn calendar(key: u64, name: &str, colour: u8, writable: bool, on: bool) -> LinkedEntry {
    LinkedEntry {
        key,
        name: name.to_owned(),
        colour,
        writable,
        calendar: on.then_some(10 + key as u32),
        is_target: key == 1,
    }
}

/// One that is up to date, and one whose password is refused.
pub(super) fn sample() -> Vec<AccountEntry> {
    let day = Date::new(2026, 3, 4).zip(Time::new(14, 5, 0));
    vec![
        AccountEntry {
            id: 1,
            provider: Provider::Icloud,
            user: "sam.peeters@example.com".to_owned(),
            state: AccountState::Fresh(day.map(|(day, time)| day.at(time))),
            calendars: vec![
                calendar(1, "Thuis", 4, true, true),
                calendar(2, "Gezin", 2, true, true),
                calendar(3, "Feestdagen", 6, false, false),
            ],
        },
        AccountEntry {
            id: 2,
            provider: Provider::Nextcloud,
            user: "sam".to_owned(),
            state: AccountState::Failed(Failure::SignIn),
            calendars: vec![calendar(4, "Scouts", 1, true, true)],
        },
    ]
}

/// How the accounts stand in a picture.
#[derive(Clone, Copy, Debug)]
pub(super) enum Accounts {
    Listed,
    /// The form of an account, after the server refused it.
    Joining,
    Google,
    /// Another password for the one that is refused, and a calendar that
    /// is being changed.
    Renewing,
}

impl Accounts {
    pub(super) fn set(self, stage: &mut Stage) {
        let state = &mut stage.screen.state;
        match self {
            Self::Listed => stage.model.accounts = sample(),
            Self::Joining => {
                stage.model.joining = JoinState::Failed(Failure::SignIn);
                state.account = Some(AccountForm::Add(Pick::With(Provider::Icloud)));
                state.joined = true;
                state.fields.user = filled("sam.peeters@example.com");
                state.fields.password = filled("abcd-efgh-ijkl-mnop");
            }
            Self::Google => state.account = Some(AccountForm::Add(Pick::Google)),
            Self::Renewing => {
                stage.model.accounts = sample();
                state.account = Some(AccountForm::Renew(2));
                state.editing = Some((11, 4));
                state.fields.rename = filled("Thuis");
            }
        }
    }
}
