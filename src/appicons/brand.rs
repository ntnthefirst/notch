//! Which apps get the mark of their maker on their tile, and how Windows
//! names those apps.
//!
//! A mark is here only when its owner lets it be shown this way: in one
//! colour, unaltered, to say which app something comes from.
//! `THIRD_PARTY.md` holds the source and the terms of every mark, and the
//! apps that were looked at and left out. An app without a mark gets its
//! own icon.
//!
//! Windows names an app in three ways, and a tile may know any of them:
//! - the program: the file name of its executable;
//! - the app user model id: what the Start menu, notifications and media
//!   sessions carry. For a packaged app it is the family name of the
//!   package, `!`, and the id of the app inside the package;
//! - the package family name, for packaged apps.
//!
//! All of them are compared without regard to case.

use super::AppIdentity;
use super::glyph::{self, Glyph};
use crate::smart::app;

/// Splits the app user model id of a packaged app into the family name of
/// its package and the id of the app inside it.
const PACKAGED: char = '!';

/// The mark of one maker and the names of its apps.
#[derive(Debug)]
pub struct Brand {
    pub glyph: &'static Glyph,
    /// File names of programs, lower case, without `.exe`.
    pub programs: &'static [&'static str],
    /// App user model ids of apps that are not packaged, lower case.
    pub app_ids: &'static [&'static str],
    /// Package family names, lower case.
    pub families: &'static [&'static str],
}

/// Every mark the app shows.
pub static BRANDS: [Brand; 1] = [Brand {
    glyph: &glyph::GITHUB,
    // GitHub Desktop 3, installed for one user: the name of its program,
    // and its id as the Start menu lists it. Both seen on Windows 11.
    // GitHub Desktop does not come as a package.
    programs: &["githubdesktop"],
    app_ids: &["com.squirrel.githubdesktop.githubdesktop"],
    families: &[],
}];

/// The mark for an app, when it has one.
pub fn find(app: &AppIdentity) -> Option<&'static Glyph> {
    find_in(&BRANDS, app).map(|brand| brand.glyph)
}

/// The row of `brands` that names `app`.
pub fn find_in<'a>(brands: &'a [Brand], app: &AppIdentity) -> Option<&'a Brand> {
    match app {
        AppIdentity::Program(path) => by_program(brands, path),
        // What a shortcut opens is not known from its name.
        AppIdentity::Shortcut(_) => None,
        AppIdentity::AppId(id) => by_app_id(brands, id),
        AppIdentity::Family(family) => by_family(brands, family),
    }
}

fn by_program<'a>(brands: &'a [Brand], path: &str) -> Option<&'a Brand> {
    let key = app::key(path)?;
    brands
        .iter()
        .find(|brand| brand.programs.contains(&key.as_str()))
}

fn by_family<'a>(brands: &'a [Brand], family: &str) -> Option<&'a Brand> {
    let family = family.trim().to_lowercase();
    brands
        .iter()
        .find(|brand| brand.families.contains(&family.as_str()))
}

