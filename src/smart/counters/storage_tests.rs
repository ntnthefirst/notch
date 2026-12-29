//! Counters as text: what storage gets, and what it may hand back.

use super::tests::{count, day};
use super::*;

const HALF_LIFE: u64 = tuning::COUNTER_HALF_LIFE_DAYS as u64;

#[test]
fn the_export_is_plain_text_that_reads_back_exactly() {
    let mut counters = Counters::default();
    count(&mut counters, Usage::Page, "Explorer.EXE", "Tray", 2, 0);
    count(&mut counters, Usage::Format, "winword.exe", "PDF", 1, 0);
    count(&mut counters, Usage::Format, "explorer.exe", "jpg", 3, 0);
    counters.decay(day(HALF_LIFE));

    let text = counters.export();
    let expected = format!(
        "notch-counters\t1\n\
         decayed-to\t{}\n\
         page\texplorer\ttray\t1000\n\
         format\texplorer\tjpg\t1500\n\
         format\twinword\tpdf\t500\n",
        day(HALF_LIFE)
    );
    assert_eq!(text, expected);

    let restored = Counters::import(&text).unwrap();
    assert_eq!(restored, counters);
    assert_eq!(restored.export(), text);
    assert_eq!(
        Counters::import(&Counters::default().export()),
        Ok(Counters::default())
    );
}

#[test]
fn restored_counters_keep_fading_from_where_they_were() {
    let mut counters = Counters::default();
    count(&mut counters, Usage::Page, "explorer.exe", "tray", 8, 0);
    let mut restored = Counters::import(&counters.export()).unwrap();
    counters.decay(day(HALF_LIFE));
    restored.decay(day(HALF_LIFE));
    assert_eq!(restored, counters);
    assert_eq!(
        restored.weight("explorer", Usage::Page, "tray"),
        4 * ONE_USE
    );
}

#[test]
fn stored_counters_are_read_with_care() {
    let import = |body: &str| Counters::import(&format!("notch-counters\t1\n{body}"));
    assert_eq!(Counters::import(""), Err(ImportError::WrongKind));
    assert_eq!(
        Counters::import("notch-dismissals\t1\n"),
        Err(ImportError::WrongKind)
    );
    assert_eq!(
        Counters::import("notch-counters\t2\n"),
        Err(ImportError::Newer(2))
    );
    for body in [
        "page\texplorer\ttray\n",
        "page\texplorer\ttray\tmany\n",
        "page\texplorer\ttray\t-5\n",
        "sound\texplorer\ttray\t1000\n",
        "page\t\ttray\t1000\n",
        "page\texplorer\t \t1000\n",
        "decayed-to\tyesterday\n",
        "page\texplorer\ttray\t1000\textra\n",
    ] {
        assert_eq!(import(body), Err(ImportError::BadLine(2)), "{body:?}");
    }
    assert_eq!(
        import("page\texplorer\ttray\t1000\n\nnonsense\n"),
        Err(ImportError::BadLine(4))
    );

    // Names are cleaned, a weight beyond the limit is brought back to it
    // and a zero means nothing.
    let read = import("page\tExplorer\tTRAY\t4000000000\nformat\twinword\tpdf\t0\n").unwrap();
    assert_eq!(read.weight("explorer", Usage::Page, "tray"), MAX_WEIGHT);
    assert_eq!(read.summary().len(), 1);
}
