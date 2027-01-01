//! The accounts with calendars in the settings.

use super::*;
use crate::accounts::Provider;
use crate::app::calendar::{AccountAct, JoinState};
use crate::calendar::sync::Failure;
use crate::settings_window::scenes::accounts::sample;
use crate::ui::Stroke;

const ADD: Id = Id::new("settings.account.add");
const PICK: Id = Id::new("settings.account.pick");
const CONNECT: Id = Id::new("settings.account.connect");
const LEAVE: Id = Id::new("settings.account.leave");
const SERVER: Id = Id::new("settings.field.server");
const USER: Id = Id::new("settings.field.user");
const PASSWORD: Id = Id::new("settings.field.password");

fn text(window: &Window, field: Id) -> String {
    let fields = &window.stage.screen.state.fields;
    fields.get(field).unwrap().text().to_owned()
}

fn wish(mut out: Vec<SettingsEffect>) -> AccountAct {
    assert_eq!(out.len(), 1);
    match out.remove(0) {
        SettingsEffect::Account(act) => act,
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_account_is_asked_for_with_what_was_typed() {
    let mut window = Window::open(Section::Calendar);
    window.click(ADD);
    // Nextcloud: the one that asks where it is.
    window.click(PICK.item(4));
    assert_eq!(window.click(CONNECT), []);
    window.typed(SERVER, "cloud.example.com");
    assert_eq!(window.click(CONNECT), []);
    window.typed(USER, "sam");
    assert_eq!(window.click(CONNECT), []);
    window.typed(PASSWORD, "geheim");
    assert!(!window.shows("geheim"));
    let AccountAct::Add {
        provider,
        server,
        user,
        ..
    } = wish(window.click(CONNECT))
    else {
        panic!("not added");
    };
    assert_eq!(provider, Provider::Nextcloud);
    assert_eq!((&*server, &*user), ("cloud.example.com", "sam"));
    assert_eq!(text(&window, PASSWORD), "");

    // Refused: it says so, and only the password has to be typed again.
    window.stage.model.joining = JoinState::Failed(Failure::SignIn);
    window.draw();
    assert!(window.shows(Failure::SignIn.sentence(Lang::Nl)));
    assert_eq!(text(&window, USER), "sam");
    window.stage.screen.account_added();
    window.draw();
    assert_eq!(text(&window, USER), "");
    assert!(
        window
            .stage
            .screen
            .kit()
            .frame()
            .elements()
            .iter()
            .any(|one| one.id == ADD)
    );
}

#[test]
fn a_password_does_not_go_to_another_provider_nor_out_of_the_field() {
    let mut window = Window::open(Section::Calendar);
    window.click(ADD);
    window.typed(USER, "sam@example.com");
    window.typed(PASSWORD, "geheim");
    for key in [Key::A, Key::C, Key::X] {
        let stroke = Stroke::new(key).ctrl();
        assert_eq!(window.stage.act(Input::Key(stroke)), []);
    }
    window.click(PICK.item(3));
    assert_eq!(text(&window, PASSWORD), "");
    assert_eq!(text(&window, USER), "sam@example.com");
    window.typed(PASSWORD, "geheim");
    window.click(LEAVE);
    assert_eq!(text(&window, PASSWORD), "");
}

#[test]
fn escape_stops_an_account_that_is_on_its_way() {
    let mut window = Window::open(Section::Calendar);
    window.click(ADD);
    window.typed(USER, "sam@example.com");
    window.typed(PASSWORD, "geheim");
    window.click(CONNECT);
    window.stage.model.joining = JoinState::Busy;
    window.draw();
    assert_eq!(window.click(CONNECT), []);
    assert_eq!(wish(window.key(Key::Escape)), AccountAct::Cancel);
    assert_eq!(window.key(Key::Escape), [SettingsEffect::Close]);
}

#[test]
fn google_leads_to_its_page_and_to_the_link() {
    let mut window = Window::open(Section::Calendar);
    window.click(ADD);
    window.click(PICK.item(1));
    let out = window.click(Id::new("settings.account.site"));
    assert!(matches!(out[..], [SettingsEffect::OpenSite(_)]));
    window.click(Id::new("settings.account.link"));
    let link = Id::new("settings.field.link");
    let focus = window.stage.screen.kit().interaction().focused();
    assert_eq!(focus, Some(link));
}

#[test]
fn every_site_is_one_the_app_opens() {
    for site in crate::settings_window::sections::account_sites() {
        assert!(crate::pages::Link::parse(site).is_some(), "{site}");
    }
}

#[test]
fn an_account_and_its_calendars_do_what_they_say() {
    let mut window = Window::open(Section::Calendar);
    window.stage.model.accounts = sample();
    window.draw();
    let shown = Id::new("settings.account.shown");
    let act = |window: &mut Window, id| wish(window.click(id));
    assert_eq!(act(&mut window, shown.item(3)), AccountAct::Switch(3, true));
    assert_eq!(
        act(&mut window, shown.item(1)),
        AccountAct::Switch(1, false)
    );
    let target = Id::new("settings.account.target");
    assert_eq!(act(&mut window, target.item(0)), AccountAct::Target(None));
    let other = act(&mut window, target.item(12));
    assert_eq!(other, AccountAct::Target(Some(12)));
    let sync = Id::new("settings.account.sync").item(1);
    assert_eq!(window.click(sync), [SettingsEffect::SyncCalendars]);

    // Removing takes a second click.
    let remove = Id::new("settings.account.remove").item(2);
    assert_eq!(window.click(remove), []);
    let sure = Id::new("settings.account.sure").item(2);
    assert_eq!(act(&mut window, sure), AccountAct::Remove(2));

    window.click(Id::new("settings.account.renew").item(2));
    window.typed(PASSWORD, "nieuw");
    let renewed = act(&mut window, CONNECT);
    assert!(matches!(renewed, AccountAct::Renew(2, _)));

    window.click(Id::new("settings.calendar.edit").item(11));
    window.typed(Id::new("settings.field.rename"), " 2");
    let out = window.click(Id::new("settings.calendar.save").item(11));
    assert!(matches!(
        out[..],
        [SettingsEffect::ChangeCalendar { id: 11, .. }]
    ));
}