fn by_app_id<'a>(brands: &'a [Brand], id: &str) -> Option<&'a Brand> {
    let id = id.trim().to_lowercase();
    if let Some((family, _)) = id.split_once(PACKAGED) {
        return by_family(brands, family);
    }
    brands
        .iter()
        .find(|brand| brand.app_ids.contains(&id.as_str()))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// A table with every kind of name, to try the matching with: one app
    /// that comes as a program and as a package, one with an id of its
    /// own. Which mark a row carries does not matter here.
    static SAMPLE: [Brand; 2] = [
        Brand {
            glyph: &glyph::GITHUB,
            programs: &["player"],
            app_ids: &[],
            families: &["maker.player_abc123def4567"],
        },
        Brand {
            glyph: &glyph::GITHUB,
            programs: &["desk", "desk-helper"],
            app_ids: &["com.maker.desk"],
            families: &[],
        },
    ];

    /// The first program of the row that names `app`.
    fn row(app: AppIdentity) -> Option<&'static str> {
        find_in(&SAMPLE, &app).map(|brand| brand.programs[0])
    }

    fn program(path: &str) -> Option<&'static str> {
        row(AppIdentity::Program(path.to_owned()))
    }

    fn app_id(id: &str) -> Option<&'static str> {
        row(AppIdentity::AppId(id.to_owned()))
    }

    fn family(name: &str) -> Option<&'static str> {
        row(AppIdentity::Family(name.to_owned()))
    }

    #[test]
    fn programs_match_whatever_their_case_folder_or_ending() {
        for path in [
            "Player.exe",
            "player.exe",
            "PLAYER.EXE",
            "player",
            "  Player.exe ",
            r"C:\Users\someone\AppData\Roaming\Player\Player.exe",
            "C:/Program Files/WindowsApps/Maker.Player/player.EXE",
        ] {
            assert_eq!(program(path), Some("player"), "{path:?}");
        }
        assert_eq!(program("Desk.exe"), Some("desk"));
        assert_eq!(program("desk-helper.exe"), Some("desk"));
    }

    #[test]
    fn an_unknown_program_has_no_mark() {
        for path in [
            "",
            "   ",
            ".exe",
            "notepad.exe",
            "player-helper.exe",
            "myplayer.exe",
            "player.exe.bak",
            "player.com",
            r"C:\Player\launcher.exe",
            "two\nlines.exe",
        ] {
            assert_eq!(program(path), None, "{path:?}");
        }
    }

    #[test]
    fn packaged_apps_match_by_the_family_in_their_id() {
        assert_eq!(app_id("Maker.Player_abc123def4567!App"), Some("player"));
        assert_eq!(app_id("maker.player_ABC123DEF4567!other"), Some("player"));
        assert_eq!(family("Maker.Player_abc123def4567"), Some("player"));
        assert_eq!(family(" maker.player_abc123def4567 "), Some("player"));
        // Another publisher's package with a like name is another app.
        assert_eq!(app_id("Maker.Player_0000000000000!App"), None);
        assert_eq!(family("Maker.Player"), None);
        assert_eq!(family(""), None);
        // The id of an app that is not packaged is no family.
        assert_eq!(family("com.maker.desk"), None);
    }

    #[test]
    fn apps_without_a_package_match_by_their_whole_id() {
        assert_eq!(app_id("com.maker.Desk"), Some("desk"));
        assert_eq!(app_id("COM.MAKER.DESK"), Some("desk"));
        assert_eq!(app_id("com.maker"), None);
        assert_eq!(app_id("com.maker.desk.other"), None);
        assert_eq!(app_id("Microsoft.Windows.Explorer"), None);
        assert_eq!(app_id(""), None);
    }

    #[test]
    fn an_id_is_not_matched_as_the_name_of_a_program() {
        assert_eq!(app_id("Player.exe"), None);
        assert_eq!(app_id("Player"), None);
        assert_eq!(
            app_id(r"{6D809377-6AF0-444B-8957-A3773F02200E}\x\Player.exe"),
            None
        );
    }

    #[test]
    fn a_shortcut_never_gets_a_mark() {
        let shortcut = AppIdentity::Shortcut(r"C:\Start Menu\Player.lnk".to_owned());
        assert!(find_in(&SAMPLE, &shortcut).is_none());
    }

    #[test]
    fn github_desktop_gets_the_mark_of_github() {
        let named = |app: &AppIdentity| find(app).map(|glyph| glyph.name);
        for app in [
            AppIdentity::Program("GitHubDesktop.exe".to_owned()),
            AppIdentity::Program(r"C:\Apps\GitHubDesktop\GITHUBDESKTOP.EXE".to_owned()),
            AppIdentity::AppId("com.squirrel.GitHubDesktop.GitHubDesktop".to_owned()),
            AppIdentity::AppId(" COM.SQUIRREL.GITHUBDESKTOP.GITHUBDESKTOP ".to_owned()),
        ] {
            assert_eq!(named(&app), Some("github"), "{app:?}");
        }
        for app in [
            AppIdentity::Program("git.exe".to_owned()),
            AppIdentity::Program("github.exe".to_owned()),
            AppIdentity::AppId("com.squirrel.GitHubDesktop".to_owned()),
            AppIdentity::Family("GitHubDesktop".to_owned()),
            AppIdentity::Program("Spotify.exe".to_owned()),
            AppIdentity::AppId("Chrome".to_owned()),
        ] {
            assert_eq!(named(&app), None, "{app:?}");
        }
    }

    #[test]
    fn every_name_in_the_table_is_written_the_way_it_is_compared() {
        for brand in &BRANDS {
            let names = brand
                .programs
                .iter()
                .chain(brand.app_ids)
                .chain(brand.families);
            for name in names {
                assert_eq!(*name, name.trim().to_lowercase(), "{name}");
                assert!(!name.is_empty() && !name.ends_with(".exe"), "{name}");
            }
            assert!(!brand.programs.is_empty() || !brand.app_ids.is_empty());
        }
    }

    #[test]
    fn every_name_leads_to_one_brand_only() {
        let mut seen = HashSet::new();
        for brand in &BRANDS {
            let names = brand
                .programs
                .iter()
                .chain(brand.app_ids)
                .chain(brand.families);
            for name in names {
                assert!(seen.insert(*name), "{name} is there twice");
            }
        }
    }

    #[test]
    fn every_mark_in_the_table_is_a_glyph_the_build_made() {
        for brand in &BRANDS {
            assert!(
                glyph::ALL
                    .iter()
                    .any(|glyph| std::ptr::eq(*glyph, brand.glyph))
            );
        }
    }
}
