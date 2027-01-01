//! What GitHub says about a release, read with suspicion: every field is
//! checked before anything is done with it.

use super::source::FILE;
use super::{Trouble, Version, notes};
use crate::hex;
use crate::json::{self, Value};
use crate::net::{HttpsUrl, Purpose};
use crate::theme::updates::PROGRAM_MAX_BYTES;

/// The bytes of a SHA-256.
pub type Digest = [u8; 32];

const DIGEST_KIND: &str = "sha256:";

/// A version that everybody can get.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// What is new in it, as plain text.
    pub notes: String,
    /// The program. Nothing when GitHub does not say enough about it to
    /// install it.
    pub program: Option<Asset>,
}

/// The program of a release, as GitHub describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub url: HttpsUrl,
    pub size: u64,
    pub sha256: Digest,
}

impl Release {
    /// Reads the answer of GitHub.
    pub fn read(answer: &[u8]) -> Result<Self, Trouble> {
        let value = json::parse_bytes(answer).map_err(|_| Trouble::Strange)?;
        let is_off = |key| value.get(key).and_then(Value::as_bool) == Some(false);
        if !is_off("draft") || !is_off("prerelease") {
            return Err(Trouble::NoRelease);
        }
        let tag = value.get("tag_name").and_then(Value::as_str);
        let version = tag.and_then(Version::from_tag).ok_or(Trouble::Strange)?;
        let notes = value.get("body").and_then(Value::as_str);
        Ok(Self {
            version,
            notes: notes::plain(notes.unwrap_or_default()),
            program: program_of(&value),
        })
    }
}

/// The one file with the right name, when everything about it is right.
fn program_of(release: &Value) -> Option<Asset> {
    let files = release.get("assets")?.as_array()?;
    let is_ours = |file: &&Value| file.get("name").and_then(Value::as_str) == Some(FILE);
    let mut ours = files.iter().filter(is_ours);
    let (file, None) = (ours.next()?, ours.next()) else {
        return None;
    };
    if file.get("state")?.as_str()? != "uploaded" {
        return None;
    }
    let size = file.get("size")?.as_u64()?;
    if size == 0 || size > PROGRAM_MAX_BYTES {
        return None;
    }
    let url = file.get("browser_download_url")?.as_str()?;
    let url = HttpsUrl::parse(url, Purpose::Source).ok()?;
    Some(Asset {
        url: Some(url).filter(super::source::has_files)?,
        size,
        sha256: digest(file.get("digest")?.as_str()?)?,
    })
}

fn digest(text: &str) -> Option<Digest> {
    let digits = text.strip_prefix(DIGEST_KIND)?;
    hex::decode(digits, 2 * size_of::<Digest>())?
        .try_into()
        .ok()
}

#[cfg(test)]
mod tests;
