//! Where the releases of Notch are, and the only servers that are asked
//! about them.

use crate::net::HttpsUrl;

/// The repository on GitHub whose releases are the versions of Notch.
macro_rules! repository {
    () => {
        "ntnthefirst/notch"
    };
}

/// What GitHub says about the last release. Its "latest" is never a draft
/// and never a version for trying out.
pub const LATEST: &str = concat!(
    "https://api.github.com/repos/",
    repository!(),
    "/releases/latest"
);
/// The same for a person, in the browser.
pub const PAGE: &str = concat!("https://github.com/", repository!(), "/releases/latest");
/// The program among the files of a release.
pub const FILE: &str = "notch.exe";

/// Where the question goes.
const ANSWERS: [&str; 1] = ["api.github.com"];
/// Where the files of a release are: the address on GitHub itself, and the
/// two servers it sends on to.
const FILES: [&str; 3] = [
    "github.com",
    "release-assets.githubusercontent.com",
    "objects.githubusercontent.com",
];
const HTTPS_PORT: u16 = 443;

pub fn answers(url: &HttpsUrl) -> bool {
    is_among(url, &ANSWERS)
}

pub fn has_files(url: &HttpsUrl) -> bool {
    is_among(url, &FILES)
}

fn is_among(url: &HttpsUrl, hosts: &[&str]) -> bool {
    let host = url.host();
    url.port() == HTTPS_PORT && hosts.iter().any(|known| host.eq_ignore_ascii_case(known))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Purpose;

    fn url(text: &str) -> HttpsUrl {
        HttpsUrl::parse(text, Purpose::Source).unwrap()
    }

    #[test]
    fn the_repository_is_named_once() {
        assert!(answers(&url(LATEST)));
        assert!(has_files(&url(PAGE)));
        assert!(LATEST.contains(concat!("/", repository!(), "/")));
    }

    #[test]
    fn only_the_servers_of_github_itself_are_known() {
        for known in [
            "https://github.com/a/b/releases/download/v1.0.0/notch.exe",
            "https://release-assets.githubusercontent.com/x?sig=1",
            "https://objects.githubusercontent.com/x",
            "https://GitHub.com:443/x",
        ] {
            assert!(has_files(&url(known)), "{known}");
        }
        for other in [
            "https://github.com.example.org/x",
            "https://example.org/github.com",
            "https://notgithub.com/x",
            "https://raw.githubusercontent.com/a/b/main/notch.exe",
            "https://gist.github.com/x",
            "https://someone.github.io/x",
            "https://github.com:8443/x",
            "https://api.github.com/x",
        ] {
            assert!(!has_files(&url(other)), "{other}");
        }
        assert!(!answers(&url("https://github.com/x")));
    }
}
