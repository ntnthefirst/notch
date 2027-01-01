use super::*;
use crate::storage::testing::TestDir;

fn entered(provider: Provider, address: &str, server: &str) -> Entered {
    Entered {
        provider,
        address: address.to_owned(),
        server: server.to_owned(),
        password: Plain::from(b"geheim woord".to_vec()),
    }
}

#[test]
fn only_what_can_work_is_taken() {
    let check = |provider, address, server| entered(provider, address, server).check();
    assert_eq!(
        check(Provider::Gmail, "jan@gmail.com", ""),
        Ok("imap.gmail.com".to_owned())
    );
    assert_eq!(
        check(Provider::Other, "jan", "Mail.Example.org"),
        Ok("mail.example.org".to_owned())
    );
    for address in [
        "",
        "jan",
        "@x.nl",
        "jan@x",
        "jan @x.nl",
        "jan@x.nl\r\nA1 LOGOUT",
    ] {
        assert_eq!(
            check(Provider::Gmail, address, ""),
            Err(NotAdded::BadAddress),
            "{address}"
        );
    }
    for server in [
        "",
        "localhost",
        "192.168.1.4",
        "a.nl/x",
        "a.nl:143",
        "https://a.nl",
        "a b.nl",
    ] {
        assert_eq!(
            check(Provider::Other, "jan", server),
            Err(NotAdded::BadServer),
            "{server}"
        );
    }
    assert_eq!(
        check(Provider::Microsoft, "jan@outlook.com", ""),
        Err(NotAdded::Microsoft)
    );
    assert_eq!(
        check(Provider::Other, "jan@x.nl", "outlook.office365.com"),
        Err(NotAdded::Microsoft)
    );
    let mut empty = entered(Provider::Gmail, "jan@gmail.com", "");
    empty.password = Plain::from(Vec::new());
    assert_eq!(empty.check(), Err(NotAdded::BadPassword));
}

#[test]
fn accounts_come_back_and_the_password_is_nowhere_in_the_open() {
    let dir = TestDir::new("mail-accounts");
    let data = dir.data_dir();
    let mut accounts = Accounts::load(data.clone());
    let first = accounts
        .add(&entered(Provider::Apple, "jan@icloud.com", ""))
        .unwrap();
    let second = accounts
        .add(&entered(Provider::Other, "piet", "mail.example.org"))
        .unwrap();

    let text = String::from_utf8(data.read(FILE).unwrap().unwrap()).unwrap();
    assert!(!text.contains("geheim"));
    let again = Accounts::load(data.clone());
    assert_eq!(again.list(), accounts.list());
    let login = again.get(first).unwrap().login().unwrap();
    assert_eq!(login.users, ["jan", "jan@icloud.com"]);
    let Credential::Password(password) = login.credential else {
        panic!("no password");
    };
    assert_eq!(&password[..], b"geheim woord");

    accounts.remove(first).unwrap();
    accounts.remove(second).unwrap();
    let text = String::from_utf8(data.read(FILE).unwrap().unwrap()).unwrap();
    assert!(!text.contains("piet") && !text.contains("password"));
}

#[test]
fn an_address_that_is_added_again_gets_the_new_password() {
    let dir = TestDir::new("mail-again");
    let mut accounts = Accounts::load(dir.data_dir());
    let old = accounts
        .add(&entered(Provider::Gmail, "jan@gmail.com", ""))
        .unwrap();
    let new = accounts
        .add(&entered(Provider::Gmail, "jan@gmail.com", ""))
        .unwrap();
    assert_ne!(old, new);
    assert_eq!(accounts.list().len(), 1);
    for number in 1..MAX_ACCOUNTS {
        let address = format!("a{number}@gmail.com");
        accounts
            .add(&entered(Provider::Gmail, &address, ""))
            .unwrap();
    }
    let more = accounts.add(&entered(Provider::Gmail, "meer@gmail.com", ""));
    assert_eq!(more, Err(NotAdded::TooMany));
}

#[test]
fn a_file_cannot_send_a_password_to_another_server() {
    let text = r#"{"version":1,"accounts":[
        {"id":1,"provider":"gmail","address":"a@gmail.com","server":"evil.example.com","password":"00"},
        {"id":1,"provider":"gmail","address":"b@gmail.com","server":"","password":"00"},
        {"id":2,"provider":"other","address":"c","server":"127.0.0.1","password":"00"},
        {"id":3,"provider":"other","address":"d","server":"mail.example.org","password":"0"},
        {"id":4,"provider":"nobody"}, 5]}"#;
    let accounts = read(text.as_bytes()).unwrap();
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0].server, "imap.gmail.com");
    for other in [
        "",
        "[]",
        "{}",
        r#"{"version":2,"accounts":[]}"#,
        r#"{"version":1}"#,
    ] {
        assert!(read(other.as_bytes()).is_none(), "{other}");
    }
}

#[test]
fn the_page_of_a_message_is_one_the_browser_may_open() {
    for provider in Provider::ALL {
        let account = Account {
            id: 1,
            provider,
            address: "jan+x@gmail.com".to_owned(),
            server: String::new(),
            sealed: Vec::new(),
        };
        for id in ["", "a=b/c&d#e \"@mail.example"] {
            let page = account.page_of(id);
            let opens = |page: String| HttpsUrl::parse(&page, Purpose::Link).is_ok();
            assert!(page.is_none_or(opens), "{provider:?}");
        }
        let page = provider.password_page();
        assert!(page.is_none_or(|page| HttpsUrl::parse(page, Purpose::Link).is_ok()));
        assert!(!format!("{account:?}").contains("jan"));
    }
}
