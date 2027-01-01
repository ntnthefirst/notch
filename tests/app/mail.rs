//! Mail on the panel of the running app. The server is in memory and the
//! account was there before the app started.

use notch::mail::account::{Accounts, Entered, Provider};
use notch::mail::port::fake::FakeMail;
use notch::pages::PageId;
use notch::pages::mail::row_id;
use notch::platform::protect::Plain;
use notch::platform::service_window::{message, timer};
use notch::settings::pages::Page;
use notch::storage::DataDir;
use notch::theme::mail::LINGER_MS;

use crate::support::{App, SETTLE_MS, on_a_hidden_desktop, profile};

fn entered() -> Entered {
    Entered {
        provider: Provider::Other,
        address: "robin@example.com".to_owned(),
        server: "imap.example.com".to_owned(),
        password: Plain::from(b"geheim".to_vec()),
    }
}

/// The app with an account and one message that waits on its server.
fn with_mail(test: &str) -> App {
    let data = DataDir::new(profile(test).data_dir());
    let mut accounts = Accounts::load(data);
    accounts.add(&entered()).unwrap();
    let app = App::with_pages(test);
    app.fakes().dial.arrive(FakeMail {
        uid: 7,
        seen: false,
        from: "Priya".to_owned(),
        subject: "Vertalingen".to_owned(),
        received: "04-Mar-2026 08:12:00 +0000".to_owned(),
        text: "Content-Type: text/plain\r\n\r\nAlles staat klaar.".to_owned(),
    });
    app
}

impl App {
    fn has_mail_page(&self) -> bool {
        self.look(|host, _| host.pages().contains(&PageId::Mail))
    }
}

#[test]
fn mail_is_fetched_when_its_page_opens_and_the_connection_goes_after_it() {
    on_a_hidden_desktop(|| {
        let app = with_mail("mail-page");
        app.open(Page::Home);
        app.pass(SETTLE_MS);
        // In the row, and nobody was contacted for that.
        assert!(app.has_mail_page());
        let server = app.fakes().dial.clone();
        assert!(server.dialled().is_empty());

        app.open(Page::Mail);
        app.until(|app| app.look(|_, cx| !cx.models.mail.unwrap().messages.is_empty()));
        assert_eq!(server.dialled(), ["imap.example.com"]);
        app.pass(SETTLE_MS);
        let key = app.look(|_, cx| cx.models.mail.unwrap().messages[0].key);
        app.click(row_id(key));
        app.until(|app| app.look(|_, cx| cx.models.mail.unwrap().open.is_some()));
        assert!(!server.is_seen(7));

        app.put_away();
        app.clock.advance_ms(LINGER_MS);
        app.deliver(message::TIMER, timer::PARTS, 0);
        app.until(|_| server.open() == 0);
        app.assert_asleep();
    });
}

#[test]
fn without_an_account_there_is_no_mail_page() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("mail-none");
        app.open(Page::Home);
        app.pass(SETTLE_MS);
        assert!(!app.has_mail_page());
        assert!(app.fakes().dial.dialled().is_empty());
    });
}
