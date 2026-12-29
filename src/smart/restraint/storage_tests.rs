//! Dismissals as text: what storage gets, and what it may hand back.

use super::tests::{CALM, CONVERT, PDF, dismiss_daily};
use super::*;
use crate::smart::ImportError;
use crate::theme::clock::DAY_MS;

#[test]
fn dismissals_survive_storage() {
    let mut restraint = Restraint::default();
    dismiss_daily(&mut restraint, PDF, "winword.exe", 3);
    dismiss_daily(&mut restraint, CONVERT, "explorer.exe", 1);
    let later = 10 * DAY_MS;
    for round in 0..2 {
        assert_eq!(
            restraint.request(OfferKind::Download, "", CALM, later + round),
            Ok(())
        );
        restraint.dismiss(later + round);
    }

    let text = restraint.dismissals().export();
    assert_eq!(
        text,
        "notch-dismissals\t1\nconvert\texplorer\t1\npdf\twinword\t3\ndownload\t\t2\n"
    );
    let restored = Dismissals::import(&text).unwrap();
    assert_eq!(&restored, restraint.dismissals());
    assert_eq!(restored.export(), text);

    let mut next_run = Restraint::new(restored);
    assert_eq!(
        next_run.request(PDF, "winword.exe", CALM, 0),
        Err(Refusal::Silenced)
    );
    assert_eq!(next_run.request(CONVERT, "explorer.exe", CALM, 0), Ok(()));
}

#[test]
fn stored_dismissals_are_read_with_care() {
    let import = |body: &str| Dismissals::import(&format!("notch-dismissals\t1\n{body}"));
    assert_eq!(Dismissals::import(""), Err(ImportError::WrongKind));
    assert_eq!(
        Dismissals::import("notch-counters\t1\n"),
        Err(ImportError::WrongKind)
    );
    assert_eq!(
        Dismissals::import("notch-dismissals\t2\n"),
        Err(ImportError::Newer(2))
    );
    assert_eq!(import("pdf\twinword\n"), Err(ImportError::BadLine(2)));
    assert_eq!(import("pdf\twinword\tmany\n"), Err(ImportError::BadLine(2)));
    assert_eq!(
        import("pdf\twinword\t1\npdf\t \t1\n"),
        Err(ImportError::BadLine(3))
    );

    // A count beyond the limit is brought back to it, a zero means nothing,
    // and an offer this version does not know is left out.
    let read = import("pdf\twinword\t200\nmirror\tzoom\t0\nhologram\tzoom\t3\n").unwrap();
    assert!(read.is_silenced(PDF, "winword.exe"));
    assert_eq!(read.export(), "notch-dismissals\t1\npdf\twinword\t3\n");
}

#[test]
fn the_memory_of_dismissals_stays_small() {
    let mut dismissals = Dismissals::default();
    for _ in 0..3 {
        dismissals.count(PDF, "winword.exe");
    }
    for index in 0..2 * tuning::DISMISSALS_MAX {
        dismissals.count(OfferKind::Download, &format!("app{index}.exe"));
    }
    assert_eq!(
        dismissals.export().lines().count(),
        1 + tuning::DISMISSALS_MAX
    );
    // The silenced offer was dismissed most, so it is not what made room.
    assert!(dismissals.is_silenced(PDF, "winword.exe"));
    dismissals.forgive(PDF, "winword.exe");
    assert!(!dismissals.is_silenced(PDF, "winword.exe"));
    dismissals.reset();
    assert!(dismissals.is_empty());
}
