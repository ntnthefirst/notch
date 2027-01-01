//! Makes events of what the user enters.

use super::{Draft, StoreError};
use crate::calendar::event::{Event, EventTime};
use crate::calendar::limits::{
    MAX_DESCRIPTION_CHARS, MAX_REMINDERS, MAX_RULE_LIST, MAX_TITLE_CHARS,
};

/// A new event of what the user entered.
pub fn compose(uid: String, draft: Draft) -> Result<Event, StoreError> {
    let mut event = Event::new(uid, String::new(), draft.time.clone());
    fill(&mut event, draft)?;
    Ok(event)
}

/// Changes an event to what the draft says. Occurrences that were skipped
/// stay skipped as long as it keeps its time and its repeat rule.
pub fn revise(event: &mut Event, draft: Draft) -> Result<(), StoreError> {
    let same_times = event.time == draft.time && event.recurrence.rule == draft.rule;
    fill(event, draft)?;
    if !same_times {
        event.recurrence.excluded.clear();
    }
    event.sequence = event.sequence.saturating_add(1);
    Ok(())
}

/// Puts what a draft says into an event, tidied up and within the limits
/// that hold for events from feeds too.
fn fill(event: &mut Event, draft: Draft) -> Result<(), StoreError> {
    let in_order = match &draft.time {
        EventTime::AllDay { start, end } => end > start,
        // Across two zones only the zone data can tell, and then a flight
        // that lands before it left on the clock is fine.
        EventTime::Timed { start, end } => start.zone != end.zone || end.local >= start.local,
    };
    if !in_order {
        return Err(StoreError::EndBeforeStart);
    }
    event.summary = one_line(&draft.summary, MAX_TITLE_CHARS);
    event.location = one_line(&draft.location, MAX_TITLE_CHARS);
    event.description = draft
        .description
        .trim()
        .chars()
        .filter(|character| *character == '\n' || !character.is_control())
        .take(MAX_DESCRIPTION_CHARS)
        .collect();
    event.time = draft.time;
    event.task = draft.task;
    // A to-do is due at one moment, and is ticked off once.
    if event.task.is_some()
        && let EventTime::Timed { start, end } = &mut event.time
    {
        *end = start.clone();
    }
    let rule = draft.rule.filter(|_| draft.task.is_none());
    event.recurrence.rule = rule.map(|mut rule| {
        rule.interval = rule.interval.max(1);
        rule.by_month.truncate(MAX_RULE_LIST);
        rule.by_month_day.truncate(MAX_RULE_LIST);
        rule.by_day.truncate(MAX_RULE_LIST);
        rule.by_set_pos.truncate(MAX_RULE_LIST);
        rule
    });
    event.reminders = draft.reminders;
    event.reminders.truncate(MAX_REMINDERS);
    Ok(())
}

/// Text for a single line: no line breaks or other control characters, and
/// not longer than `max_chars`.
pub(super) fn one_line(text: &str, max_chars: usize) -> String {
    let plain = |character: char| {
        if character.is_control() {
            ' '
        } else {
            character
        }
    };
    text.trim().chars().map(plain).take(max_chars).collect()
}
