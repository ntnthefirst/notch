//! Sizes of the controls every page is built from, in DIPs unless a name
//! says otherwise. Times are in seconds.

/// Everything is placed on multiples of this.
pub const GRID: f32 = 4.0;

/// The steps of free space: inside a control, between controls that
/// belong together, between groups, and around a zone.
pub const SPACE_TIGHT: f32 = 4.0;
pub const SPACE: f32 = 8.0;
pub const SPACE_WIDE: f32 = 12.0;
pub const SPACE_ZONE: f32 = 16.0;

/// Corner radii. A corner inside another one has the outer radius minus
/// the space between them, so the two curves stay parallel: a row with
/// [`SPACE`] around it in a card of [`RADIUS_CARD`] gets [`RADIUS_ROW`].
pub const RADIUS_CARD: f32 = 20.0;
pub const RADIUS_ROW: f32 = 12.0;
pub const RADIUS_SMALL: f32 = 8.0;

/// A line that separates, in physical pixels: always exactly one, at
/// every display scale.
pub const HAIRLINE_PX: f32 = 1.0;

/// The line around the surface of a control, in physical pixels.
pub const RIM_PX: f32 = 1.0;

/// The focus ring: how thick, and how far outside the control.
pub const FOCUS_WIDTH: f32 = 2.0;
pub const FOCUS_GAP: f32 = 2.0;

/// How much a control shrinks while it is held down.
pub const PRESS_SCALE: f32 = 0.96;

/// How much of its knob's colour a groove takes on under the pointer.
pub const HOVER_LIFT: f32 = 0.08;

/// How much of a disabled control's surface is left. Its text has a
/// colour of its own in the palette.
pub const DISABLED_FILL: f32 = 0.5;

/// Height of a control of one line: button, field, segmented control.
pub const CONTROL: f32 = 28.0;
/// Free space left and right of a button's label.
pub const BUTTON_PAD: f32 = 14.0;
/// A button is never narrower than this, however short its label.
pub const BUTTON_MIN_WIDTH: f32 = 56.0;

/// An icon in a button or a row, and the round button around it.
pub const ICON: f32 = 16.0;
pub const ICON_BUTTON: f32 = 28.0;

/// A chip: a small label that can be picked.
pub const CHIP: f32 = 24.0;
pub const CHIP_PAD: f32 = 10.0;

pub const SWITCH_WIDTH: f32 = 36.0;
pub const SWITCH_HEIGHT: f32 = 20.0;
/// Free space between the knob and the edge of the switch.
pub const SWITCH_INSET: f32 = 2.0;
/// How much wider the knob gets while the switch is held down.
pub const SWITCH_STRETCH: f32 = 4.0;

/// Height of the area a slider reacts in, of its groove, and the diameter
/// of its knob at rest and while it is under the pointer or dragged.
pub const SLIDER: f32 = 20.0;
pub const SLIDER_TRACK: f32 = 4.0;
pub const SLIDER_KNOB: f32 = 12.0;
pub const SLIDER_KNOB_ACTIVE: f32 = 16.0;

/// Free space between a segmented control and the piece that marks the
/// selected segment.
pub const SEGMENT_INSET: f32 = 2.0;
/// Free space left and right of the label of a segment.
pub const SEGMENT_PAD: f32 = 12.0;

pub const PROGRESS_TRACK: f32 = 4.0;
/// Line width of a progress ring, and the diameters it comes in.
pub const RING_STROKE: f32 = 3.0;
pub const RING_SMALL: f32 = 16.0;
pub const RING: f32 = 32.0;
pub const RING_LARGE: f32 = 56.0;

/// Height of a row with one line and with two, the free space inside its
/// left and right ends, and between its parts.
pub const ROW: f32 = 36.0;
pub const ROW_TALL: f32 = 48.0;
pub const ROW_PAD: f32 = 8.0;
pub const ROW_GAP: f32 = 8.0;

/// Height of a section header. Its hairline is the bottom pixel.
pub const HEADER: f32 = 24.0;

/// Free space left and right of the text in a field, and above and below
/// it in a field of several lines.
pub const FIELD_PAD: f32 = 10.0;
pub const FIELD_PAD_VERTICAL: f32 = 4.0;

