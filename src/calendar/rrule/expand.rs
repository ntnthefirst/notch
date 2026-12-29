//! Walks a rule through time on one clock.

use std::ops::Range;

use super::period::Periods;
use super::{End, Rule};
use crate::calendar::date::{Date, DateTime};
use crate::calendar::limits::{MAX_OCCURRENCES, MAX_PERIODS};

/// The occurrences of a rule that start inside `window`, in order.
///
/// Everything is a reading of the same clock: the one the event is on.
/// `start` is the first occurrence and counts as one even when the rule
/// itself would not pick that day. `until` is the rule's end as a reading
/// of that clock; an end by count is taken from the rule.
///
/// The work is bounded by the length of the window, or for a rule that ends
/// by count by the time from `start` to the end of the window, and in every
/// case by [`MAX_PERIODS`] and [`MAX_OCCURRENCES`].
pub fn expand(
    rule: &Rule,
    start: DateTime,
    until: Option<DateTime>,
    window: Range<DateTime>,
) -> Vec<DateTime> {
    expand_within(rule, start, until, window, &mut { MAX_PERIODS })
}

/// As [`expand`], taking the periods it walks through out of `budget`, so
/// that many rules together stay within one bound.
pub(super) fn expand_within(
    rule: &Rule,
    start: DateTime,
    until: Option<DateTime>,
    window: Range<DateTime>,
    budget: &mut i64,
) -> Vec<DateTime> {
    let mut found = Vec::new();
    let mut left = match rule.end {
        End::Count(count) => Some(count),
        End::Never | End::Until(_) => None,
    };
    if window.is_empty() || !take_one(&mut left) {
        return found;
    }
    if window.contains(&start) {
        found.push(start);
    }

    let periods = Periods::new(rule, start.date());
    // A rule that ends by count has to be followed from its start; any
    // other can be picked up where the window begins.
    let first = match left {
        Some(_) => 0,
        None => periods.index_of(window.start.date()),
    };
    let last_day = last_day(until, &window);
    let mut days = Vec::new();
    for index in first..first.saturating_add(MAX_PERIODS) {
        let Some(period) = periods.nth(index) else {
            break;
        };
        if period.first_day_number() > last_day.day_number() || *budget <= 0 {
            break;
        }
        *budget -= 1;
        period.days(rule, start.date(), &mut days);
        for day in &days {
            let at = day.at(start.time());
            if at <= start {
                continue;
            }
            let past_the_end = at >= window.end || until.is_some_and(|until| at > until);
            if past_the_end || !take_one(&mut left) || found.len() >= MAX_OCCURRENCES {
                return found;
            }
            if at >= window.start {
                found.push(at);
            }
        }
    }
    found
}

/// Uses up one occurrence of a rule that ends by count. `false` when none
/// is left.
fn take_one(left: &mut Option<u32>) -> bool {
    match left {
        Some(0) => false,
        Some(count) => {
            *count -= 1;
            true
        }
        None => true,
    }
}

/// The last day on which an occurrence could still matter.
fn last_day(until: Option<DateTime>, window: &Range<DateTime>) -> Date {
    let window_end = window.end.date();
    until.map_or(window_end, |until| until.date().min(window_end))
}
