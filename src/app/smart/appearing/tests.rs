use super::*;
use crate::theme::smart::{DOWNLOAD_OFFER_MS, QUESTION_NOTICE_MS};

const FOCUS: Situation = Situation {
    focus_running: true,
    full_screen: false,
    screen_sharing: false,
};
const FULL_SCREEN: Situation = Situation {
    focus_running: false,
    full_screen: true,
    screen_sharing: false,
};

fn question(id: u64, tool: Tool) -> QuestionView {
    QuestionView {
        id,
        tool: Some(tool),
        project: String::new(),
        text: "Doorgaan?".to_owned(),
        options: Vec::new(),
        asked_ms: 0,
        remaining_ms: 60_000,
    }
}

fn at(now_ms: u64) -> Facts<'static> {
    Facts {
        now_ms,
        situation: Situation::default(),
        questions: &[],
        nudged: false,
        open: false,
        reads_questions: false,
        taken: false,
    }
}

/// What the app does every time something happens.
fn step(smart: &mut Appearing, facts: &Facts<'_>) {
    smart.leave(facts);
    smart.come(facts);
}

fn download(name: &str, at_ms: u64) -> Arrived {
    Arrived::new(PathBuf::from(name), true, at_ms)
}

fn is_question(smart: &Appearing, id: u64) -> bool {
    matches!(smart.showing(), Some(About::Question { id: shown, .. }) if *shown == id)
}

#[test]
fn what_waits_comes_one_after_the_other_and_leaves_by_itself() {
    let mut smart = Appearing::default();
    let question = question(1, Tool::Codex);
    let questions = [&question];
    let asked = |now_ms| Facts {
        questions: &questions,
        ..at(now_ms)
    };
    smart.downloaded(download("a.pdf", 0));
    step(&mut smart, &asked(0));
    assert!(is_question(&smart, 1));
    assert!(smart.came_by_itself());
    assert_eq!(smart.due(), Some(QUESTION_NOTICE_MS));

    step(&mut smart, &asked(QUESTION_NOTICE_MS));
    assert!(matches!(smart.showing(), Some(About::Download(_))));
    // The question still waits on its page, and is not said again.
    step(&mut smart, &asked(QUESTION_NOTICE_MS + DOWNLOAD_OFFER_MS));
    assert_eq!(smart.showing(), None);
    assert_eq!(smart.due(), None);
}

#[test]
fn an_answered_question_leaves_and_what_was_read_is_not_said() {
    let mut smart = Appearing::default();
    let (first, second) = (question(1, Tool::Codex), question(2, Tool::ClaudeCode));
    let questions = [&first, &second];
    let mut facts = Facts {
        questions: &questions,
        ..at(0)
    };
    step(&mut smart, &facts);
    assert!(is_question(&smart, 1));
    facts.questions = &questions[1..];
    step(&mut smart, &facts);
    assert!(is_question(&smart, 2));

    let mut smart = Appearing::default();
    let read = Facts {
        open: true,
        reads_questions: true,
        ..facts
    };
    step(&mut smart, &read);
    step(&mut smart, &facts);
    assert_eq!(smart.showing(), None);
}

#[test]
fn questions_of_one_tool_are_said_once() {
    let mut smart = Appearing::default();
    let (first, second) = (question(1, Tool::Codex), question(2, Tool::Codex));
    let questions = [&first, &second];
    let facts = |now_ms| Facts {
        questions: &questions,
        ..at(now_ms)
    };
    step(&mut smart, &facts(0));
    step(&mut smart, &facts(QUESTION_NOTICE_MS));
    assert_eq!(smart.showing(), None);
}

#[test]
fn focus_holds_back_all_but_the_nudge() {
    let mut smart = Appearing::default();
    let question = question(1, Tool::Codex);
    let questions = [&question];
    let mut facts = Facts {
        situation: FOCUS,
        questions: &questions,
        nudged: true,
        ..at(0)
    };
    smart.nudge("spotify".to_owned());
    step(&mut smart, &facts);
    assert_eq!(smart.showing(), Some(&About::Nudge));
    // The user left that app.
    facts.nudged = false;
    step(&mut smart, &facts);
    assert_eq!(smart.showing(), None);
    facts.situation = Situation::default();
    step(&mut smart, &facts);
    assert!(is_question(&smart, 1));
}

