//! Mail accounts: where the mail is, the steps to a password for this app,
//! and the accounts there are. A password goes into its field and not out
//! of it.

use super::super::block::{Below, Block, Control, Line, Press};
use super::super::effect::SettingsEffect;
use super::super::fields::{Fields, MAIL_ADDRESS, MAIL_PASSWORD, MAIL_SERVER};
use super::super::state::Pending;
use super::{Act, Cx, segment};
use crate::mail::account::{Entered, Entry, Provider, Standing, Wish};
use crate::pages::Link;
use crate::platform::protect::Plain;
use crate::strings::Text;
use crate::ui::{Emphasis, Id, Tone};

const PROVIDER: Id = Id::new("settings.mail.provider");
const STEPS: Id = Id::new("settings.mail.steps");
const PAGE: Id = Id::new("settings.mail.page");
const CONNECT: Id = Id::new("settings.mail.connect");
const ROW: Id = Id::new("settings.mail.row");
const REMOVE: Id = Id::new("settings.mail.remove");
const SURE: Id = Id::new("settings.mail.sure");
const CANCEL: Id = Id::new("settings.mail.cancel");
const BACKGROUND: Id = Id::new("settings.mail.background");

const fn name(provider: Provider) -> Text {
    match provider {
        Provider::Gmail => Text::PrefsMailGmail,
        Provider::Apple => Text::PrefsMailApple,
        Provider::Fastmail => Text::PrefsMailFastmail,
        Provider::Microsoft => Text::PrefsMailMicrosoft,
        Provider::Other => Text::PrefsMailOther,
    }
}

const fn steps(provider: Provider) -> Text {
    match provider {
        Provider::Gmail => Text::PrefsMailGmailSteps,
        Provider::Apple => Text::PrefsMailAppleSteps,
        Provider::Fastmail => Text::PrefsMailFastmailSteps,
        Provider::Microsoft => Text::MailMicrosoft,
        Provider::Other => Text::PrefsMailOtherSteps,
    }
}

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let chosen = cx.state.mail.provider;
    let choice = Control::Choice {
        id: PROVIDER,
        labels: Provider::ALL.iter().map(|one| cx.say(name(*one))).collect(),
        chosen: Provider::ALL
            .iter()
            .position(|one| *one == chosen)
            .unwrap_or(0),
    };
    let mut blocks = vec![
        cx.head(Text::PrefsMailAdd),
        Line::new(PROVIDER, cx.say(Text::PrefsMailProvider))
            .control(choice)
            .into(),
        how(cx, chosen).into(),
    ];
    if chosen != Provider::Microsoft {
        blocks.push(form(cx, chosen).into());
    }
    blocks.push(cx.head(Text::PrefsMailYours));
    let accounts = &cx.model.mail;
    if accounts.is_empty() {
        blocks.push(Block::Text {
            key: ROW.child("none"),
            text: cx.say(Text::PrefsMailNone),
            tone: Tone::Secondary,
        });
    }
    blocks.extend(accounts.iter().map(|entry| row(cx, entry).into()));
    let background = cx.model.settings.mail.background;
    blocks.push(
        Line::new(BACKGROUND, cx.say(Text::PrefsMailBackground))
            .note(cx.say(Text::PrefsMailBackgroundNote))
            .switch(BACKGROUND, background, accounts.is_empty())
            .into(),
    );
    blocks.push(Block::Text {
        key: ROW.child("private"),
        text: cx.say(Text::PrefsMailPrivate),
        tone: Tone::Secondary,
    });
    blocks
}

/// What the user does first, with the page where that is.
fn how(cx: &Cx<'_>, provider: Provider) -> Line {
    let title = match provider {
        Provider::Microsoft => Text::PrefsMailNotYet,
        Provider::Other => Text::PrefsMailServer,
        _ => Text::PrefsMailSteps,
    };
    let line = Line::new(STEPS, cx.say(title));
    let words = cx.say(steps(provider));
    if provider == Provider::Microsoft {
        return line.warn(words);
    }
    let line = line.note(words);
    if provider.password_page().is_none() {
        return line;
    }
    line.buttons(vec![Press::new(PAGE, cx.say(Text::PrefsMailOpenPage))])
}

