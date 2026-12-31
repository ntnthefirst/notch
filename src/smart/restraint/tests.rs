use super::*;
use crate::strings::Lang;
use crate::theme::clock::{DAY_MS, MINUTE_MS, SECOND_MS};

pub(super) const CALM: Situation = Situation {
    focus_running: false,
    full_screen: false,
    screen_sharing: false,
};
const SMALL_SCREEN: OfferKind = OfferKind::Context(Offer::SmallScreen);
pub(super) const CONVERT: OfferKind = OfferKind::Context(Offer::Convert);
pub(super) const PDF: OfferKind = OfferKind::Context(Offer::SaveAsPdf);

/// Shows an offer and has the user wave it away, `times` times, each a day
/// after the one before. Returns the time after the last one.
pub(super) fn dismiss_daily(
    restraint: &mut Restraint,
    kind: OfferKind,
    app: &str,
    times: u64,
) -> u64 {
    for day in 0..times {
        let now = day * DAY_MS;
        assert_eq!(restraint.request(kind, app, CALM, now), Ok(()), "day {day}");
        restraint.dismiss(now + SECOND_MS);
    }
    times * DAY_MS
}

#[test]
fn an_offer_shows_and_leaves_by_itself() {
    let mut restraint = Restraint::default();
    assert_eq!(restraint.showing(), None);
    assert_eq!(
        restraint.request(SMALL_SCREEN, "chrome.exe", CALM, 1_000),
        Ok(())
    );
    let showing = restraint.showing().cloned().unwrap();
    assert_eq!(showing.kind, SMALL_SCREEN);
    assert_eq!(showing.app, "chrome");
    assert_eq!(showing.shown_at_ms, 1_000);
    assert_eq!(showing.expires_at_ms, 1_000 + tuning::CONTEXT_OFFER_MS);
    assert_eq!(
        showing.remaining_ms(2_000),
        tuning::CONTEXT_OFFER_MS - 1_000
    );
    assert_eq!(showing.remaining_ms(u64::MAX), 0);

    let last_moment = showing.expires_at_ms - 1;
    assert_eq!(restraint.update(CALM, last_moment), Some(&showing));
    assert_eq!(restraint.update(CALM, showing.expires_at_ms), None);
    assert_eq!(restraint.showing(), None);
}

#[test]
fn only_one_thing_shows_at_a_time() {
    let mut restraint = Restraint::default();
    assert_eq!(
        restraint.request(SMALL_SCREEN, "chrome.exe", CALM, 0),
        Ok(())
    );
    assert_eq!(
        restraint.request(OfferKind::Download, "chrome.exe", CALM, 100),
        Err(Refusal::AnotherShowing)
    );
    assert_eq!(
        restraint.request(SMALL_SCREEN, "msedge.exe", CALM, 100),
        Err(Refusal::AnotherShowing)
    );
    assert_eq!(
        restraint.showing().map(|showing| showing.kind),
        Some(SMALL_SCREEN)
    );

    // Once the first one is gone, the next one may come.
    let later = tuning::CONTEXT_OFFER_MS;
    assert_eq!(
        restraint.request(OfferKind::Download, "chrome.exe", CALM, later),
        Ok(())
    );
    assert_eq!(
        restraint.showing().map(|showing| showing.kind),
        Some(OfferKind::Download)
    );
}

#[test]
fn asking_again_for_what_is_showing_changes_nothing() {
    let mut restraint = Restraint::default();
    assert_eq!(restraint.request(CONVERT, "explorer.exe", CALM, 0), Ok(()));
    let first = restraint.showing().cloned();
    assert_eq!(
        restraint.request(CONVERT, "EXPLORER.EXE", CALM, 2_000),
        Ok(())
    );
    assert_eq!(restraint.showing().cloned(), first);
}

#[test]
fn nothing_appears_during_focus_full_screen_or_screen_sharing() {
    let cases = [
        (
            Situation {
                focus_running: true,
                ..CALM
            },
            Refusal::Focus,
        ),
        (
            Situation {
                full_screen: true,
                ..CALM
            },
            Refusal::FullScreen,
        ),
        (
            Situation {
                screen_sharing: true,
                ..CALM
            },
            Refusal::ScreenSharing,
        ),
    ];
    for (situation, refusal) in cases {
        assert_eq!(situation.refusal(), Some(refusal));
        for kind in OfferKind::ALL {
            // The one exception has a test of its own below.
            if (kind, refusal) == (OfferKind::Nudge, Refusal::Focus) {
                continue;
            }
            let mut restraint = Restraint::default();
            assert_eq!(
                restraint.request(kind, "app.exe", situation, 0),
                Err(refusal)
            );
            assert_eq!(restraint.showing(), None);
        }
    }
    assert_eq!(CALM.refusal(), None);
}

