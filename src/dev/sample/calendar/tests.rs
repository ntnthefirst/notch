use super::*;
use crate::calendar::agenda::Phase;
use crate::calendar::date::{Time, Weekday};
use crate::calendar::event::EventTime;
use crate::calendar::join;

fn full(lang: Lang) -> Sample {
    sample(State::Full, lang).unwrap()
}

#[test]
fn every_typed_line_is_read_as_its_day_and_time() {
    let context = Moment::entry_context();
    for lang in Lang::ALL {
        for line in LINES {
            let text = line.text.get(lang);
            let draft = entry::read(text, &context).draft;
            assert!(!draft.summary.is_empty(), "{text:?}");
            match (&draft.time, line.start) {
                (EventTime::AllDay { start, .. }, None) => {
                    assert_eq!(*start, Moment::day(line.day), "{text:?}");
                }
                (EventTime::Timed { start, .. }, Some((hour, minute))) => {
                    let expected = Moment::reading(line.day, hour, minute);
                    assert_eq!(start.local, expected, "{text:?}");
                }
                (time, _) => panic!("{text:?} was read as {time:?}"),
            }
        }
    }
}

#[test]
fn today_has_every_phase_the_week_strip_shows() {
    for lang in Lang::ALL {
        let sample = full(lang);
        let agenda = sample.agenda();
        let today = agenda.day(Moment::DATE, sample.now());
        let phase = |wanted: fn(&Phase) -> bool| today.iter().any(|item| wanted(&item.phase));
        assert!(phase(|phase| matches!(phase, Phase::Past)));
        assert!(phase(|phase| matches!(phase, Phase::Current { .. })));
        assert!(phase(|phase| matches!(phase, Phase::Later)));
        let soon = today.iter().find_map(|item| match item.phase {
            Phase::Next { starts_in } => Some((item.entry, starts_in)),
            _ => None,
        });
        let (next, starts_in) = soon.unwrap();
        assert!(starts_in > Span::ZERO && starts_in < Span::hours(1));
        assert_eq!(join::find(next.event).unwrap().as_str(), JOIN_LINK);
        assert!(join::can_join(sample.now(), next.start, next.end));
        assert!(today.iter().any(|item| item.entry.all_day));
    }
}

#[test]
fn the_event_that_is_going_on_is_partly_done() {
    let sample = full(Lang::Nl);
    let agenda = sample.agenda();
    let today = agenda.day(Moment::DATE, sample.now());
    let progress = today.iter().find_map(|item| match item.phase {
        Phase::Current { progress } if !item.entry.all_day => Some(progress),
        _ => None,
    });
    let progress = progress.unwrap();
    assert!(progress > 0.2 && progress < 0.8, "{progress}");
}

#[test]
fn the_week_is_varied_and_has_one_empty_day() {
    let sample = full(Lang::En);
    let agenda = sample.agenda();
    let counts: Vec<usize> = Weekday::ALL
        .iter()
        .map(|day| agenda.day(Moment::day(*day), sample.now()).len())
        .collect();
    let empty: Vec<&usize> = counts.iter().filter(|count| **count == 0).collect();
    assert_eq!(empty.len(), 1, "{counts:?}");
    assert_eq!(counts[Weekday::Saturday.days_from_monday() as usize], 0);
    assert!(counts.iter().any(|count| *count >= 5), "{counts:?}");
    let repeats = |events: &[crate::calendar::event::Event]| {
        events.iter().any(|event| event.recurrence.rule.is_some())
    };
    assert!(repeats(sample.store.own_events()));
    assert!(repeats(&sample.store.subscriptions()[0].events));
    let friday = agenda.day(Moment::day(Weekday::Friday), sample.now());
    assert!(friday.iter().any(|item| item.fills_day()));
}

#[test]
fn the_repeating_stand_up_stays_at_nine_across_the_change_of_clocks() {
    let sample = full(Lang::Nl);
    let agenda = sample.agenda();
    let monday = agenda.day(Moment::week_start(), sample.now());
    let nine = Time::new(9, 0, 0).unwrap();
    assert!(
        monday
            .iter()
            .any(|item| item.entry.local_start.time() == nine)
    );
}

#[test]
fn a_busy_day_overlaps_and_has_titles_that_do_not_fit() {
    for lang in Lang::ALL {
        let sample = sample(State::Busy, lang).unwrap();
        let agenda = sample.agenda();
        let today = agenda.day(Moment::DATE, sample.now());
        assert!(today.len() >= 12, "{}", today.len());
        let overlaps = today.iter().enumerate().any(|(index, one)| {
            let later = today[index + 1..].iter();
            let during = later.filter(|other| other.entry.start < one.entry.end);
            !one.entry.all_day && during.count() >= 2
        });
        assert!(overlaps);
        assert!(sample.texts().iter().any(|text| text.chars().count() > 100));
    }
}

#[test]
fn the_other_states_show_what_they_are_named_for() {
    let empty = sample(State::Empty, Lang::Nl).unwrap();
    assert!(empty.agenda().entries().is_empty());
    assert!(empty.feeds.is_empty() && empty.problem().is_none());

    let waiting = sample(State::Waiting, Lang::Nl).unwrap();
    assert!(waiting.feeds[0].state.busy);
    assert!(waiting.store.subscriptions()[0].events.is_empty());
    assert!(!waiting.store.own_events().is_empty());

    for lang in Lang::ALL {
        let failing = sample(State::Failing, lang).unwrap();
        assert_eq!(failing.problem(), Some(Failure::Offline.sentence(lang)));
        assert!(failing.feeds[0].state.failures > 0);
        assert!(!failing.store.subscriptions()[0].events.is_empty());
        assert!(full(lang).problem().is_none());
    }
}