#[test]
fn full_screen_takes_everything_away_and_an_old_download_is_no_news() {
    let mut smart = Appearing::default();
    let full = |now_ms| Facts {
        situation: FULL_SCREEN,
        nudged: true,
        ..at(now_ms)
    };
    smart.downloaded(download("a.pdf", 0));
    step(&mut smart, &at(0));
    assert!(smart.showing().is_some());
    step(&mut smart, &full(1));
    assert_eq!(smart.showing(), None);
    smart.nudge("spotify".to_owned());
    smart.downloaded(download("b.pdf", 1));
    step(&mut smart, &full(2));
    assert_eq!(smart.showing(), None);
    let later = 2 + DOWNLOAD_FRESH_MS;
    step(&mut smart, &at(later));
    assert_eq!(smart.showing(), None);
}

#[test]
fn three_times_waved_away_stops_it_until_that_is_forgotten() {
    let mut smart = Appearing::default();
    for now in 0..3 {
        smart.downloaded(download("a.pdf", now));
        step(&mut smart, &at(now));
        assert!(smart.showing().is_some());
        smart.dismiss(now);
    }
    // What is kept says nothing about the file.
    assert!(!smart.dismissals().export().contains("a.pdf"));
    let mut smart = Appearing::new(smart.dismissals().clone());
    smart.downloaded(download("a.pdf", 10));
    step(&mut smart, &at(10));
    assert_eq!(smart.showing(), None);
    smart.reset();
    smart.downloaded(download("a.pdf", 11));
    step(&mut smart, &at(11));
    assert!(smart.showing().is_some());
}

#[test]
fn only_the_newest_download_is_offered() {
    let mut smart = Appearing::default();
    for name in ["a.zip", "b.zip", "c.pdf"] {
        smart.downloaded(download(name, 0));
    }
    step(&mut smart, &at(0));
    let Some(About::Download(shown)) = smart.taken(1) else {
        panic!("no download");
    };
    assert_eq!(shown.name, "c.pdf");
    assert!(!format!("{shown:?}").contains("c.pdf"));
    step(&mut smart, &at(2));
    assert_eq!(smart.showing(), None);
}

#[test]
fn what_can_be_done_with_a_download_depends_on_the_file_and_the_tray() {
    use DownloadAction::{Convert, Keep, Open};
    assert_eq!(download("a.png", 0).actions, [Open, Keep, Convert]);
    assert_eq!(download("a.exe", 0).actions, [Open, Keep]);
    let bare = Arrived::new(PathBuf::from("a.png"), false, 0);
    assert_eq!(bare.actions, [Open]);
}

#[test]
fn a_reminder_goes_first_and_an_open_panel_needs_no_notice() {
    let mut smart = Appearing::default();
    smart.downloaded(download("a.pdf", 0));
    let taken = Facts {
        taken: true,
        ..at(0)
    };
    step(&mut smart, &taken);
    assert_eq!(smart.showing(), None);
    step(&mut smart, &at(1));
    assert!(smart.showing().is_some());
    let open = Facts {
        open: true,
        ..at(2)
    };
    step(&mut smart, &open);
    assert_eq!(smart.showing(), None);
}

#[test]
fn an_offer_for_the_app_in_front_did_not_come_by_itself() {
    let mut smart = Appearing::default();
    assert!(smart.offer(Offer::Convert, "explorer.exe", &at(0)));
    assert!(!smart.came_by_itself());
    assert!(!smart.is_silenced(Offer::Convert, "explorer.exe"));
    smart.hidden(1);
    assert_eq!(smart.showing(), None);
    // Not twice in a row.
    assert!(!smart.offer(Offer::Convert, "explorer.exe", &at(2)));
}
