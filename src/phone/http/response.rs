//! Response heads. Every answer closes the connection and tells the browser
//! to keep nothing and load nothing from elsewhere.

use super::percent;

/// The statuses this server answers with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    Created,
    Accepted,
    BadRequest,
    Unauthorized,
    Forbidden,
    NotFound,
    MethodNotAllowed,
    LengthRequired,
    PayloadTooLarge,
    UriTooLong,
    ExpectationFailed,
    HeadTooLarge,
    ServerError,
    NotImplemented,
    Unavailable,
    VersionNotSupported,
    InsufficientStorage,
}

impl Status {
    pub const fn code(self) -> u16 {
        match self {
            Self::Ok => 200,
            Self::Created => 201,
            Self::Accepted => 202,
            Self::BadRequest => 400,
            Self::Unauthorized => 401,
            Self::Forbidden => 403,
            Self::NotFound => 404,
            Self::MethodNotAllowed => 405,
            Self::LengthRequired => 411,
            Self::PayloadTooLarge => 413,
            Self::UriTooLong => 414,
            Self::ExpectationFailed => 417,
            Self::HeadTooLarge => 431,
            Self::ServerError => 500,
            Self::NotImplemented => 501,
            Self::Unavailable => 503,
            Self::VersionNotSupported => 505,
            Self::InsufficientStorage => 507,
        }
    }

    pub const fn reason(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Created => "Created",
            Self::Accepted => "Accepted",
            Self::BadRequest => "Bad Request",
            Self::Unauthorized => "Unauthorized",
            Self::Forbidden => "Forbidden",
            Self::NotFound => "Not Found",
            Self::MethodNotAllowed => "Method Not Allowed",
            Self::LengthRequired => "Length Required",
            Self::PayloadTooLarge => "Content Too Large",
            Self::UriTooLong => "URI Too Long",
            Self::ExpectationFailed => "Expectation Failed",
            Self::HeadTooLarge => "Request Header Fields Too Large",
            Self::ServerError => "Internal Server Error",
            Self::NotImplemented => "Not Implemented",
            Self::Unavailable => "Service Unavailable",
            Self::VersionNotSupported => "HTTP Version Not Supported",
            Self::InsufficientStorage => "Insufficient Storage",
        }
    }
}

/// Sent with every answer. The page needs its own inline style and script
/// and may talk to this server; everything else is switched off, and the
/// link with its token is never passed on as a referrer.
const FIXED_HEADERS: &str = "Connection: close\r\n\
    Cache-Control: no-store\r\n\
    X-Content-Type-Options: nosniff\r\n\
    Referrer-Policy: no-referrer\r\n\
    Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; \
    script-src 'unsafe-inline'; connect-src 'self'; img-src data:; \
    base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n";

/// What a response head says about the body that follows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reply<'a> {
    pub status: Status,
    pub content_type: Option<&'a str>,
    pub content_length: u64,
    /// Set for a file download: the name the browser saves it under.
    pub download_name: Option<&'a str>,
}

impl<'a> Reply<'a> {
    /// A status and nothing else: no body, no detail.
    pub const fn empty(status: Status) -> Self {
        Self {
            status,
            content_type: None,
            content_length: 0,
            download_name: None,
        }
    }

    pub const fn with_body(content_type: &'a str, content_length: u64) -> Self {
        Self {
            status: Status::Ok,
            content_type: Some(content_type),
            content_length,
            download_name: None,
        }
    }

    /// The head as bytes, ending with the empty line.
    pub fn head(&self) -> Vec<u8> {
        let status = self.status;
        let mut head = format!("HTTP/1.1 {} {}\r\n", status.code(), status.reason());
        head.push_str(&format!("Content-Length: {}\r\n", self.content_length));
        if let Some(content_type) = self.content_type {
            head.push_str(&format!("Content-Type: {content_type}\r\n"));
        }
        if let Some(name) = self.download_name {
            // Old browsers read the plain name, current ones the encoded
            // one. Neither form can carry a quote or a line break.
            head.push_str(&format!(
                "Content-Disposition: attachment; filename=\"{}\"; filename*=UTF-8''{}\r\n",
                plain_name(name),
                percent::encode(name)
            ));
        }
        head.push_str(FIXED_HEADERS);
        head.push_str("\r\n");
        head.into_bytes()
    }
}

/// A file name reduced to characters that are safe inside a quoted header
/// value.
fn plain_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_' | '(' | ')') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(reply: &Reply<'_>) -> String {
        String::from_utf8(reply.head()).unwrap()
    }

    #[test]
    fn an_empty_reply_is_a_status_line_and_the_fixed_headers() {
        let head = text(&Reply::empty(Status::NotFound));
        assert!(head.starts_with("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n"));
        assert!(head.contains("\r\nConnection: close\r\n"));
        assert!(head.contains("\r\nCache-Control: no-store\r\n"));
        assert!(head.contains("\r\nX-Content-Type-Options: nosniff\r\n"));
        assert!(head.contains("\r\nReferrer-Policy: no-referrer\r\n"));
        assert!(head.contains("\r\nContent-Security-Policy: default-src 'none'; "));
        assert!(head.ends_with("\r\n\r\n"));
        assert!(!head.contains("\r\nContent-Type:"));
    }

    #[test]
    fn every_line_of_a_head_is_well_formed() {
        let reply = Reply {
            download_name: Some("x.bin"),
            ..Reply::with_body("application/octet-stream", 5)
        };
        let head = text(&reply);
        let lines: Vec<&str> = head.trim_end_matches("\r\n").split("\r\n").collect();
        assert_eq!(lines[0], "HTTP/1.1 200 OK");
        for line in &lines[1..] {
            let (name, value) = line.split_once(": ").unwrap();
            assert!(name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
            assert!(!value.is_empty() && value.bytes().all(|b| (0x20..0x7F).contains(&b)));
        }
    }

    #[test]
    fn a_download_names_its_file_in_both_forms() {
        let reply = Reply {
            download_name: Some("Foto été (2).jpg"),
            ..Reply::with_body("application/octet-stream", 1234)
        };
        let head = text(&reply);
        assert!(head.contains("Content-Length: 1234\r\n"));
        assert!(head.contains(
            "Content-Disposition: attachment; filename=\"Foto _t_ (2).jpg\"; \
             filename*=UTF-8''Foto%20%C3%A9t%C3%A9%20%282%29.jpg\r\n"
        ));
    }

    #[test]
    fn a_hostile_file_name_cannot_add_headers() {
        let reply = Reply {
            download_name: Some("a\"\r\nSet-Cookie: x=1\r\n\r\n<html>"),
            ..Reply::with_body("application/octet-stream", 0)
        };
        let head = text(&reply);
        assert!(!head.contains("\r\nSet-Cookie"));
        assert_eq!(head.matches("\r\n\r\n").count(), 1);
        assert!(head.ends_with("\r\n\r\n"));
    }

    #[test]
    fn statuses_carry_their_standard_codes() {
        assert_eq!(Status::Ok.code(), 200);
        assert_eq!(Status::Created.code(), 201);
        assert_eq!(Status::PayloadTooLarge.code(), 413);
        assert_eq!(Status::HeadTooLarge.code(), 431);
        assert_eq!(Status::InsufficientStorage.code(), 507);
        assert_eq!(Status::NotFound.reason(), "Not Found");
    }
}
