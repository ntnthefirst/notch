//! The built program carries its icons, its version details and its
//! manifest, and the app finds its icons in them. Nothing here runs the
//! program: its file is opened as data.

// Clippy allows unwrap in test functions but cannot tell that the helpers
// in this file belong to them. A helper that fails should fail the test.
#![allow(clippy::unwrap_used)]

// The modules of the build script, so that their own tests run with the
// rest. The step that writes the object file is not called from here.
#[allow(dead_code)]
#[path = "../build/resources.rs"]
mod build;

use std::fs;
use std::path::{Path, PathBuf};

use notch::brand::{self, Taskbar, ids};
use notch::dev::logo::assets::{APP_SIZES, TRAY_SIZES};
use notch::platform::icon::Icon;
use notch::platform::module::Module;
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
};
use windows::core::PCWSTR;

use build::{KIND_ICON, KIND_ICON_GROUP, KIND_MANIFEST, KIND_VERSION, MANIFEST_ID, VERSION_ID};

/// The program as Cargo built it for this test run.
const PROGRAM: &str = env!("CARGO_BIN_EXE_notch");

/// Every icon of the program: its number, the file it was made from, and
/// the sizes it has to hold.
const ICONS: [(u16, &str, &[u32]); 3] = [
    (ids::APP_ICON, "notch.ico", &APP_SIZES),
    (ids::TRAY_LIGHT_ICON, "tray-light.ico", &TRAY_SIZES),
    (ids::TRAY_DARK_ICON, "tray-dark.ico", &TRAY_SIZES),
];

fn program() -> Module {
    Module::open_resources(Path::new(PROGRAM)).unwrap()
}

fn asset(file: &str) -> Vec<u8> {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/logo");
    fs::read(folder.join(file)).unwrap()
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

/// The side that the one byte of an icon directory stands for.
fn side(field: u8) -> u32 {
    if field == 0 { 256 } else { u32::from(field) }
}

/// What the list of an icon in a program says about each picture: its
/// side, its length in bytes and the number it is stored under.
fn listed(list: &[u8]) -> Vec<(u32, u32, u16)> {
    assert_eq!((u16_at(list, 0), u16_at(list, 2)), (0, 1));
    (0..usize::from(u16_at(list, 4)))
        .map(|index| 6 + index * 14)
        .map(|at| (side(list[at]), u32_at(list, at + 8), u16_at(list, at + 12)))
        .collect()
}

/// The pictures of an icon file, each with its side.
fn pictures(file: &[u8]) -> Vec<(u32, &[u8])> {
    (0..usize::from(u16_at(file, 4)))
        .map(|index| 6 + index * 16)
        .map(|at| {
            let length = u32_at(file, at + 8) as usize;
            let start = u32_at(file, at + 12) as usize;
            (side(file[at]), &file[start..start + length])
        })
        .collect()
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// The version details of the program, as Windows reads them from the
/// file.
fn version_block() -> Vec<u8> {
    let path = wide(PROGRAM);
    // SAFETY: `path` ends with a zero and outlives both calls, and the
    // buffer has the size that the first call asked for.
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(path.as_ptr()), None);
        assert_ne!(size, 0, "the program has no version details");
        let mut block = vec![0_u8; size as usize];
        GetFileVersionInfoW(PCWSTR(path.as_ptr()), 0, size, block.as_mut_ptr().cast()).unwrap();
        block
    }
}

/// Where in `block` the value named by `query` is, and how long it says
/// it is.
fn version_value(block: &[u8], query: &str) -> Option<(*const u8, usize)> {
    let query = wide(query);
    let mut value = std::ptr::null_mut();
    let mut length = 0_u32;
    // SAFETY: `block` was filled by GetFileVersionInfoW, `query` ends with
    // a zero, and the two out values are valid for the write.
    let found = unsafe {
        VerQueryValueW(
            block.as_ptr().cast(),
            PCWSTR(query.as_ptr()),
            &mut value,
            &mut length,
        )
    };
    found
        .as_bool()
        .then_some((value.cast::<u8>().cast_const(), length as usize))
}

/// One of the named texts of the version details.
fn version_text(block: &[u8], name: &str) -> Option<String> {
    let query = format!("\\StringFileInfo\\040904B0\\{name}");
    let (start, length) = version_value(block, &query)?;
    // SAFETY: the value lies inside `block` and is `length` UTF-16 units
    // long, so twice as many bytes.
    let bytes = unsafe { std::slice::from_raw_parts(start, length * 2) };
    let units: Vec<u16> = (0..length).map(|index| u16_at(bytes, index * 2)).collect();
    let text = String::from_utf16(&units).unwrap();
    Some(text.trim_end_matches('\0').to_owned())
}

#[test]
fn the_program_holds_every_size_of_every_icon() {
    let program = program();
    for (id, file, sizes) in ICONS {
        let list = program.resource(KIND_ICON_GROUP, id).unwrap();
        let sides: Vec<u32> = listed(list).iter().map(|(side, ..)| *side).collect();
        assert_eq!(sides, sizes, "{file}");
    }
}

