//! Limits of the clipboard page: how much it keeps and how far it looks.

/// Longest text that is tried as a calculation, in bytes.
pub const CALC_MAX_LENGTH: usize = 200;

/// Deepest nesting of brackets, signs and powers in a calculation.
pub const CALC_MAX_DEPTH: usize = 32;

/// Results at or beyond this size are refused: a 64-bit float no longer
/// holds every whole number there, so the last digits would be invented.
pub const CALC_MAX_MAGNITUDE: f64 = 1e15;

/// Digits a result shows at most, before and after the decimal mark
/// together. Fewer than a float holds, so rounding noise stays hidden.
pub const CALC_MAX_DIGITS: usize = 12;

/// Decimal places a result shows at most.
pub const CALC_MAX_DECIMALS: usize = 10;

/// Longest text that is tried as a colour, in bytes.
pub const COLOUR_MAX_LENGTH: usize = 64;

/// Longest text that is tried as a link, in bytes.
pub const LINK_MAX_LENGTH: usize = 2048;

/// Longest text that is tried as a date or time, in bytes.
pub const DATE_MAX_LENGTH: usize = 64;

/// Longest text that is tried as a postal address, in bytes.
pub const ADDRESS_MAX_LENGTH: usize = 200;

/// Lines and comma-separated parts an address has at most: two names, a
/// street, a flat, a place, a state with its code, and a country.
pub const ADDRESS_MAX_PARTS: usize = 7;

/// Lines of a text that are read to tell code from prose. The start of a
/// text says enough, and a long text must not cost long.
pub const CODE_SCAN_LINES: usize = 200;

/// Bytes of a text that are read for the same purpose, so that one endless
/// line costs no more than many short ones.
pub const CODE_SCAN_BYTES: usize = 16 * 1024;

/// Items the history keeps at most.
pub const HISTORY_MAX_ITEMS: usize = 500;

/// Bytes all items of the history together may take. The history lives in
/// memory, and the whole app has to stay small there.
pub const HISTORY_MAX_BYTES: usize = 16 * 1024 * 1024;

/// Bytes one item may take. A larger copy is not kept, so that it cannot
/// push out everything else.
pub const HISTORY_MAX_ITEM_BYTES: usize = 4 * 1024 * 1024;

/// Items that a digit key pastes directly: the keys 1 to 9.
pub const DIRECT_PASTE_SLOTS: usize = 9;

/// Bytes of an item that a search looks through. What an item is about
/// stands at its start, and a keystroke must stay cheap.
pub const SEARCH_WINDOW_BYTES: usize = 4 * 1024;

/// Times the clipboard is tried when another program holds it open.
pub const OPEN_ATTEMPTS: u32 = 5;

/// Wait between two of those tries, in milliseconds. All tries together
/// stay well under a tenth of a second, because the thread that waits is
/// the one that owns the window.
pub const OPEN_RETRY_MS: u32 = 10;

/// Pixels a copied picture has at most: two 4K screens side by side. A
/// larger one is not kept, so that looking at it cannot exhaust memory.
pub const PICTURE_MAX_PIXELS: usize = 7680 * 2160;

/// Rows of a picture that are converted at a time. Keeps the memory for a
/// conversion at one strip instead of one whole picture.
pub const PICTURE_STRIP_ROWS: u32 = 64;

/// Files one copy holds at most. A larger selection is not kept.
pub const FILES_MAX: usize = 2_000;

/// Formats one clipboard change is expected to offer at most. Listing them
/// stops there, and a change with more is not kept.
pub const FORMATS_MAX: usize = 512;

/// Times the window to paste into is looked at while it comes to the
/// front.
pub const PASTE_FOCUS_ATTEMPTS: u32 = 10;

/// Wait between two of those looks, in milliseconds.
pub const PASTE_FOCUS_WAIT_MS: u32 = 10;

/// Times a change of the clipboard is looked at again when another
/// program held the clipboard open throughout the first look. Programs
/// that watch the clipboard often do, for a moment, right after a copy.
pub const BUSY_RETRIES: u32 = 4;

/// Wait before each of those looks, in milliseconds. Long enough for the
/// other program to be done, short enough that the copy is there before
/// the user opens the history.
pub const BUSY_RETRY_MS: u32 = 150;

/// How long after the panel closed the keys of a paste are sent, so that
/// the key that asked is up again.
pub const PASTE_AFTER_MS: u64 = 150;
