//! Sharing with a phone. The server is the real one, and listens on this
//! PC alone.

use std::io::{Read, Write};
use std::net::TcpStream;

use super::*;
use crate::pages::tray::ids::RECEIVE;
use crate::pages::tray::ids::{AGAIN, QR, STOP};
use crate::pages::tray::model::Link;
use crate::phone::server::StartError;

fn is_open(app: &TrayApp) -> bool {
    matches!(app.model().unwrap().sharing.stage, Link::Open(_))
}

/// Whether a phone could still connect.
fn answers(address: std::net::SocketAddr) -> bool {
    TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_ok()
}

fn get(rig: &Rig<'_>, path: &str) -> String {
    let server = rig.app.phone.server().unwrap();
    let link = server.link();
    let base = link.trim_start_matches("http://");
    let (host, token) = base.split_once('/').unwrap();
    let mut stream = TcpStream::connect(server.address()).unwrap();
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    write!(
        stream,
        "GET /{token}{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    String::from_utf8_lossy(&answer).into_owned()
}

#[test]
fn sharing_lasts_as_long_as_its_code_is_on_screen() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    assert!(rig.sharing.started().is_empty());
    rig.click(RECEIVE);
    rig.until(is_open);
    rig.frame();
    assert!(rig.rect(QR).width() > 0.0);
    assert_eq!(rig.sharing.started().len(), 1);
    let address = rig.app.phone.server().unwrap().address();
    assert!(address.ip().is_loopback());
    assert!(answers(address));

    rig.click(STOP);
    assert_eq!(rig.view(), View::Shelf);
    let end = Instant::now() + PATIENCE;
    while answers(address) {
        assert!(Instant::now() < end, "the door stays open");
    }

    // Hiding the panel shuts it as well.
    rig.click(RECEIVE);
    rig.until(is_open);
    rig.hide();
    assert!(rig.app.phone.server().is_none());
    assert_eq!(rig.view(), View::Shelf);
}

#[test]
fn a_phone_downloads_the_files_and_no_folders() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    let file = rig.file("a.txt");
    let folder = rig.dir.path().to_owned();
    assert!(rig.app.take(Action::SendToPhone(vec![folder, file])));
    rig.frame();
    rig.until(is_open);
    let started = rig.sharing.started();
    assert_eq!(started[0].offered.len(), 1);
    let model = rig.app.model().unwrap();
    assert_eq!(model.problem, Some(Text::PhoneNoFolders.get(Lang::Nl)));
    assert_eq!(model.sharing.offered[0].name, "a.txt");
    assert!(!model.sharing.offered[0].fetched);

    let page = get(&rig, "");
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    let answer = get(&rig, "file/0");
    assert!(answer.ends_with("a.txt"), "{answer}");
    rig.until(|app| app.model().unwrap().sharing.offered[0].fetched);
}

#[test]
fn what_a_phone_sent_stays_at_hand() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    rig.click(RECEIVE);
    rig.until(is_open);
    let folder = rig.sharing.receive_folder();
    fs::write(folder.join("photo.jpg"), b"x").unwrap();
    let event = Event::FileReceived {
        name: "photo.jpg".to_owned(),
        bytes: 1,
    };
    let session = rig.app.phone.session();
    rig.app.post.send(News::Phone(session, event.clone()));
    // What an earlier session still had to say does not count.
    rig.app.post.send(News::Phone(session - 1, event));
    rig.until(|app| !app.model().unwrap().sharing.received.is_empty());
    rig.click(STOP);
    rig.until(|app| !app.model().unwrap().shelf.is_empty());
    assert_eq!(rig.names(), ["photo.jpg"]);
}

#[test]
fn a_pc_without_a_network_says_so_and_can_try_again() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    rig.sharing.fail_next(StartError::NoNetwork);
    rig.click(RECEIVE);
    assert!(matches!(
        rig.app.model().unwrap().sharing.stage,
        Link::Failed(Text::PhoneNoNetwork)
    ));
    rig.click(AGAIN);
    rig.until(is_open);
}

#[test]
fn sharing_that_stopped_by_itself_can_start_again() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    rig.click(RECEIVE);
    rig.until(is_open);
    let stopped = Event::Stopped(crate::phone::session::StopReason::Idle);
    let session = rig.app.phone.session();
    rig.app.post.send(News::Phone(session, stopped));
    rig.until(|app| matches!(app.model().unwrap().sharing.stage, Link::Ended));
    assert!(rig.app.phone.server().is_none());
    rig.click(AGAIN);
    rig.until(is_open);
    assert_eq!(rig.sharing.started().len(), 2);
}