#[test]
fn each_picture_in_the_program_is_the_one_in_the_committed_icon_file() {
    let program = program();
    for (id, file, _) in ICONS {
        let committed = asset(file);
        let list = listed(program.resource(KIND_ICON_GROUP, id).unwrap());
        let pictures = pictures(&committed);
        assert_eq!(list.len(), pictures.len(), "{file}");
        for ((side, length, number), (file_side, bytes)) in list.into_iter().zip(pictures) {
            assert_eq!(side, file_side, "{file}");
            assert_eq!(length as usize, bytes.len(), "{file} at {side}");
            let stored = program.resource(KIND_ICON, number).unwrap();
            assert!(stored == bytes, "{file} at {side} differs");
        }
    }
}

#[test]
fn the_app_icon_is_the_first_icon_of_the_program() {
    // Explorer shows the icon with the lowest number.
    let program = program();
    for lower in 0..ids::APP_ICON {
        assert!(program.resource(KIND_ICON_GROUP, lower).is_none());
    }
    assert!(program.resource(KIND_ICON_GROUP, ids::APP_ICON).is_some());
}

#[test]
fn windows_reads_the_version_details() {
    let block = version_block();
    let text = |name| version_text(&block, name);
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(text("ProductName").as_deref(), Some("Notch"));
    assert_eq!(text("FileDescription").as_deref(), Some("Notch"));
    assert_eq!(text("ProductVersion").as_deref(), Some(version));
    assert_eq!(text("FileVersion").as_deref(), Some(version));
    assert_eq!(
        text("Comments").as_deref(),
        Some(env!("CARGO_PKG_DESCRIPTION"))
    );
    assert_eq!(text("OriginalFilename").as_deref(), Some("notch.exe"));
    assert!(text("LegalCopyright").unwrap().starts_with("Copyright"));
    // No company is named anywhere.
    assert_eq!(text("CompanyName"), None);
}

#[test]
fn the_version_numbers_are_the_version_of_the_package() {
    let block = version_block();
    let (start, length) = version_value(&block, "\\").unwrap();
    assert_eq!(length, size_of::<VS_FIXEDFILEINFO>());
    // SAFETY: the value lies inside `block` and has the size of the
    // structure, which holds plain numbers only. It is read as a copy,
    // so it does not have to be aligned.
    let fixed = unsafe { start.cast::<VS_FIXEDFILEINFO>().read_unaligned() };
    let expected = build_numbers(env!("CARGO_PKG_VERSION"));
    let stated = [
        fixed.dwFileVersionMS >> 16,
        fixed.dwFileVersionMS & 0xffff,
        fixed.dwFileVersionLS >> 16,
        fixed.dwFileVersionLS & 0xffff,
    ];
    assert_eq!(fixed.dwSignature, 0xFEEF_04BD);
    assert_eq!(stated, expected);
    assert_eq!(fixed.dwProductVersionMS, fixed.dwFileVersionMS);
    assert_eq!(fixed.dwProductVersionLS, fixed.dwFileVersionLS);
}

/// The first numbers of a version text, with zeroes for the missing ones.
fn build_numbers(version: &str) -> [u32; 4] {
    let mut numbers = [0; 4];
    for (number, part) in numbers.iter_mut().zip(version.split(['.', '-', '+'])) {
        *number = part.parse().unwrap();
    }
    numbers
}

#[test]
fn the_version_resource_is_stored_under_the_number_windows_expects() {
    let program = program();
    assert!(program.resource(KIND_VERSION, VERSION_ID).is_some());
    assert!(program.resource(KIND_VERSION, VERSION_ID + 1).is_none());
}

#[test]
fn the_manifest_says_what_the_app_needs() {
    let program = program();
    let manifest = program.resource(KIND_MANIFEST, MANIFEST_ID).unwrap();
    let manifest = std::str::from_utf8(manifest).unwrap();
    for needed in [
        // Sharp on every display, also when it changes.
        ">PerMonitorV2, PerMonitor</dpiAwareness>",
        ">true/pm</dpiAware>",
        // Windows 10 and Windows 11.
        "<supportedOS Id=\"{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}\"/>",
        ">UTF-8</activeCodePage>",
        "name=\"Microsoft.Windows.Common-Controls\" version=\"6.0.0.0\"",
        "level=\"asInvoker\"",
        "uiAccess=\"false\"",
    ] {
        assert!(manifest.contains(needed), "missing: {needed}");
    }
    assert!(manifest.starts_with("<?xml"));
    assert!(manifest.trim_end().ends_with("</assembly>"));
}

#[test]
fn the_app_finds_its_icons_in_the_program() {
    let program = program();
    for dpi in [96, 120, 144, 192] {
        assert!(brand::class_icons(&program, dpi).is_ok(), "at {dpi}");
        for taskbar in [Taskbar::Light, Taskbar::Dark] {
            assert!(
                brand::tray_icon(&program, taskbar, dpi).is_ok(),
                "{taskbar:?} at {dpi}"
            );
        }
    }
    assert!(Icon::load(&program, 99, 16).is_err());
}

#[test]
fn only_the_program_gets_the_resources() {
    // This test is a program of the same package. The object file is
    // linked into the app alone, so nothing is found here.
    let this = Module::current().unwrap();
    assert!(this.resource(KIND_ICON_GROUP, ids::APP_ICON).is_none());
    assert!(this.resource(KIND_MANIFEST, MANIFEST_ID).is_none());
}