/// The most of its line a checklist box fills, and its corners.
pub const TICK_SHARE: f32 = 0.6;
pub const TICK_RADIUS: f32 = 3.0;
/// How far from its edge a field starts to fade when text is hidden
/// past that edge.
pub const FIELD_FADE: f32 = 12.0;
/// Width of the caret.
pub const CARET: f32 = 1.5;
/// Thickness of the line under text an input method is composing, and how
/// far below the bottom of its line box it lies (negative: inside it).
pub const COMPOSITION_LINE: f32 = 1.0;
pub const COMPOSITION_DROP: f32 = -2.0;
/// How long the caret is on, and then off, when Windows does not say.
pub const CARET_BLINK: f32 = 0.53;

/// The longest time between the presses of a double click when Windows
/// does not say, and how far the pointer may have moved between them.
pub const DOUBLE_CLICK: f32 = 0.5;
pub const CLICK_SLOP: f32 = 4.0;

/// A tooltip: free space inside, distance to what it explains, the widest
/// it gets, and how long the pointer rests before it shows.
pub const TOOLTIP_PAD_X: f32 = 8.0;
pub const TOOLTIP_PAD_Y: f32 = 4.0;
pub const TOOLTIP_GAP: f32 = 6.0;
pub const TOOLTIP_MAX_WIDTH: f32 = 240.0;
pub const TOOLTIP_DELAY: f32 = 0.6;
/// The most lines a tooltip runs to before it ends in an ellipsis.
pub const TOOLTIP_LINES: u32 = 3;
/// How far a tooltip travels while it appears.
pub const TOOLTIP_RISE: f32 = 4.0;

/// Length over which scrolled content fades out at an edge that hides more.
pub const SCROLL_FADE: f32 = 16.0;
/// How far one notch of a mouse wheel scrolls.
pub const WHEEL_NOTCH: f32 = 48.0;
/// After this long without movement a touchpad swipe counts as ended, and
/// content pulled past its end goes back.
pub const SCROLL_IDLE: f32 = 0.08;
/// The scroll indicator: its width, distance to the edge and least length.
pub const SCROLL_BAR: f32 = 3.0;
pub const SCROLL_BAR_INSET: f32 = 2.0;
pub const SCROLL_BAR_MIN: f32 = 16.0;

/// An empty, loading or failed state: the size of its icon, and the widest
/// its sentences run before they wrap.
pub const STATE_ICON: f32 = 24.0;
pub const STATE_WIDTH: f32 = 240.0;

/// The loading ring: seconds per turn, and the share of the circle it
/// covers.
pub const SPINNER_TURN: f32 = 0.9;
pub const SPINNER_SWEEP: f32 = 0.28;

/// The part of its line over which a rolling digit fades at the top and
/// at the bottom, so it comes and goes through a soft edge.
pub const ROLL_EDGE: f32 = 0.2;

// A knob fits its control, also the stretched knob of a switch held down.
const _: () = assert!(SLIDER_KNOB_ACTIVE <= SLIDER);
const _: () = assert!(SWITCH_WIDTH > SWITCH_HEIGHT + SWITCH_STRETCH);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_sit_on_the_grid() {
        let sizes = [
            SPACE_TIGHT,
            SPACE,
            SPACE_WIDE,
            SPACE_ZONE,
            RADIUS_CARD,
            RADIUS_ROW,
            RADIUS_SMALL,
            CONTROL,
            ICON,
            ICON_BUTTON,
            CHIP,
            SWITCH_WIDTH,
            SWITCH_HEIGHT,
            SLIDER,
            SLIDER_TRACK,
            SLIDER_KNOB,
            SLIDER_KNOB_ACTIVE,
            PROGRESS_TRACK,
            RING_SMALL,
            RING,
            RING_LARGE,
            ROW,
            ROW_TALL,
            HEADER,
            STATE_ICON,
        ];
        for size in sizes {
            assert_eq!(size % GRID, 0.0, "{size}");
        }
    }

    #[test]
    fn nested_corners_are_concentric() {
        assert_eq!(RADIUS_ROW, RADIUS_CARD - SPACE);
        assert_eq!(RADIUS_SMALL, RADIUS_ROW - SPACE_TIGHT);
    }

    #[test]
    fn the_knob_of_a_switch_is_as_large_as_that_of_a_slider_in_use() {
        assert_eq!(SWITCH_HEIGHT - 2.0 * SWITCH_INSET, SLIDER_KNOB_ACTIVE);
    }
}
