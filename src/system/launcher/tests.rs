use super::*;
use crate::strings::Lang;
use crate::theme::notifications::APP_ID_MAX_CHARS;

fn app(name: &str) -> App {
    App {
        name: name.to_owned(),
        id: format!("id:{name}"),
    }
}

fn catalog_of(names: &[&str]) -> Catalog {
    Catalog::new(names.iter().map(|name| app(name)))
}

/// A catalog like a real Start menu, small enough to read.
fn start_menu() -> Catalog {
    catalog_of(&[
        "Calculator",
        "Camera",
        "Command Prompt",
        "Discord",
        "Excel",
        "File Explorer",
        "Microsoft Edge",
        "Notepad",
        "Photos",
        "Spotify",
        "Visual Studio Code",
        "Word",
        "WordPad",
    ])
}

fn never(_: &str) -> u32 {
    0
}

/// The names a search shows, in order.
fn shown<'a>(catalog: &'a Catalog, typed: &str, launches: impl Fn(&str) -> u32) -> Vec<&'a str> {
    catalog
        .search(typed, launches)
        .iter()
        .map(|hit| hit.app.name.as_str())
        .collect()
}

/// Counts for a few apps, by name.
fn started(counts: &'static [(&'static str, u32)]) -> impl Fn(&str) -> u32 {
    |id| {
        counts
            .iter()
            .find(|(name, _)| id == format!("id:{name}"))
            .map_or(0, |(_, count)| *count)
    }
}

#[test]
fn the_catalog_is_ordered_by_name_whatever_the_case() {
    let catalog = catalog_of(&["word", "Excel", "calculator", "Access", "excel"]);
    let names: Vec<&str> = catalog.apps().iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Access", "calculator", "Excel", "excel", "word"]);
    assert_eq!(catalog.len(), 5);
    assert!(!catalog.is_empty());
}

#[test]
fn entries_that_cannot_be_shown_or_opened_are_left_out() {
    let listed = [
        App {
            name: "  Notepad  ".to_owned(),
            id: "notepad".to_owned(),
        },
        App {
            name: "   ".to_owned(),
            id: "blank".to_owned(),
        },
        App {
            name: "No id".to_owned(),
            id: String::new(),
        },
        App {
            name: "Two\nlines".to_owned(),
            id: "lines".to_owned(),
        },
        App {
            name: "Cut short".to_owned(),
            id: "cut\0short".to_owned(),
        },
        App {
            name: "x".repeat(LAUNCHER_NAME_MAX_BYTES + 1),
            id: "long name".to_owned(),
        },
        App {
            name: "Long id".to_owned(),
            id: "x".repeat(APP_ID_MAX_CHARS + 1),
        },
        App {
            name: "Climbs out".to_owned(),
            id: r"..\..\Windows\System32\cmd.exe".to_owned(),
        },
    ];
    let catalog = Catalog::new(listed);
    assert_eq!(
        catalog.apps(),
        [App {
            name: "Notepad".to_owned(),
            id: "notepad".to_owned(),
        }]
    );
}

#[test]
fn names_and_ids_of_the_longest_allowed_size_are_kept() {
    let listed = [App {
        name: "n".repeat(LAUNCHER_NAME_MAX_BYTES),
        id: "i".repeat(APP_ID_MAX_CHARS),
    }];
    assert_eq!(Catalog::new(listed).len(), 1);
}

#[test]
fn ids_of_packaged_apps_and_of_plain_programs_are_both_kept() {
    let listed = [
        App {
            name: "Calculator".to_owned(),
            id: "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".to_owned(),
        },
        App {
            name: "Some App".to_owned(),
            id: r"{6D809377-6AF0-444B-8957-A3773F02200E}\Some App\app.exe".to_owned(),
        },
    ];
    assert_eq!(Catalog::new(listed.clone()).apps(), listed);
}

#[test]
fn an_app_that_is_listed_twice_is_kept_once() {
    let twice = [
        App {
            name: "Mail".to_owned(),
            id: "mail".to_owned(),
        },
        App {
            name: "Mail (copy)".to_owned(),
            id: "mail".to_owned(),
        },
        // Two apps may share a name, as long as they are different apps.
        App {
            name: "Mail".to_owned(),
            id: "other-mail".to_owned(),
        },
    ];
    let catalog = Catalog::new(twice);
    let ids: Vec<&str> = catalog.apps().iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["mail", "other-mail"]);
}

#[test]
fn an_empty_catalog_finds_nothing() {
    let empty = Catalog::default();
    assert!(empty.is_empty());
    assert!(empty.search("", never).is_empty());
    assert!(empty.search("word", never).is_empty());
}

#[test]
fn the_start_of_a_name_comes_before_the_start_of_a_later_word() {
    let catalog = start_menu();
    // "Calculator", "Camera" and "Command Prompt" start with a c and
    // "Visual Studio Code" has a word that does. The others only hold one.
    assert_eq!(
        shown(&catalog, "c", never),
        [
            "Calculator",
            "Camera",
            "Command Prompt",
            "Visual Studio Code",
            "Discord",
            "Excel",
            "Microsoft Edge",
        ]
    );
    assert_eq!(
        shown(&catalog, "co", never),
        ["Command Prompt", "Visual Studio Code", "Discord"]
    );
}

