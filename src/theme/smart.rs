//! Tuning of the smart layer: what the notch shows or offers by itself.
//!
//! Scores rank what the small notch and the contextual tile show. Highest
//! first, as they stand now:
//!
//! | Topic        | Score                                                  |
//! |--------------|--------------------------------------------------------|
//! | Question     | 100, urgent                                            |
//! | Meeting      | 90 and urgent from 2 min before the start to 5 min     |
//! |              | after it; before that 35 at 10 min, rising to 75       |
//! | Call         | 80                                                     |
//! | Finished job | 70 for 20 s, falling to 15 at 3 min, gone after 10 min |
//! | Focus        | 50                                                     |
//! | Music        | 40 playing; 25 paused, gone after 10 min of pause      |
//! | Clock        | 5, always there                                        |
//!
//! Steady scores stay more than [`SWITCH_MARGIN`] apart, so the margin can
//! delay a takeover but never prevent one.

use super::clock::{MINUTE_MS, SECOND_MS};

pub const SCORE_QUESTION: u8 = 100;
/// A meeting inside the urgent window, or one that has just started.
pub const SCORE_MEETING_NOW: u8 = 90;
/// A meeting just outside the urgent window. Below a call: a meeting
/// interrupts a call only once it is urgent.
pub const SCORE_MEETING_NEAR: u8 = 75;
/// A meeting that only just counts as coming up.
pub const SCORE_MEETING_FAR: u8 = 35;
pub const SCORE_CALL: u8 = 80;
pub const SCORE_JOB_FRESH: u8 = 70;
pub const SCORE_JOB_STALE: u8 = 15;
pub const SCORE_FOCUS: u8 = 50;
pub const SCORE_MUSIC_PLAYING: u8 = 40;
pub const SCORE_MUSIC_PAUSED: u8 = 25;
pub const SCORE_CLOCK: u8 = 5;

/// From this long before its start a meeting is urgent.
pub const MEETING_URGENT_MS: u64 = 2 * MINUTE_MS;
/// From this long before its start a meeting counts as coming up.
pub const MEETING_SOON_MS: u64 = 10 * MINUTE_MS;
/// A meeting that started this long ago is no longer announced.
pub const MEETING_STARTED_GRACE_MS: u64 = 5 * MINUTE_MS;

/// A finished job keeps its full score this long.
pub const JOB_FRESH_MS: u64 = 20 * SECOND_MS;
/// By this age a finished job has sunk to its lowest score.
pub const JOB_STALE_MS: u64 = 3 * MINUTE_MS;
/// After this age a finished job is no longer shown at all.
pub const JOB_EXPIRY_MS: u64 = 10 * MINUTE_MS;

/// Music paused for longer than this makes room for the clock.
pub const PAUSED_MUSIC_EXPIRY_MS: u64 = 10 * MINUTE_MS;

/// A topic keeps its slot at least this long against a calm challenger.
pub const HOLD_MS: u64 = 4 * SECOND_MS;
/// A calm challenger must score this much higher to take a slot.
pub const SWITCH_MARGIN: u8 = 8;
/// A call or music that drops out keeps its slot this long, which covers
/// the silence between two tracks.
pub const DROPOUT_GRACE_MS: u64 = 2 * SECOND_MS;

/// How long an offer that fits the app in front stays on screen.
pub const CONTEXT_OFFER_MS: u64 = 6 * SECOND_MS;
/// How long a finished download is offered.
pub const DOWNLOAD_OFFER_MS: u64 = 8 * SECOND_MS;
/// A download that could not be offered for this long is no news any more.
pub const DOWNLOAD_FRESH_MS: u64 = MINUTE_MS;
/// How long the small notch says that an AI tool asks something. The
/// question itself waits on its page.
pub const QUESTION_NOTICE_MS: u64 = 10 * SECOND_MS;
/// How long the nudge back to a focus session stays.
pub const NUDGE_NOTICE_MS: u64 = 8 * SECOND_MS;
/// The same offer for the same app is not repeated within this time.
pub const OFFER_REPEAT_GAP_MS: u64 = 5 * MINUTE_MS;
/// After this many dismissals in a row an offer is no longer made.
pub const DISMISS_LIMIT: u8 = 3;
/// Most offers whose dismissals are remembered.
pub const DISMISSALS_MAX: usize = 256;

/// A use counts half as much after this many days.
pub const COUNTER_HALF_LIFE_DAYS: u32 = 30;
/// A habit weaker than this many thousandths of a use is forgotten.
pub const COUNTER_FORGET_BELOW_MILLI: u32 = 100;
/// A habit counts as learned from this many uses.
pub const COUNTER_LEARNED_USES: u32 = 3;
/// A learned habit has at least this percentage of the runner-up's uses.
pub const COUNTER_LEAD_PERCENT: u32 = 150;
/// No habit grows beyond this many uses.
pub const COUNTER_MAX_USES: u32 = 10_000;
/// Most habits remembered. The weakest one makes room for a new one.
pub const COUNTER_MAX_ENTRIES: usize = 512;

/// Longest app, page or format name that is remembered, in characters.
pub const NAME_MAX_CHARS: usize = 64;
