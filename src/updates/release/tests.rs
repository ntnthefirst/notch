use super::*;

const SUM: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
const URL: &str = "https://github.com/ntnthefirst/notch/releases/download/v1.2.0/notch.exe";

/// What GitHub answers, with more in it than is read.
fn answer() -> String {
    format!(
        r###"{{"url": "https://api.github.com/x", "id": 1, "author": {{"login": "someone"}},
        "tag_name": "v1.2.0", "name": "1.2.0", "draft": false, "prerelease": false,
        "assets": [
            {{"name": "notes.txt", "state": "uploaded", "size": 3}},
            {{"name": "notch.exe", "state": "uploaded", "size": 3800000,
              "digest": "sha256:{SUM}", "browser_download_url": "{URL}"}}
        ],
        "body": "## New\n- Mail"}}"###
    )
}

fn read(answer: &str) -> Result<Release, Trouble> {
    Release::read(answer.as_bytes())
}

/// The program of the answer after `from` was replaced by `to`.
fn program_after(from: &str, to: &str) -> Option<Asset> {
    let answer = answer();
    assert!(answer.contains(from), "{from}");
    read(&answer.replace(from, to)).unwrap().program
}

#[test]
fn a_release_gives_its_version_its_notes_and_its_program() {
    let release = read(&answer()).unwrap();
    assert_eq!(release.version.to_string(), "1.2.0");
    assert_eq!(release.notes, "New\n\u{2022} Mail");
    let program = release.program.unwrap();
    assert_eq!(program.url.as_str(), URL);
    assert_eq!(program.size, 3_800_000);
    assert_eq!(hex::encode(&program.sha256), SUM);
}

#[test]
fn a_draft_or_a_version_for_trying_out_is_no_release() {
    for (from, to) in [
        ("\"draft\": false", "\"draft\": true"),
        ("\"prerelease\": false", "\"prerelease\": true"),
        ("\"prerelease\": false", "\"prerelease\": 0"),
        ("\"draft\": false, ", ""),
    ] {
        let result = read(&answer().replace(from, to));
        assert_eq!(result, Err(Trouble::NoRelease), "{to}");
    }
}

#[test]
fn an_answer_without_a_version_is_strange() {
    for tag in ["1.2.0", "v1.2", "v1.2.0-beta", "latest", ""] {
        let result = read(&answer().replace("v1.2.0\", \"name", &format!("{tag}\", \"name")));
        assert_eq!(result, Err(Trouble::Strange), "{tag}");
    }
    for answer in ["", "null", "[]", "<html></html>", "{\"draft\":"] {
        assert!(read(answer).is_err(), "{answer}");
    }
}

#[test]
fn a_program_without_a_proper_digest_is_never_installed() {
    let digest = format!("\"sha256:{SUM}\"");
    for other in [
        "null",
        "\"\"",
        "\"sha256:\"",
        "12",
        &format!("\"{SUM}\""),
        &format!("\"sha512:{SUM}\""),
        &format!("\"sha256:{}\"", &SUM[2..]),
        &format!("\"sha256:{SUM}00\""),
        &format!("\"sha256:{}zz\"", &SUM[2..]),
        &format!("\"SHA256:{SUM}\""),
    ] {
        assert_eq!(program_after(&digest, other), None, "{other}");
    }
    assert_eq!(program_after(&format!("\"digest\": {digest},"), ""), None);
}

#[test]
fn a_program_of_the_wrong_name_size_or_place_is_not_installed() {
    for (from, to) in [
        ("\"notch.exe\"", "\"Notch.exe\""),
        ("\"notch.exe\"", "\"notch.exe.zip\""),
        // Two of them: which one is it?
        ("\"notes.txt\"", "\"notch.exe\""),
        ("3800000", "0"),
        ("3800000", "-1"),
        ("3800000", "3.5"),
        ("3800000", "40000000"),
        (
            "\"uploaded\", \"size\": 3800000",
            "\"starter\", \"size\": 3800000",
        ),
        ("https://github.com", "http://github.com"),
        ("https://github.com", "https://github.example.com"),
        ("https://github.com", "https://someone:secret@github.com"),
    ] {
        assert_eq!(program_after(from, to), None, "{to}");
    }
    assert!(program_after("\"notes.txt\"", "\"other.txt\"").is_some());
    // The rest of the release can still be told.
    let bare = r#"{"tag_name": "v1.2.0", "draft": false, "prerelease": false, "body": null}"#;
    let release = read(bare).unwrap();
    assert_eq!((release.notes.as_str(), release.program), ("", None));
}