#[test]
fn an_appearance_leaves_when_the_situation_turns() {
    let turns = [
        Situation {
            focus_running: true,
            ..CALM
        },
        Situation {
            full_screen: true,
            ..CALM
        },
        Situation {
            screen_sharing: true,
            ..CALM
        },
    ];
    for situation in turns {
        let mut restraint = Restraint::default();
        assert_eq!(
            restraint.request(OfferKind::Download, "chrome.exe", CALM, 0),
            Ok(())
        );
        assert_eq!(restraint.update(situation, 500), None, "{situation:?}");
        // That was not the user's doing, so it does not count against the offer.
        assert!(restraint.dismissals().is_empty());
    }
}

#[test]
fn three_dismissals_in_a_row_silence_an_offer() {
    let mut restraint = Restraint::default();
    let now = dismiss_daily(&mut restraint, PDF, "winword.exe", 2);
    assert!(!restraint.dismissals().is_silenced(PDF, "winword.exe"));
    assert_eq!(restraint.request(PDF, "winword.exe", CALM, now), Ok(()));
    restraint.dismiss(now + SECOND_MS);
    assert!(restraint.dismissals().is_silenced(PDF, "winword.exe"));

    // Silenced stays silenced: no decay, however long ago it was.
    for day in [3, 30, 365] {
        assert_eq!(
            restraint.request(PDF, "WINWORD.EXE", CALM, day * DAY_MS),
            Err(Refusal::Silenced),
            "day {day}"
        );
    }
}

#[test]
fn dismissals_count_per_offer_and_per_app() {
    let mut restraint = Restraint::default();
    let now = dismiss_daily(&mut restraint, PDF, "winword.exe", 3);
    assert_eq!(
        restraint.request(PDF, "winword.exe", CALM, now),
        Err(Refusal::Silenced)
    );
    // The same offer for another app, and another offer for the same app.
    assert_eq!(restraint.request(PDF, "excel.exe", CALM, now), Ok(()));
    restraint.withdraw(now);
    assert_eq!(
        restraint.request(OfferKind::Download, "winword.exe", CALM, now),
        Ok(())
    );
}

#[test]
fn taking_an_offer_clears_its_dismissals() {
    let mut restraint = Restraint::default();
    let now = dismiss_daily(&mut restraint, CONVERT, "explorer.exe", 2);
    assert_eq!(
        restraint.request(CONVERT, "explorer.exe", CALM, now),
        Ok(())
    );
    restraint.accept(now + SECOND_MS);
    assert_eq!(restraint.showing(), None);
    assert!(restraint.dismissals().is_empty());

    // The count starts over: two more dismissals do not silence it.
    for day in 3..5 {
        let later = day * DAY_MS;
        assert_eq!(
            restraint.request(CONVERT, "explorer.exe", CALM, later),
            Ok(())
        );
        restraint.dismiss(later + SECOND_MS);
    }
    assert!(!restraint.dismissals().is_silenced(CONVERT, "explorer.exe"));
}

#[test]
fn running_out_or_being_withdrawn_is_not_a_dismissal() {
    let mut restraint = Restraint::default();
    for day in 0..5 {
        let now = day * DAY_MS;
        assert_eq!(
            restraint.request(SMALL_SCREEN, "chrome.exe", CALM, now),
            Ok(())
        );
        if day % 2 == 0 {
            restraint.update(CALM, now + tuning::CONTEXT_OFFER_MS);
        } else {
            restraint.withdraw(now + SECOND_MS);
        }
        assert_eq!(restraint.showing(), None);
    }
    assert!(restraint.dismissals().is_empty());
}

#[test]
fn an_offer_for_the_app_in_front_is_not_repeated_right_away() {
    let mut restraint = Restraint::default();
    assert_eq!(
        restraint.request(SMALL_SCREEN, "chrome.exe", CALM, 0),
        Ok(())
    );
    restraint.withdraw(SECOND_MS);
    let too_soon = SECOND_MS + tuning::OFFER_REPEAT_GAP_MS - 1;
    assert_eq!(
        restraint.request(SMALL_SCREEN, "chrome.exe", CALM, too_soon),
        Err(Refusal::ShownRecently)
    );
    // Another app or another offer is not held back by it.
    assert_eq!(
        restraint.request(SMALL_SCREEN, "msedge.exe", CALM, too_soon),
        Ok(())
    );
    restraint.withdraw(too_soon);
    assert_eq!(
        restraint.request(SMALL_SCREEN, "chrome.exe", CALM, too_soon + 1),
        Ok(())
    );
}