fn form(cx: &Cx<'_>, provider: Provider) -> Line {
    let field = |id, name, placeholder| Below::Field {
        id,
        name: cx.say(name),
        placeholder: cx.say(placeholder),
    };
    let fields = &cx.state.fields;
    let empty = fields.mail_address.is_empty() || fields.mail_password.is_empty();
    let button = Press::new(CONNECT, cx.say(Text::PrefsMailConnect))
        .emphasis(Emphasis::Primary)
        .disabled(empty);
    let mut line = Line::new(CONNECT, cx.say(Text::PrefsMailDetails)).buttons(vec![button]);
    if let Some(problem) = cx.state.mail.problem {
        line = line.warn(problem.sentence(cx.lang));
    }
    line = line.below(field(
        MAIL_ADDRESS,
        Text::PrefsMailAddress,
        Text::PrefsMailAddressHint,
    ));
    if provider.server().is_none() {
        line = line.below(field(
            MAIL_SERVER,
            Text::PrefsMailServer,
            Text::PrefsMailServerHint,
        ));
    }
    line.below(field(
        MAIL_PASSWORD,
        Text::PrefsMailPassword,
        Text::PrefsMailPassword,
    ))
}

fn row(cx: &Cx<'_>, entry: &Entry) -> Line {
    let n = u64::from(entry.id);
    let line = Line::new(ROW.item(n), entry.address.clone());
    if cx.state.pending == Some(Pending::RemoveMail(entry.id)) {
        let sure = Press::new(SURE.item(n), cx.say(Text::PrefsYesRemove));
        let cancel = Press::new(CANCEL, cx.say(Text::PrefsCancel));
        return line.note(cx.say(Text::PrefsMailRemoveSure)).buttons(vec![
            sure.emphasis(Emphasis::Danger),
            cancel.emphasis(Emphasis::Quiet),
        ]);
    }
    let line = match entry.standing {
        Standing::Resting => line.note(cx.say(Text::PrefsMailResting)),
        Standing::Connecting => line.note(cx.say(Text::PrefsMailConnecting)),
        Standing::Connected => line.note(cx.say(Text::PrefsMailConnected)),
        Standing::Failed(why) => line.warn(why.sentence(cx.lang)),
    };
    let remove = Press::new(REMOVE.item(n), cx.say(Text::PrefsRemove));
    line.buttons(vec![remove.emphasis(Emphasis::Quiet)])
}

/// Hands over what was typed, and keeps nothing of it.
fn connect(act: &mut Act<'_>) {
    let fields = &act.state.fields;
    if fields.mail_address.is_empty() || fields.mail_password.is_empty() {
        return;
    }
    // A password that is pasted often has a space at its end.
    let password = fields.mail_password.text().trim().as_bytes().to_vec();
    let entered = Entered {
        provider: act.state.mail.provider,
        address: fields.mail_address.text().trim().to_owned(),
        server: fields.mail_server.text().trim().to_owned(),
        password: Plain::from(password),
    };
    act.state.mail.problem = entered.check().err();
    if act.state.mail.problem.is_none() {
        act.state.fields = Fields::default();
        let wish = Wish::Add(Box::new(entered));
        act.out.push(SettingsEffect::Mail(wish));
    }
}

pub(super) fn entered(field: Id, act: &mut Act<'_>) {
    if [MAIL_ADDRESS, MAIL_SERVER, MAIL_PASSWORD].contains(&field) {
        connect(act);
    }
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    if let Some(at) = segment(id, PROVIDER, Provider::ALL.len()) {
        act.state.mail.provider = Provider::ALL[at];
        act.state.mail.problem = None;
        // Made for the one before.
        act.state.fields.mail_password = Fields::default().mail_password;
    } else if id == PAGE {
        let page = act.state.mail.provider.password_page();
        let link = page.and_then(Link::parse);
        act.out.extend(link.map(SettingsEffect::OpenLink));
    } else if id == CONNECT {
        connect(act);
    } else if id == BACKGROUND {
        act.change(|settings| settings.mail.background ^= true);
    } else if id == CANCEL {
        act.state.pending = None;
    }
    for entry in &act.model.mail {
        let n = u64::from(entry.id);
        if id == REMOVE.item(n) {
            act.state.pending = Some(Pending::RemoveMail(entry.id));
        } else if id == SURE.item(n) {
            act.state.pending = None;
            act.out.push(SettingsEffect::Mail(Wish::Remove(entry.id)));
        }
    }
}
