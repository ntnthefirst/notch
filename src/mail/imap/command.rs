//! The commands as the server wants to read them.

use super::{Ask, Credential, Session, Work};
use crate::mail::mime;
use crate::platform::protect::Plain;
use crate::theme::mail::{BODY_BYTES, LISTED};

impl Session {
    pub(super) fn command(&self, work: Work) -> Vec<u8> {
        match work {
            Work::Capability => b"CAPABILITY".to_vec(),
            Work::Login => self.sign_in(),
            Work::Select => b"SELECT INBOX".to_vec(),
            // An inbox with nothing in it has no first message to name.
            Work::List if self.count == 0 => b"NOOP".to_vec(),
            Work::List => {
                let first = self.count.saturating_sub(LISTED - 1).max(1);
                let what = "(UID FLAGS INTERNALDATE ENVELOPE)";
                format!("FETCH {first}:{} {what}", self.count).into_bytes()
            }
            Work::Asked(Ask::Read(uid)) => {
                format!("UID FETCH {uid} (UID BODY.PEEK[]<0.{BODY_BYTES}>)").into_bytes()
            }
            Work::Asked(Ask::Seen(uid)) => {
                format!("UID STORE {uid} +FLAGS.SILENT (\\Seen)").into_bytes()
            }
            Work::Idle => b"IDLE".to_vec(),
            Work::Look => b"NOOP".to_vec(),
        }
    }

    fn user(&self) -> (&str, Option<&Credential>) {
        let login = self.login.as_ref();
        let user = login.and_then(|login| login.users.get(self.user));
        let user = user.map(String::as_str).unwrap_or_default();
        (user, login.map(|login| &login.credential))
    }

    /// The command that signs in. The password goes after it, when the
    /// server takes it that way.
    fn sign_in(&self) -> Vec<u8> {
        match self.user() {
            (_, Some(Credential::Bearer(_))) => b"AUTHENTICATE XOAUTH2".to_vec(),
            (user, Some(Credential::Password(password))) if !self.can.plain => {
                let mut command = b"LOGIN ".to_vec();
                quote(user.as_bytes(), &mut command);
                command.push(b' ');
                quote(password, &mut command);
                command
            }
            _ => b"AUTHENTICATE PLAIN".to_vec(),
        }
    }

    /// Who we are, as the server asked for it.
    pub(super) fn proof(&self) -> Vec<u8> {
        let (user, credential) = self.user();
        let parts: [&[u8]; 4] = match credential {
            Some(Credential::Password(password)) => [b"\0", user.as_bytes(), b"\0", password],
            Some(Credential::Bearer(token)) => {
                let proof = [
                    b"user=",
                    user.as_bytes(),
                    b"\x01auth=Bearer ",
                    token,
                    b"\x01\x01",
                ];
                return mime::to_base64(&Plain::from(proof.concat()));
            }
            None => return Vec::new(),
        };
        mime::to_base64(&Plain::from(parts.concat()))
    }
}

/// Puts `text` between quotes. What would end the line is left out.
pub(super) fn quote(text: &[u8], out: &mut Vec<u8>) {
    out.push(b'"');
    for byte in text
        .iter()
        .filter(|byte| !matches!(byte, b'\r' | b'\n' | 0))
    {
        if matches!(byte, b'"' | b'\\') {
            out.push(b'\\');
        }
        out.push(*byte);
    }
    out.push(b'"');
}
