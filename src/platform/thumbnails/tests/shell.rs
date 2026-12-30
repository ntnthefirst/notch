//! Thumbnails from the real shell, for small files made under the
//! build's own folder. Nothing is shown: the shell only hands back pixels.

use std::fs;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};

use super::PATIENCE;
use crate::platform::scratch::Scratch;
use crate::platform::thumbnails::{Found, Thumbnails};

/// Thumbnails from the real shell, and the way to wait for them.
struct FromShell {
    thumbnails: Thumbnails,
    woken: Receiver<()>,
}

impl FromShell {
    fn start() -> Self {
        let (wake, woken) = mpsc::channel();
        let thumbnails = Thumbnails::start(move || {
            let _ = wake.send(());
        });
        Self {
            thumbnails: thumbnails.unwrap(),
            woken,
        }
    }

    /// Asks for a thumbnail and waits until the shell has answered.
    fn wait_for(&mut self, path: &Path, edge: u32) -> Found {
        assert_eq!(self.thumbnails.get(path, edge), Found::Waiting);
        self.woken.recv_timeout(PATIENCE).unwrap();
        assert_eq!(self.thumbnails.take_finished(), 1);
        self.thumbnails.get(path, edge)
    }
}

/// The bytes of a picture file of one colour: 24 bits a pixel, rows
/// padded to four bytes, no compression.
fn bmp(width: u32, height: u32, bgr: [u8; 3]) -> Vec<u8> {
    const HEADERS: u32 = 14 + 40;
    let row = (width * 3).div_ceil(4) * 4;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"BM");
    bytes.extend_from_slice(&(HEADERS + row * height).to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(&HEADERS.to_le_bytes());
    bytes.extend_from_slice(&40_u32.to_le_bytes());
    bytes.extend_from_slice(&width.to_le_bytes());
    bytes.extend_from_slice(&height.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&24_u16.to_le_bytes());
    // No compression, and sizes and colour counts left for the reader
    // to work out.
    bytes.extend_from_slice(&[0; 24]);
    for _ in 0..height {
        let start = bytes.len();
        for _ in 0..width {
            bytes.extend_from_slice(&bgr);
        }
        bytes.resize(start + row as usize, 0);
    }
    bytes
}

#[test]
fn the_shell_makes_a_thumbnail_of_a_picture() {
    let folder = Scratch::new("thumbnail-picture");
    let path = folder.path().join("wide.bmp");
    fs::write(&path, bmp(64, 32, [30, 60, 200])).unwrap();

    let mut shell = FromShell::start();
    let Found::Ready(pixels) = shell.wait_for(&path, 48) else {
        panic!("the shell made no thumbnail");
    };
    // It fits the size asked for and keeps the shape of the picture.
    assert!(pixels.width() <= 48 && pixels.height() <= 48);
    assert_eq!(pixels.width(), pixels.height() * 2);
    // The middle of it has the colour of the picture, fully opaque.
    let middle = (pixels.height() / 2 * pixels.width() + pixels.width() / 2) as usize * 4;
    let [blue, green, red, alpha] = pixels.bytes()[middle..middle + 4] else {
        panic!("a pixel is four bytes");
    };
    assert_eq!(alpha, 255);
    assert!(blue.abs_diff(30) < 12 && green.abs_diff(60) < 12 && red.abs_diff(200) < 12);
    assert_eq!(shell.thumbnails.kept_bytes(), pixels.bytes().len());
}

#[test]
fn the_shell_gives_a_file_without_a_picture_the_icon_of_its_kind() {
    let folder = Scratch::new("thumbnail-text");
    let path = folder.path().join("note.txt");
    fs::write(&path, "nothing to see").unwrap();

    let mut shell = FromShell::start();
    let Found::Ready(pixels) = shell.wait_for(&path, 32) else {
        panic!("the shell gave no icon");
    };
    assert!(pixels.width() <= 32 && pixels.height() <= 32);
    let visible = |pixel: &[u8]| pixel[3] != 0;
    assert!(pixels.bytes().chunks_exact(4).any(visible));
}

#[test]
fn the_shell_has_nothing_for_a_file_that_is_not_there() {
    let folder = Scratch::new("thumbnail-missing");
    let path = folder.path().join("gone.png");
    let mut shell = FromShell::start();
    assert_eq!(shell.wait_for(&path, 32), Found::Failed);
}