#[test]
fn every_finished_download_is_offered() {
    let mut restraint = Restraint::default();
    for download in 0..4 {
        let now = download * MINUTE_MS;
        assert_eq!(
            restraint.request(OfferKind::Download, "chrome.exe", CALM, now),
            Ok(())
        );
        let showing = restraint.showing().cloned().unwrap();
        assert_eq!(showing.expires_at_ms, now + tuning::DOWNLOAD_OFFER_MS);
        assert_eq!(restraint.update(CALM, showing.expires_at_ms), None);
    }
}

#[test]
fn a_download_offers_open_keep_and_convert() {
    use DownloadAction::{Convert, Keep, Open};
    assert_eq!(download_actions(true), [Open, Keep, Convert]);
    assert_eq!(download_actions(false), [Open, Keep]);
    for action in download_actions(true) {
        for lang in Lang::ALL {
            assert!(!action.label().get(lang).is_empty());
        }
    }
}

#[test]
fn a_download_without_a_known_app_is_still_offered_and_counted() {
    let mut restraint = Restraint::default();
    for round in 0..3 {
        assert_eq!(
            restraint.request(OfferKind::Download, "", CALM, round),
            Ok(())
        );
        assert_eq!(
            restraint.showing().map(|showing| showing.app.as_str()),
            Some("")
        );
        restraint.dismiss(round);
    }
    assert_eq!(
        restraint.request(OfferKind::Download, "", CALM, 10),
        Err(Refusal::Silenced)
    );
    assert_eq!(
        restraint.request(OfferKind::Download, "chrome.exe", CALM, 10),
        Ok(())
    );
}

#[test]
fn a_reset_brings_every_offer_back() {
    let mut restraint = Restraint::default();
    let now = dismiss_daily(&mut restraint, PDF, "winword.exe", 3);
    assert_eq!(
        restraint.request(PDF, "winword.exe", CALM, now),
        Err(Refusal::Silenced)
    );
    restraint.reset();
    assert!(restraint.dismissals().is_empty());
    assert_eq!(restraint.request(PDF, "winword.exe", CALM, now), Ok(()));
}

#[test]
fn every_kind_of_offer_has_its_own_stable_name() {
    for (index, kind) in OfferKind::ALL.into_iter().enumerate() {
        assert_eq!(OfferKind::from_id(kind.id()), Some(kind));
        assert!(app::name(kind.id()).as_deref() == Some(kind.id()));
        assert!(
            OfferKind::ALL[..index]
                .iter()
                .all(|other| other.id() != kind.id())
        );
        assert!(kind.lifetime_ms() >= SECOND_MS);
    }
    for offer in Offer::ALL {
        assert!(OfferKind::ALL.contains(&OfferKind::Context(offer)));
    }
    assert_eq!(OfferKind::from_id("hologram"), None);
}

#[test]
fn only_the_nudge_may_show_during_a_focus_session() {
    let focus = Situation {
        focus_running: true,
        ..CALM
    };
    for kind in OfferKind::ALL {
        let mut restraint = Restraint::default();
        let answer = restraint.request(kind, "discord.exe", focus, 0);
        if kind == OfferKind::Nudge {
            assert_eq!(answer, Ok(()));
            assert!(restraint.update(focus, SECOND_MS).is_some());
        } else {
            assert_eq!(answer, Err(Refusal::Focus), "{kind:?}");
        }
    }
    // The session does not ask for it over a film or on a shared screen.
    for (situation, refusal) in [
        (
            Situation {
                full_screen: true,
                ..focus
            },
            Refusal::FullScreen,
        ),
        (
            Situation {
                screen_sharing: true,
                ..focus
            },
            Refusal::ScreenSharing,
        ),
    ] {
        let mut restraint = Restraint::default();
        let nudge = |restraint: &mut Restraint, situation| {
            restraint.request(OfferKind::Nudge, "discord.exe", situation, 0)
        };
        assert_eq!(nudge(&mut restraint, situation), Err(refusal));
        assert_eq!(nudge(&mut restraint, focus), Ok(()));
        assert_eq!(restraint.update(situation, 1), None);
    }
}
