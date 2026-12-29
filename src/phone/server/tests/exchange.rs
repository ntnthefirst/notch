//! What a phone normally does: open the page, download, send files.

use std::fs;
use std::io::Write;
use std::time::Duration;

use super::{Fixture, KIB, eventually, noise, parse, read_all, roomy};
use crate::phone::session::Event;
use crate::qr;

#[test]
fn the_page_is_served_in_the_phones_language() {
    let fixture = Fixture::start("page", roomy());
    let english = fixture.get("/");
    assert_eq!(english.status, 200);
    assert!(
        english
            .head
            .contains("Content-Type: text/html; charset=utf-8")
    );
    assert!(english.head.contains("Connection: close"));
    assert!(english.head.contains("Cache-Control: no-store"));
    assert!(
        english
            .head
            .contains(&format!("Content-Length: {}", english.body.len()))
    );
    assert!(english.text().contains("This connection is not encrypted."));
    // The page states the same limit the server enforces.
    assert!(english.text().contains("const MAX_BYTES = 1048576;"));

    let dutch = fixture.get_with("/", "Accept-Language: nl-BE,nl;q=0.9,en;q=0.8\r\n");
    assert!(
        dutch
            .text()
            .contains("Deze verbinding is niet versleuteld.")
    );
    // A phone in a language we do not speak gets the language of the PC.
    let other = fixture.get_with("/", "Accept-Language: fr-FR\r\n");
    assert!(other.text().contains("This connection is not encrypted."));
}

#[test]
fn offered_files_are_listed_and_downloaded() {
    let fixture = Fixture::start("download", roomy());
    let list = fixture.get("/files");
    assert_eq!(list.status, 200);
    assert!(list.head.contains("Content-Type: application/json"));
    assert_eq!(
        list.text(),
        "{\"files\":[{\"id\":0,\"name\":\"hello.txt\",\"size\":11},\
         {\"id\":1,\"name\":\"Foto \u{e9}t\u{e9} \\\"1\\\".bin\",\"size\":307200}]}"
    );

    let small = fixture.get("/file/0");
    assert_eq!(small.status, 200);
    assert_eq!(small.body, b"hello phone");
    assert!(
        small
            .head
            .contains("Content-Type: application/octet-stream")
    );
    assert!(
        small
            .head
            .contains("Content-Disposition: attachment; filename=\"hello.txt\"")
    );

    let big = fixture.get("/file/1");
    assert_eq!(big.body, noise(300 * KIB, 7));
    assert!(big.head.contains("Content-Length: 307200"));
    assert!(big.head.contains("filename=\"Foto _t_ _1_.bin\""));
    assert!(
        big.head
            .contains("filename*=UTF-8''Foto%20%C3%A9t%C3%A9%20%221%22.bin")
    );

    eventually("both downloads are reported", || {
        fixture.events()
            == [
                Event::FileDownloaded { index: 0 },
                Event::FileDownloaded { index: 1 },
            ]
    });
}

#[test]
fn a_download_names_an_offered_file_and_nothing_else() {
    let fixture = Fixture::start("download-missing", roomy());
    for path in [
        "/file/2",
        "/file/999999",
        "/file/hello.txt",
        "/file/..%2Foffered%2Fhello.txt",
    ] {
        let response = fixture.get(path);
        assert_eq!(response.status, 404, "{path}");
        assert!(response.body.is_empty());
    }
    // A file that disappeared is simply not there any more.
    fs::remove_file(fixture.scratch.path().join("offered").join("hello.txt")).unwrap();
    assert_eq!(fixture.get("/file/0").status, 404);
    assert!(!fixture.get("/files").text().contains("hello.txt"));
    assert!(fixture.events().is_empty());

    // The app can change what is offered while sharing runs.
    fixture.server().offer(Vec::new());
    assert_eq!(fixture.get("/files").text(), "{\"files\":[]}");
    assert_eq!(fixture.get("/file/1").status, 404);
}

#[test]
fn an_upload_lands_in_the_receive_folder() {
    let fixture = Fixture::start("upload", roomy());
    let content = noise(200 * KIB, 3);
    let response = fixture.upload("name=Foto%20%C3%A9t%C3%A9.jpg", &content);
    assert_eq!(response.status, 201);
    assert_eq!(response.text(), "{\"name\":\"Foto \u{e9}t\u{e9}.jpg\"}");

    let saved = fixture.received_folder().join("Foto \u{e9}t\u{e9}.jpg");
    assert_eq!(fs::read(saved).unwrap(), content);
    // No partial file stays behind.
    assert_eq!(fixture.received_names(), ["Foto \u{e9}t\u{e9}.jpg"]);
    let expected = Event::FileReceived {
        name: "Foto \u{e9}t\u{e9}.jpg".to_owned(),
        bytes: content.len() as u64,
    };
    assert_eq!(fixture.events(), [expected]);
}

#[test]
fn an_empty_or_nameless_upload_is_still_a_file() {
    let fixture = Fixture::start("upload-empty", roomy());
    assert_eq!(fixture.upload("name=empty.txt", b"").status, 201);
    assert_eq!(fixture.upload("", b"abc").text(), "{\"name\":\"file\"}");
    assert_eq!(
        fixture.upload("name=", b"def").text(),
        "{\"name\":\"file (2)\"}"
    );
    assert_eq!(fixture.received_names(), ["empty.txt", "file", "file (2)"]);
    assert_eq!(
        fs::read(fixture.received_folder().join("empty.txt")).unwrap(),
        b""
    );
}

