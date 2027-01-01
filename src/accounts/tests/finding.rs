//! Signing in, and finding the calendars.

use crate::accounts::discover;
use crate::accounts::door::Door;
use crate::accounts::provider::Provider;
use crate::accounts::testing::{PASSWORD, SERVER, Server, USER, WORK, password, plain, url};
use crate::calendar::sync::Failure;
use crate::net::{FetchError, HttpsUrl, Response};
use crate::theme::net::REDIRECTS_MAX;

fn home(server: &Server) -> Result<HttpsUrl, Failure> {
    server.with_door(|door| {
        let doors = Provider::Other.doors(&url(SERVER), USER);
        discover::home(door, &doors)
    })
}

fn moved(to: &str) -> Result<Response, FetchError> {
    Ok(Response {
        location: Some(to.to_owned()),
        ..plain(302)
    })
}

fn xml(text: &str) -> Result<Response, FetchError> {
    Ok(Response {
        body: text.as_bytes().to_vec(),
        ..plain(207)
    })
}

#[test]
fn the_calendars_are_found_from_the_name_of_the_server() {
    let server = Server::default();
    let home = home(&server).unwrap();
    assert_eq!(home.as_str(), "https://cal.example.com/dav/c/sam/");
    let found = server
        .with_door(|door| discover::list(door, &home))
        .unwrap();
    // The one with tasks is no calendar with events.
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].name, "Werk & zo");
    assert_eq!(found[0].url, format!("https://cal.example.com{WORK}"));
    assert!(found[0].writable && found[0].colour.is_some());
    assert_eq!(
        (found[0].ctag.as_str(), found[0].token.as_str()),
        ("c-0", "t-0")
    );
    assert!(!found[1].writable);
    assert!(found[0].is_at("https://p3-cal.example.com/dav/c/sam/werk/"));
    assert!(!found[0].is_at(&found[1].url));
    assert!(!format!("{:?}", found[0]).contains("Werk"));
}

#[test]
fn a_wrong_password_is_told_as_such() {
    let server = Server::default();
    let address = url(SERVER);
    let credential = password("iets anders");
    let door = Door::new(&server, Provider::Other, &address, USER, &credential);
    let doors = Provider::Other.doors(&address, USER);
    assert_eq!(discover::home(&door, &doors), Err(Failure::SignIn));
}

#[test]
fn the_password_goes_to_no_other_server() {
    for foreign in [
        "https://evil.example.com/dav/",
        "https://example.com/",
        "//evil.test.example/",
        "http://cal.example.com/dav/",
        "https://cal.example.com:444/",
        "https://127.0.0.1/",
    ] {
        let server = Server::default();
        server.force("PROPFIND", moved(foreign));
        assert_eq!(home(&server), Err(Failure::NotSecure), "{foreign}");
        assert_eq!(server.asked().len(), 1, "{foreign}");
    }
    // Nor to one that is named in an answer.
    let server = Server::default();
    let body = "<multistatus xmlns='DAV:'><response><href>/</href><propstat><prop>\
        <current-user-principal><href>https://evil.example.net/</href></current-user-principal>\
        </prop></propstat></response></multistatus>";
    server.force("PROPFIND", xml(body));
    assert_eq!(home(&server), Err(Failure::NotSecure));
    assert_eq!(server.asked().len(), 1);
}

#[test]
fn a_server_that_keeps_sending_on_is_left_alone() {
    let server = Server::default();
    for _ in 0..40 {
        server.force("PROPFIND", moved("/rond/"));
    }
    assert_eq!(home(&server), Err(Failure::Server));
    // Both places an account can begin at are tried.
    assert_eq!(server.asked().len(), 2 * (REDIRECTS_MAX + 1));
}

#[test]
fn a_redirect_keeps_the_method_and_the_password() {
    let server = Server::default();
    home(&server).unwrap();
    let asked = server.asked();
    assert_eq!(asked[1], "PROPFIND https://cal.example.com/dav/");
    assert!(server.last_header("Authorization").is_some());
}

#[test]
fn answers_that_make_no_sense_are_an_error_of_the_server() {
    for body in [
        "",
        "<html>",
        "<a/>",
        "<!DOCTYPE x><multistatus xmlns='DAV:'/>",
    ] {
        let server = Server::default();
        server.force("PROPFIND", xml(body));
        server.force("PROPFIND", xml(body));
        assert_eq!(home(&server), Err(Failure::Server), "{body}");
    }
    let server = Server::default();
    server.force("PROPFIND", Err(FetchError::Unreachable));
    assert_eq!(home(&server), Err(Failure::Offline));
}

#[test]
fn a_server_without_calendars_at_that_address_is_a_wrong_address() {
    let server = Server::default();
    let doors = [url("https://cal.example.com/elders/")];
    let found = server.with_door(|door| discover::home(door, &doors));
    assert_eq!(found, Err(Failure::BadLink));
}

#[test]
fn a_header_that_is_not_plain_stops_the_request() {
    let server = Server::default();
    server.with_door(|door| {
        // The password has a letter outside of ASCII, which base64 carries.
        let address = url(SERVER);
        let credential = password("\u{e9}\u{e9}n");
        let other = Door::new(&server, Provider::Other, &address, USER, &credential);
        assert_eq!(
            other.delete(&address, "\"v1\"").err(),
            Some(Failure::SignIn)
        );
        assert!(door.propfind(&address, false, "").is_ok());
    });
    assert!(!PASSWORD.is_empty());
}
