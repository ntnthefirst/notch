//! The AI page: the sessions beside the switches, or a question beside
//! its answers. In DIPs; times in seconds.

use super::kit::{CONTROL, GRID, ICON, ROW_TALL, SPACE, SPACE_TIGHT, SPACE_ZONE};
use super::pages::{PAGE_HEIGHT, PAGE_WIDTH, ZONE_GAP};

/// The zone with the switches, and what that leaves for the list.
pub const SIDE_WIDTH: f32 = 208.0;
pub const LIST_WIDTH: f32 = PAGE_WIDTH - SIDE_WIDTH - 2.0 * ZONE_GAP;

/// A session, a waiting question or a notice in the list, and the free
/// space between two.
pub const ENTRY: f32 = ROW_TALL;
pub const ENTRY_SPACE: f32 = SPACE_TIGHT;
pub const ENTRY_MARK: f32 = ICON;
/// The share of a row its value may take beside the title.
pub const VALUE_SHARE: f32 = 0.3;

/// A switch of a tool: the height of its row at the usual text size, and
/// the room of the switch itself.
pub const TOOL_ROW: f32 = 40.0;
pub const SWITCH_ROOM: f32 = 44.0;

/// The question with who asks it, and the free space between its parts.
pub const ASK_WIDTH: f32 = 296.0;
pub const ASK_HEAD: f32 = CONTROL;
pub const ASK_GAP: f32 = SPACE;
/// The answers beside it, and the space between two.
pub const ANSWERS_WIDTH: f32 = PAGE_WIDTH - ASK_WIDTH - 2.0 * ZONE_GAP;
pub const ANSWER_SPACE: f32 = SPACE_TIGHT;

/// The two buttons beside what linking would change.
pub const CONFIRM_SIDE: f32 = 136.0;
pub const CONFIRM_GAP: f32 = SPACE_ZONE;

/// How long answers that just appeared take nothing: a press that was
/// meant for what stood there before must not answer a question.
pub const ARM_SECONDS: f64 = 0.6;

const _: () = assert!(LIST_WIDTH % GRID == 0.0 && ANSWERS_WIDTH % GRID == 0.0);
// Three entries and three switches under their header fit in the page.
const _: () = assert!(3.0 * ENTRY + 2.0 * ENTRY_SPACE <= PAGE_HEIGHT);
const _: () = assert!(super::kit::HEADER + 3.0 * TOOL_ROW <= PAGE_HEIGHT);