#[test]
fn a_word_inside_another_comes_last() {
    let catalog = start_menu();
    assert_eq!(
        shown(&catalog, "ord", never),
        ["Discord", "Word", "WordPad"]
    );
    assert_eq!(
        shown(&catalog, "e", never),
        [
            "Excel",
            "File Explorer",
            "Microsoft Edge",
            "Camera",
            "Notepad",
            "Visual Studio Code",
        ]
    );
}

#[test]
fn apps_that_were_started_more_often_come_first() {
    let catalog = start_menu();
    let launches = started(&[("Visual Studio Code", 40), ("Camera", 3)]);
    // A much used app beats a better place of the letters, as long as
    // the letters start a word in both.
    assert_eq!(
        shown(&catalog, "c", &launches),
        [
            "Visual Studio Code",
            "Camera",
            "Calculator",
            "Command Prompt",
            "Discord",
            "Excel",
            "Microsoft Edge",
        ]
    );
}

#[test]
fn being_started_often_does_not_lift_a_match_inside_a_word() {
    let catalog = start_menu();
    let launches = started(&[("Discord", 500)]);
    assert_eq!(
        shown(&catalog, "co", &launches),
        ["Command Prompt", "Visual Studio Code", "Discord"]
    );
    // Among the names that hold the letters inside a word it does count.
    let launches = started(&[("WordPad", 2)]);
    assert_eq!(
        shown(&catalog, "ord", &launches),
        ["WordPad", "Discord", "Word"]
    );
}

#[test]
fn equal_counts_fall_back_on_the_place_and_then_on_the_name() {
    let catalog = start_menu();
    let launches = started(&[
        ("Visual Studio Code", 5),
        ("Command Prompt", 5),
        ("Camera", 5),
    ]);
    assert_eq!(
        shown(&catalog, "c", &launches),
        [
            "Camera",
            "Command Prompt",
            "Visual Studio Code",
            "Calculator",
            "Discord",
            "Excel",
            "Microsoft Edge",
        ]
    );
}

#[test]
fn nothing_typed_shows_the_most_used_apps_and_then_the_alphabet() {
    let catalog = start_menu();
    let launches = started(&[("Spotify", 9), ("Word", 12), ("Notepad", 1)]);
    let all = shown(&catalog, "", &launches);
    assert_eq!(all.len(), LAUNCHER_RESULTS_MAX);
    assert_eq!(
        all[..5],
        ["Word", "Spotify", "Notepad", "Calculator", "Camera"]
    );
    assert_eq!(shown(&catalog, "   ", &launches), all);
    assert!(
        catalog
            .search("", never)
            .iter()
            .all(|hit| hit.ranges.is_empty())
    );
}

#[test]
fn a_search_never_shows_more_than_there_is_room_for() {
    let names: Vec<String> = (0..50).map(|n| format!("App {n:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let catalog = catalog_of(&names);
    let found = shown(&catalog, "app", never);
    assert_eq!(found.len(), LAUNCHER_RESULTS_MAX);
    assert_eq!(found[0], "App 00");
    // The best of all are kept, not the first that were met.
    let launches = started(&[("App 49", 1)]);
    assert_eq!(shown(&catalog, "app", &launches)[0], "App 49");
}

#[test]
fn every_typed_word_must_be_in_the_name() {
    let catalog = start_menu();
    assert_eq!(shown(&catalog, "vis code", never), ["Visual Studio Code"]);
    assert_eq!(shown(&catalog, "code vis", never), ["Visual Studio Code"]);
    assert_eq!(shown(&catalog, "micro edge", never), ["Microsoft Edge"]);
    assert!(shown(&catalog, "vis word", never).is_empty());
    assert!(shown(&catalog, "zzz", never).is_empty());
}

#[test]
fn case_and_diacritics_do_not_count() {
    let catalog = catalog_of(&["Caf\u{e9} Manager", "\u{c9}diteur", "Paint"]);
    assert_eq!(shown(&catalog, "CAFE", never), ["Caf\u{e9} Manager"]);
    assert_eq!(shown(&catalog, "\u{e9}dit", never), ["\u{c9}diteur"]);
    assert_eq!(shown(&catalog, "edit", never), ["\u{c9}diteur"]);
    assert_eq!(shown(&catalog, "pAiNt", never), ["Paint"]);
}

#[test]
fn the_found_letters_are_marked_in_the_name() {
    let catalog = start_menu();
    let hits = catalog.search("stu co", never);
    assert_eq!(hits.len(), 1);
    let name = hits[0].app.name.as_str();
    let marked: Vec<&str> = hits[0].ranges.iter().map(|r| &name[r.clone()]).collect();
    assert_eq!(marked, ["Stu", "Co"]);

    let accented = catalog_of(&["Caf\u{e9} Manager"]);
    let hits = accented.search("cafe", never);
    let name = hits[0].app.name.as_str();
    assert_eq!(&name[hits[0].ranges[0].clone()], "Caf\u{e9}");
}

#[test]
fn a_hit_carries_the_id_to_start_the_app_with() {
    let catalog = start_menu();
    let hits = catalog.search("spot", never);
    assert_eq!(hits[0].app.id, "id:Spotify");
}

#[test]
fn every_launcher_sentence_exists() {
    for text in [HINT, NOTHING_FOUND, LIST_FAILED] {
        for lang in Lang::ALL {
            assert!(!text.get(lang).is_empty());
        }
    }
}
