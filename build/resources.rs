//! Puts the icons, the version details and the manifest into the program
//! file, without a resource compiler.
//!
//! Windows looks for these in a section of the program file named
//! `.rsrc`. This step writes that section as an object file and hands it
//! to the linker for the binary only, so tests and the library stay as
//! they are. The GNU linker takes a single `.rsrc` section as it is and
//! points the program's resource table at it.

#[path = "resources/coff.rs"]
mod coff;
#[path = "resources/icon.rs"]
mod icon;
#[path = "../src/brand/ids.rs"]
mod ids;
#[path = "resources/manifest.rs"]
mod manifest;
#[path = "resources/tree.rs"]
mod tree;
#[path = "resources/version.rs"]
mod version;

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tree::Resource;

/// The kinds of resource, by the numbers Windows gives them.
pub const KIND_ICON: u16 = 3;
pub const KIND_ICON_GROUP: u16 = 14;
pub const KIND_VERSION: u16 = 16;
pub const KIND_MANIFEST: u16 = 24;

/// The number Windows looks under for the manifest of a program.
pub const MANIFEST_ID: u16 = 1;
pub const VERSION_ID: u16 = 1;

/// The name of the app as people see it.
const PRODUCT: &str = "Notch";

/// The files and folders this step reads, from the root of the project.
const SOURCES: [&str; 6] = [
    "build.rs",
    "build",
    "assets/logo",
    "src/brand/ids.rs",
    "LICENSE",
    "Cargo.toml",
];

/// What the resources are made from.
pub struct Inputs<'a> {
    /// The name of the program file, without its ending.
    pub name: &'a str,
    pub version: &'a str,
    pub description: &'a str,
    pub copyright: &'a str,
    /// The icon files with the numbers they are stored under.
    pub icons: &'a [(u16, &'a [u8])],
}

/// Writes the object file and tells Cargo to link it into the binary.
pub fn embed() -> io::Result<()> {
    let root = PathBuf::from(variable("CARGO_MANIFEST_DIR")?);
    for source in SOURCES {
        println!("cargo:rerun-if-changed={}", root.join(source).display());
    }
    let target = (
        variable("CARGO_CFG_TARGET_OS")?,
        variable("CARGO_CFG_TARGET_ARCH")?,
    );
    if target != ("windows".to_owned(), "x86_64".to_owned()) {
        return Err(invalid("the resources are written for 64-bit Windows only"));
    }
    let logo = root.join("assets").join("logo");
    let icons = [
        (ids::APP_ICON, fs::read(logo.join("notch.ico"))?),
        (ids::TRAY_LIGHT_ICON, fs::read(logo.join("tray-light.ico"))?),
        (ids::TRAY_DARK_ICON, fs::read(logo.join("tray-dark.ico"))?),
    ];
    let icons: Vec<(u16, &[u8])> = icons.iter().map(|(id, file)| (*id, &file[..])).collect();
    let license = fs::read_to_string(root.join("LICENSE"))?;
    let inputs = Inputs {
        name: &variable("CARGO_PKG_NAME")?,
        version: &variable("CARGO_PKG_VERSION")?,
        description: &variable("CARGO_PKG_DESCRIPTION")?,
        copyright: copyright(&license).ok_or_else(|| invalid("LICENSE names no copyright"))?,
        icons: &icons,
    };
    let object = Path::new(&variable("OUT_DIR")?).join("resources.o");
    fs::write(&object, self::object(&inputs)?)?;
    println!("cargo:rustc-link-arg-bins={}", object.display());
    Ok(())
}

/// The object file that holds every resource of the program.
pub fn object(inputs: &Inputs<'_>) -> io::Result<Vec<u8>> {
    let section = tree::section(&resources(inputs)?);
    coff::object(&section).ok_or_else(|| invalid("the resources do not fit in an object file"))
}

