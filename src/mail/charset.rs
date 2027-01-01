//! The character sets mail is written in, by the names it uses for them.

use crate::platform::codepage;

/// What text goes by that does not say, or says something unknown: the
/// one of old Windows, which every byte has a place in.
const WESTERN: u32 = 1252;

/// Names and the code page Windows has them under.
const PAGES: [(&str, u32); 22] = [
    ("iso-8859-2", 28_592),
    ("iso-8859-5", 28_595),
    ("iso-8859-7", 28_597),
    ("iso-8859-9", 1254),
    ("iso-8859-15", 28_605),
    ("windows-1250", 1250),
    ("windows-1251", 1251),
    ("windows-1253", 1253),
    ("windows-1254", 1254),
    ("windows-1255", 1255),
    ("windows-1256", 1256),
    ("windows-1257", 1257),
    ("koi8-r", 20_866),
    ("koi8-u", 21_866),
    ("gb2312", 936),
    ("gbk", 936),
    ("gb18030", 54_936),
    ("big5", 950),
    ("shift_jis", 932),
    ("iso-2022-jp", 50_220),
    ("euc-jp", 20_932),
    ("euc-kr", 949),
];

/// The text in `bytes`. Text that is valid UTF-8 is read as that whatever
/// it calls itself, unless it names a set in which plain letters mean
/// something else.
pub(super) fn decode(name: &str, bytes: &[u8]) -> String {
    let name = name.trim().to_ascii_lowercase();
    let page = PAGES.iter().find(|(known, _)| *known == name);
    if let Some(text) = page.and_then(|(_, page)| codepage::decode(*page, bytes)) {
        return text;
    }
    if name == "utf-8" {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => codepage::decode(WESTERN, bytes)
            .unwrap_or_else(|| String::from_utf8_lossy(bytes).into_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_set_in_the_list_is_one_windows_has() {
        for (name, page) in PAGES {
            assert_eq!(
                codepage::decode(page, b"abc").as_deref(),
                Some("abc"),
                "{name}"
            );
        }
    }

    #[test]
    fn text_without_a_useful_name_is_still_read() {
        assert_eq!(decode("", b"Zo\xeb"), "Zo\u{eb}");
        assert_eq!(decode("us-ascii", "Zo\u{eb}".as_bytes()), "Zo\u{eb}");
        assert_eq!(decode("UTF-8", b"a\xff"), "a\u{fffd}");
        assert_eq!(decode("iso-8859-15", b"\xa4"), "\u{20ac}");
        assert_eq!(decode("ISO-8859-1", b"\xe9"), "\u{e9}");
    }
}
