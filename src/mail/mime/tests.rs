use super::*;

fn of(text: &str) -> Found {
    read(text.replace('\n', "\r\n").as_bytes())
}

#[test]
fn a_bare_message_is_plain_text() {
    let found = of("Subject: x\n\nhallo\ndaar");
    assert_eq!(
        (found.plain.as_str(), found.html.as_str()),
        ("hallo\r\ndaar", "")
    );
}

#[test]
fn text_and_files_are_found_in_parts_inside_parts() {
    let found = of(
        "Content-Type: multipart/mixed;\n boundary=\"out;er\"\n\nvoorwoord\n\
        --out;er\nContent-Type: multipart/alternative; boundary=in\n\n\
        --in\nContent-Type: text/plain; charset=iso-8859-1\nContent-Transfer-Encoding: quoted-printable\n\ncaf=E9\n\
        --in\nContent-Type: text/html; charset=utf-8\nContent-Transfer-Encoding: base64\n\nPHA+Wm/Dqzwv\ncD4=\n\
        --in--\n\
        --out;er\nContent-Type: application/pdf; name=x.pdf\nContent-Disposition: attachment; filename*=utf-8''r%C3%A9sum%C3%A9.pdf\n\nJVBERi0=\n\
        --out;er\nContent-Type: image/png; name=logo.png\nContent-Disposition: inline\nContent-ID: <a>\n\nAAAA\n\
        --out;er\nContent-Type: text/plain\nContent-Disposition: attachment; filename=\"=?utf-8?q?lijst.txt?=\"\n\ngeheim\n\
        --out;er--\nnawoord",
    );
    assert_eq!(found.plain.trim_end(), "caf\u{e9}");
    assert_eq!(found.html, "<p>Zo\u{eb}</p>");
    assert_eq!(found.files, ["r\u{e9}sum\u{e9}.pdf", "lijst.txt"]);
}

#[test]
fn a_message_that_was_cut_off_is_read_as_far_as_it_goes() {
    let found = of("Content-Type: multipart/mixed; boundary=b\n\n--b\n\nhet begin van");
    assert_eq!(found.plain, "het begin van");
    assert_eq!(of("Content-Type: text/plain").plain, "");
    assert_eq!(read(b"").plain, "");
}

#[test]
fn parts_inside_parts_come_to_an_end() {
    let mut text = String::new();
    for depth in 0..200 {
        text += &format!("Content-Type: multipart/mixed; boundary=b{depth}\n\n--b{depth}\n");
    }
    assert_eq!(of(&text).plain, "");
    let many = format!(
        "Content-Type: multipart/mixed; boundary=b\n\n{}",
        "--b\nContent-Type: application/x; name=f\n\n".repeat(5_000)
    );
    assert_eq!(of(&many).files.len(), MAX_FILES);
}