/// Every resource of the program.
pub fn resources(inputs: &Inputs<'_>) -> io::Result<Vec<Resource>> {
    let numbers = version::numbers(inputs.version)
        .ok_or_else(|| invalid("the version in Cargo.toml is not made of numbers"))?;
    let file_name = format!("{}.exe", inputs.name);
    let texts = [
        ("ProductName", PRODUCT),
        // Task Manager and the tray settings show this as the name of the
        // app, so it is the name and not a sentence about it.
        ("FileDescription", PRODUCT),
        ("Comments", inputs.description),
        ("FileVersion", inputs.version),
        ("ProductVersion", inputs.version),
        ("InternalName", inputs.name),
        ("OriginalFilename", &file_name),
        ("LegalCopyright", inputs.copyright),
    ];
    let mut resources = vec![
        resource(KIND_VERSION, VERSION_ID, version::resource(numbers, &texts)),
        resource(
            KIND_MANIFEST,
            MANIFEST_ID,
            manifest::text(PRODUCT, numbers).into_bytes(),
        ),
    ];
    // Pictures are numbered from one, through all icons.
    let mut next = 1;
    for (id, file) in inputs.icons {
        let pictures = icon::pictures(file).ok_or_else(|| invalid("an icon file is damaged"))?;
        resources.push(resource(KIND_ICON_GROUP, *id, icon::group(&pictures, next)));
        for picture in pictures {
            resources.push(resource(KIND_ICON, next, picture.data.to_vec()));
            next += 1;
        }
    }
    Ok(resources)
}

fn resource(kind: u16, id: u16, data: Vec<u8>) -> Resource {
    Resource { kind, id, data }
}

/// The line of a licence text that names the owner of the copyright.
pub fn copyright(license: &str) -> Option<&str> {
    license
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("Copyright"))
}

/// A variable that Cargo sets for build scripts.
fn variable(name: &str) -> io::Result<String> {
    env::var(name).map_err(|_| invalid(&format!("{name} is not set")))
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An icon file with one picture of 16 pixels that holds `data`.
    fn icon_file(data: &[u8]) -> Vec<u8> {
        let mut file = vec![0, 0, 1, 0, 1, 0, 16, 16, 0, 0, 1, 0, 32, 0];
        file.extend((data.len() as u32).to_le_bytes());
        file.extend(22_u32.to_le_bytes());
        file.extend(data);
        file
    }

    fn inputs<'a>(icons: &'a [(u16, &'a [u8])]) -> Inputs<'a> {
        Inputs {
            name: "notch",
            version: "0.1.0",
            description: "A panel",
            copyright: "Copyright (c) someone",
            icons,
        }
    }

    #[test]
    fn pictures_are_numbered_through_all_icons() {
        let (first, second) = (icon_file(b"one"), icon_file(b"two"));
        let icons = [(1, &first[..]), (2, &second[..])];
        let resources = resources(&inputs(&icons)).unwrap();
        let find = |kind, id| {
            let found = resources.iter().find(|r| r.kind == kind && r.id == id);
            found.map(|resource| &resource.data[..])
        };
        assert_eq!(find(KIND_ICON, 1), Some(&b"one"[..]));
        assert_eq!(find(KIND_ICON, 2), Some(&b"two"[..]));
        assert_eq!(find(KIND_ICON, 3), None);
        // The last two bytes of a list with one picture are its number.
        assert!(find(KIND_ICON_GROUP, 1).unwrap().ends_with(&[1, 0]));
        assert!(find(KIND_ICON_GROUP, 2).unwrap().ends_with(&[2, 0]));
        assert!(find(KIND_VERSION, VERSION_ID).is_some());
        assert!(find(KIND_MANIFEST, MANIFEST_ID).is_some());
    }

    #[test]
    fn what_cannot_be_embedded_is_reported() {
        let damaged = [(1, &b"not an icon"[..])];
        assert!(resources(&inputs(&damaged)).is_err());
        let mut odd = inputs(&[]);
        odd.version = "one.two";
        assert!(resources(&odd).is_err());
    }

    #[test]
    fn the_copyright_line_is_taken_from_the_licence() {
        let license = "MIT License\n\n  Copyright (c) 2026 someone  \n\nPermission is";
        assert_eq!(copyright(license), Some("Copyright (c) 2026 someone"));
        assert_eq!(copyright("no such line"), None);
    }
}
