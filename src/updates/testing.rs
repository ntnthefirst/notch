//! A release as GitHub describes it, for tests that need one.

use super::source;
use crate::hex;
use crate::platform::sha256::Sha256;

/// What GitHub answers when the last release is `version` with `program`
/// in it. The notes hold a list of one thing.
pub fn answer(version: &str, program: &[u8]) -> windows::core::Result<String> {
    let mut sum = Sha256::new()?;
    sum.add(program)?;
    let digest = hex::encode(&sum.finish()?);
    let page = source::PAGE.trim_end_matches("latest");
    Ok(format!(
        r#"{{"tag_name": "v{version}", "draft": false, "prerelease": false,
            "body": "- A new thing", "assets": [{{"name": "notch.exe",
            "state": "uploaded", "size": {}, "digest": "sha256:{digest}",
            "browser_download_url": "{page}download/v{version}/notch.exe"}}]}}"#,
        program.len()
    ))
}
