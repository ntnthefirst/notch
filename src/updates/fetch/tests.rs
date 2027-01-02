use std::fs;

use super::*;
use crate::hex;
use crate::net::testing::{FakeFetcher, moved, ok, status};
use crate::net::{FetchError, Response};
use crate::platform::scratch::Scratch;
use crate::testing::noise;

const START: &str = "https://github.com/a/b/releases/download/v9.0.0/notch.exe";
const ASSETS: &str = "https://release-assets.githubusercontent.com/x?sig=1";

/// A program that is none, but passes for one.
fn program() -> Vec<u8> {
    let mut bytes = program::made_up_head();
    bytes.extend(noise(200_000, 11));
    bytes
}

fn asset(bytes: &[u8]) -> Asset {
    let mut sum = Sha256::new().unwrap();
    sum.add(bytes).unwrap();
    Asset {
        url: HttpsUrl::parse(START, Purpose::Source).unwrap(),
        size: bytes.len() as u64,
        sha256: sum.finish().unwrap(),
    }
}

fn whole(body: &[u8]) -> Result<Response, FetchError> {
    Ok(Response {
        status: 200,
        body: body.to_vec(),
        ..Response::default()
    })
}

struct Bench {
    folder: Scratch,
    program: PathBuf,
}

impl Bench {
    fn new(tag: &str) -> Self {
        let folder = Scratch::new(tag);
        let program = folder.path().join("notch.exe");
        fs::write(&program, b"old").unwrap();
        Self { folder, program }
    }

    fn bring(
        &self,
        asset: &Asset,
        replies: Vec<Result<Response, FetchError>>,
    ) -> Result<Ready, Trouble> {
        bring(
            &FakeFetcher::new(replies),
            &self.program,
            asset,
            &mut |_| true,
        )
    }

    /// The old program is all there is.
    fn assert_untouched(&self) {
        assert_eq!(fs::read(&self.program).unwrap(), b"old");
        assert_eq!(fs::read_dir(self.folder.path()).unwrap().count(), 1);
    }
}

#[test]
fn a_release_is_asked_for_in_one_place_without_saying_who_asks() {
    let answer = r#"{"tag_name": "v9.0.0", "draft": false, "prerelease": false}"#;
    let network = FakeFetcher::new(vec![ok(answer)]);
    let release = look(&network).unwrap();
    assert_eq!(release.version.to_string(), "9.0.0");
    assert_eq!(network.asked(), [source::LATEST]);
    let asked = &network.requests()[0];
    assert_eq!((&asked.etag, &asked.modified), (&None, &None));
}

#[test]
fn every_failure_to_look_has_its_own_reason() {
    for (reply, expected) in [
        (status(404), Trouble::NoRelease),
        (status(403), Trouble::Refused),
        (status(429), Trouble::Refused),
        (status(500), Trouble::Refused),
        (ok("{}"), Trouble::NoRelease),
        (ok("<html>"), Trouble::Strange),
        (moved(301, "https://example.org/x"), Trouble::Strange),
        (moved(301, "https://github.com/x"), Trouble::Strange),
        (Err(FetchError::TooLarge), Trouble::Strange),
        (Err(FetchError::Unreachable), Trouble::Offline),
        (Err(FetchError::Timeout), Trouble::Offline),
        (Err(FetchError::Insecure), Trouble::Offline),
    ] {
        assert_eq!(look(&FakeFetcher::new(vec![reply])), Err(expected));
    }
    // A repository that has another name by now.
    let on = moved(301, "https://api.github.com/repositories/1/releases/latest");
    let answer = r#"{"tag_name": "v9.0.0", "draft": false, "prerelease": false}"#;
    assert!(look(&FakeFetcher::new(vec![on, ok(answer)])).is_ok());
}