#[test]
fn nothing_is_ever_overwritten() {
    let fixture = Fixture::start("no-overwrite", roomy());
    let folder = fixture.received_folder();
    fs::write(folder.join("photo.jpg"), b"already here").unwrap();
    // Even a leftover that only looks like a partial file is left alone.
    fs::write(folder.join("photo (2).jpg.part"), b"someone else's").unwrap();

    assert_eq!(
        fixture.upload("name=photo.jpg", b"first").text(),
        "{\"name\":\"photo (3).jpg\"}"
    );
    assert_eq!(
        fixture.upload("name=photo.jpg", b"second").text(),
        "{\"name\":\"photo (4).jpg\"}"
    );
    // Windows does not tell capitals apart in names, so this one is taken.
    assert_eq!(
        fixture.upload("name=PHOTO.JPG", b"third").text(),
        "{\"name\":\"PHOTO (5).JPG\"}"
    );

    assert_eq!(fs::read(folder.join("photo.jpg")).unwrap(), b"already here");
    assert_eq!(
        fs::read(folder.join("photo (2).jpg.part")).unwrap(),
        b"someone else's"
    );
    assert_eq!(fs::read(folder.join("photo (3).jpg")).unwrap(), b"first");
    assert_eq!(fs::read(folder.join("photo (4).jpg")).unwrap(), b"second");
    assert_eq!(fs::read(folder.join("PHOTO (5).JPG")).unwrap(), b"third");
    assert_eq!(fixture.received_names().len(), 5);
}

#[test]
fn hostile_names_stay_inside_the_folder() {
    let fixture = Fixture::start("hostile-names", roomy());
    let uploads = [
        ("name=..%2F..%2Fescape.txt", "escape.txt"),
        ("name=..%5C..%5C..%5Cescape2.txt", "escape2.txt"),
        ("name=C%3A%5CWindows%5Cescape3.txt", "escape3.txt"),
        ("name=%2Fabsolute.txt", "absolute.txt"),
        ("name=NUL", "_NUL"),
        ("name=aux.txt", "_aux.txt"),
        ("name=a%3Ab.txt%3A%3A%24DATA", "a_b.txt__$DATA"),
        ("name=trailing.%20.%20.", "trailing"),
        ("name=%2E%2E", "file"),
    ];
    for (query, saved_as) in uploads {
        let response = fixture.upload(query, b"x");
        assert_eq!(response.status, 201, "{query}");
        assert_eq!(
            response.text(),
            format!("{{\"name\":\"{saved_as}\"}}"),
            "{query}"
        );
    }
    // An overlong name is cut down, and still lands when folder and name
    // together are longer than Windows likes.
    let long = format!("name={}.txt", "n".repeat(3_000));
    let response = fixture.upload(&long, b"x");
    assert_eq!(response.status, 201);
    assert_eq!(
        response.text(),
        format!("{{\"name\":\"{}.txt\"}}", "n".repeat(116))
    );

    assert_eq!(fixture.received_names().len(), uploads.len() + 1);
    // Nothing appeared anywhere above the receive folder.
    let mut outside: Vec<String> = fs::read_dir(fixture.scratch.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    outside.sort();
    assert_eq!(outside, ["offered", "received"]);
    assert_eq!(
        fs::read_dir(fixture.scratch.path().join("offered"))
            .unwrap()
            .count(),
        2
    );
}

#[test]
fn a_request_that_arrives_in_small_pieces_is_served_whole() {
    let fixture = Fixture::start("pieces", roomy());
    let content = noise(5 * KIB, 11);
    let mut request = fixture.upload_head("name=slow.bin", content.len());
    request.extend_from_slice(&content);

    let mut stream = fixture.connect();
    // The head and the start of the body arrive a few bytes at a time,
    // split in awkward places; the rest follows in uneven pieces.
    for piece in request[..200].chunks(7) {
        stream.write_all(piece).unwrap();
        std::thread::sleep(Duration::from_millis(2));
    }
    for piece in request[200..].chunks(1_337) {
        stream.write_all(piece).unwrap();
        std::thread::sleep(Duration::from_millis(1));
    }
    let response = parse(&read_all(&mut stream));
    assert_eq!(response.status, 201);
    assert_eq!(
        fs::read(fixture.received_folder().join("slow.bin")).unwrap(),
        content
    );
}

#[test]
fn bytes_beyond_the_stated_length_are_not_part_of_the_file() {
    let fixture = Fixture::start("extra-bytes", roomy());
    let mut request = fixture.upload_head("name=exact.txt", 5);
    request.extend_from_slice(b"12345GET /smuggled HTTP/1.1\r\n\r\n");
    let response = fixture.send(&request);
    assert_eq!(response.status, 201);
    assert_eq!(
        fs::read(fixture.received_folder().join("exact.txt")).unwrap(),
        b"12345"
    );
    // One request per connection: the rest got no second answer.
    assert!(!response.text().contains("HTTP/1.1"));
}

#[test]
fn the_link_fits_a_small_code() {
    let fixture = Fixture::start("link", roomy());
    let link = fixture.server().link();
    let port = fixture.address.port();
    assert_eq!(link, format!("http://127.0.0.1:{port}/{}/", fixture.token));
    // Even the longest address, port and token stay in a small symbol.
    let longest = format!("http://192.168.100.100:65535/{}/", fixture.token);
    let code = qr::encode(longest.as_bytes(), qr::Level::M).unwrap();
    assert!(code.version() <= 4);
    assert_eq!(code.size(), 33);
}
