//! Tuning of conversions: quality, limits and how helper programs are run.

use std::time::Duration;

/// How often a running helper program is looked at.
pub const PROCESS_POLL: Duration = Duration::from_millis(25);
/// How long a stopped helper program gets to disappear.
pub const PROCESS_KILL_WAIT: Duration = Duration::from_secs(5);
/// Most output kept from a helper program, per stream. The end is kept,
/// because that is where a program says what went wrong.
pub const PROCESS_OUTPUT_MAX: usize = 64 << 10;
/// Size of the pipes a helper program writes its output to.
pub const PROCESS_PIPE_BYTES: u32 = 64 << 10;

/// What a file is called while it is being written. It gets its real name
/// only once it is complete.
pub const PART_SUFFIX: &str = ".part";
/// Names tried before giving up on finding a free one.
pub const NAME_ATTEMPTS: u32 = 10_000;
/// How often giving a finished file its name is tried while another
/// program, such as a virus scanner, holds it.
pub const RENAME_TRIES: u32 = 20;
pub const RENAME_PAUSE: Duration = Duration::from_millis(50);

/// Progress is announced again once it has moved this many thousandths.
pub const PROGRESS_STEP: u32 = 10;

/// Longest a ZIP may take before it is stopped.
pub const ZIP_TIMEOUT: Duration = Duration::from_secs(60 * 60);
/// A ZIP in the making shows at most this much progress until it is done,
/// because its final size is only a guess.
pub const ZIP_PROGRESS_MAX: f32 = 0.95;

/// JPEG quality, in percent, when nothing else is asked.
pub const JPEG_QUALITY: u8 = 90;
/// Pixels are handed to an encoder in strips of about this many bytes, so
/// a large picture never sits in memory twice.
pub const STRIP_BYTES: usize = 1 << 20;
/// Colours a GIF can hold.
pub const GIF_COLOURS: u32 = 256;
/// A pixel in a GIF is see-through below this much opacity, in percent.
pub const GIF_ALPHA_THRESHOLD: f64 = 50.0;

/// How deep lists and tables in a PDF may be nested, and how deep its
/// tree of pages may be.
pub const PDF_MAX_DEPTH: usize = 64;
/// The most that one packed table of a PDF may unpack to.
pub const INFLATE_MAX_BYTES: usize = 256 << 20;
/// How far from the end of a PDF the pointer to its table is looked for.
pub const PDF_TAIL_WINDOW: usize = 2_048;
/// How far from the start of a PDF its first line may be.
pub const PDF_HEADER_WINDOW: usize = 1_024;
/// The largest PDF that is read: it is held in memory as a whole.
pub const PDF_MAX_BYTES: u64 = 1 << 30;
/// The most pages one PDF may have.
pub const PDF_MAX_PAGES: usize = 100_000;

/// A PDF measures in points, of which this many make an inch.
pub const PDF_POINTS_PER_INCH: f64 = 72.0;
/// The resolution of a picture that does not say its own, in dots per
/// inch, and what counts as a sound value when it does.
pub const PICTURE_DPI: f64 = 96.0;
pub const PICTURE_DPI_MIN: f64 = 30.0;
pub const PICTURE_DPI_MAX: f64 = 2_400.0;
/// The largest and smallest side a page of a PDF may have, in points.
pub const PDF_PAGE_MAX: f64 = 14_400.0;
pub const PDF_PAGE_MIN: f64 = 3.0;

/// How sharp the pages of a PDF are drawn, in dots per inch.
pub const PDF_RENDER_DPI: f64 = 150.0;
/// The longest side a drawn page may have, in pixels.
pub const PDF_RENDER_MAX_SIDE: f64 = 8_192.0;
/// The reader of Windows measures pages in these units per inch.
pub const PDF_UNITS_PER_INCH: f64 = 96.0;

/// How often a running conversion of sound or video is looked at.
pub const MEDIA_POLL: Duration = Duration::from_millis(50);