#[test]
fn the_program_comes_in_and_takes_the_place() {
    let bench = Bench::new("fetch-good");
    let bytes = program();
    let network = FakeFetcher::new(vec![moved(302, ASSETS), whole(&bytes)]);
    let mut told = Vec::new();
    let ready = bring(&network, &bench.program, &asset(&bytes), &mut |so_far| {
        told.push(so_far);
        true
    });
    assert_eq!(network.asked(), [START, ASSETS]);
    assert_eq!(network.requests()[1].max_bytes, bytes.len());
    assert!(told.len() > 1 && told.is_sorted());
    assert_eq!(told.last(), Some(&(bytes.len() as u64)));
    // Nothing happens to the program until it is asked for.
    assert_eq!(fs::read(&bench.program).unwrap(), b"old");
    let placed = ready.unwrap().place().unwrap();
    assert!(fs::read(&bench.program).unwrap() == bytes);
    assert!(placed.undo());
    bench.assert_untouched();
}

#[test]
fn a_program_that_is_let_go_of_leaves_nothing() {
    let bench = Bench::new("fetch-dropped");
    let bytes = program();
    drop(bench.bring(&asset(&bytes), vec![whole(&bytes)]).unwrap());
    bench.assert_untouched();
}

#[test]
fn a_file_that_is_not_what_github_says_is_not_installed() {
    let bench = Bench::new("fetch-bad");
    let bytes = program();
    let mut other = bytes.clone();
    other[100_000] ^= 1;
    let none = noise(5_000, 2);
    for (asset, body) in [
        (asset(&bytes), &other),
        (asset(&bytes), &bytes[..bytes.len() - 1].to_vec()),
        (asset(&bytes[..bytes.len() - 1]), &bytes),
        (asset(&bytes), &Vec::new()),
        // All as announced, and still no program.
        (asset(&none), &none),
    ] {
        let result = bench.bring(&asset, vec![whole(body)]);
        assert_eq!(result.unwrap_err(), Trouble::Damaged);
        bench.assert_untouched();
    }
    assert_eq!(hex::encode(&asset(b"abc").sha256)[..8], *"ba7816bf");
}

#[test]
fn a_way_that_leaves_github_is_not_followed() {
    let bench = Bench::new("fetch-away");
    let bytes = program();
    for away in [
        "https://example.org/notch.exe",
        "http://github.com/notch.exe",
        "https://github.com.example.org/notch.exe",
        "https://127.0.0.1/notch.exe",
    ] {
        let replies = vec![moved(302, ASSETS), moved(302, away), whole(&bytes)];
        let result = bench.bring(&asset(&bytes), replies);
        assert_eq!(result.unwrap_err(), Trouble::Strange, "{away}");
        bench.assert_untouched();
    }
}

#[test]
fn a_connection_that_breaks_off_leaves_nothing() {
    let bench = Bench::new("fetch-broken");
    let bytes = program();
    for (reply, expected) in [
        (Err(FetchError::Unreachable), Trouble::Offline),
        (Err(FetchError::Timeout), Trouble::Offline),
        (status(404), Trouble::Refused),
        (status(503), Trouble::Refused),
    ] {
        let result = bench.bring(&asset(&bytes), vec![reply]);
        assert_eq!(result.unwrap_err(), expected);
        bench.assert_untouched();
    }
    // The app ends in the middle of it.
    let network = FakeFetcher::new(vec![whole(&bytes)]);
    let result = bring(&network, &bench.program, &asset(&bytes), &mut |_| false);
    assert!(result.is_err());
    bench.assert_untouched();
}

#[test]
fn a_folder_that_is_not_there_or_not_to_write_in_is_told_apart() {
    let bench = Bench::new("fetch-folder");
    let bytes = program();
    let network = FakeFetcher::default();
    let gone = bench.folder.path().join("gone").join("notch.exe");
    let result = bring(&network, &gone, &asset(&bytes), &mut |_| true);
    assert_eq!(result.unwrap_err(), Trouble::Disk);
    // Nothing was fetched for it.
    assert!(network.asked().is_empty());
}
