//! Whether a clipboard change may be recorded.
//!
//! Programs that put secrets on the clipboard, such as password managers,
//! mark them with one of three registered clipboard formats. The listener
//! looks only at which formats are present, hands that to [`decide`], and
//! reads the content only when it gets a [`Permit`] back. The history takes
//! a permit for every item, so nothing can be recorded without a decision.
//!
//! Every signal is always respected. There is no setting that turns one
//! off, and a signal that cannot be read counts as a refusal.

/// Present on content that no clipboard monitor should process.
pub const FORMAT_EXCLUDE_FROM_MONITORS: &str = "ExcludeClipboardContentFromMonitorProcessing";
/// Carries a 32-bit value: 0 keeps the content out of clipboard histories,
/// 1 asks for it to be included.
pub const FORMAT_HISTORY_FLAG: &str = "CanIncludeInClipboardHistory";
/// Present on content that clipboard viewers should ignore.
pub const FORMAT_VIEWER_IGNORE: &str = "Clipboard Viewer Ignore";

/// The only value of the history flag that asks for recording.
const HISTORY_FLAG_INCLUDE: u32 = 1;
/// The value of the history flag that forbids recording.
const HISTORY_FLAG_EXCLUDE: u32 = 0;

/// The state of the `CanIncludeInClipboardHistory` format.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HistoryFlag {
    #[default]
    Absent,
    /// The format is there and holds this value.
    Value(u32),
    /// The format is there, but its value could not be read.
    Unreadable,
}

impl HistoryFlag {
    /// Reads the flag from the bytes of the format. Windows stores it as a
    /// little-endian 32-bit value.
    pub fn from_bytes(data: &[u8]) -> Self {
        match data.first_chunk::<4>() {
            Some(bytes) => Self::Value(u32::from_le_bytes(*bytes)),
            None => Self::Unreadable,
        }
    }
}

/// What one clipboard change says about privacy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Signals {
    pub exclude_from_monitors: bool,
    pub history_flag: HistoryFlag,
    pub viewer_ignore: bool,
}

impl Signals {
    /// Notes one format on the clipboard by its registered name. `data` is
    /// what the format holds, when the listener could read it; only the
    /// history flag has a value that matters.
    ///
    /// Registered format names do not distinguish case.
    pub fn with_format(mut self, name: &str, data: Option<&[u8]>) -> Self {
        if name.eq_ignore_ascii_case(FORMAT_EXCLUDE_FROM_MONITORS) {
            self.exclude_from_monitors = true;
        } else if name.eq_ignore_ascii_case(FORMAT_VIEWER_IGNORE) {
            self.viewer_ignore = true;
        } else if name.eq_ignore_ascii_case(FORMAT_HISTORY_FLAG) {
            self.history_flag = data.map_or(HistoryFlag::Unreadable, HistoryFlag::from_bytes);
        }
        self
    }
}

/// Proof that a clipboard change may be recorded. Only [`decide`] makes
/// one, and adding an item to the history uses it up.
#[derive(Debug, PartialEq, Eq)]
pub struct Permit(());

/// Why a clipboard change must not be recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    ExcludedFromMonitors,
    ViewerIgnore,
    /// The history flag says no.
    HistoryDeclined,
    /// The history flag is unreadable or holds a value with no meaning.
    HistoryUnclear,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Record(Permit),
    Skip(Refusal),
}

/// Decides whether a clipboard change with these signals may be recorded.
///
/// One refusing signal is enough: a history flag that asks for recording
/// does not outweigh another format that forbids it.
pub fn decide(signals: &Signals) -> Decision {
    if signals.exclude_from_monitors {
        return Decision::Skip(Refusal::ExcludedFromMonitors);
    }
    if signals.viewer_ignore {
        return Decision::Skip(Refusal::ViewerIgnore);
    }
    match signals.history_flag {
        HistoryFlag::Absent | HistoryFlag::Value(HISTORY_FLAG_INCLUDE) => {
            Decision::Record(Permit(()))
        }
        HistoryFlag::Value(HISTORY_FLAG_EXCLUDE) => Decision::Skip(Refusal::HistoryDeclined),
        HistoryFlag::Value(_) | HistoryFlag::Unreadable => Decision::Skip(Refusal::HistoryUnclear),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLAGS: [HistoryFlag; 5] = [
        HistoryFlag::Absent,
        HistoryFlag::Value(0),
        HistoryFlag::Value(1),
        HistoryFlag::Value(2),
        HistoryFlag::Unreadable,
    ];

    fn may_record(signals: &Signals) -> bool {
        matches!(decide(signals), Decision::Record(_))
    }

    #[test]
    fn a_change_without_signals_is_recorded() {
        assert!(may_record(&Signals::default()));
    }

    #[test]
    fn every_combination_follows_every_signal() {
        for exclude_from_monitors in [false, true] {
            for viewer_ignore in [false, true] {
                for history_flag in FLAGS {
                    let signals = Signals {
                        exclude_from_monitors,
                        history_flag,
                        viewer_ignore,
                    };
                    let flag_allows =
                        matches!(history_flag, HistoryFlag::Absent | HistoryFlag::Value(1));
                    let expected = !exclude_from_monitors && !viewer_ignore && flag_allows;
                    assert_eq!(may_record(&signals), expected, "{signals:?}");
                }
            }
        }
    }

    #[test]
    fn each_signal_gives_its_own_reason() {
        let excluded = Signals {
            exclude_from_monitors: true,
            ..Signals::default()
        };
        assert_eq!(
            decide(&excluded),
            Decision::Skip(Refusal::ExcludedFromMonitors)
        );
        let ignored = Signals {
            viewer_ignore: true,
            ..Signals::default()
        };
        assert_eq!(decide(&ignored), Decision::Skip(Refusal::ViewerIgnore));
        let flag = |history_flag| Signals {
            history_flag,
            ..Signals::default()
        };
        assert_eq!(
            decide(&flag(HistoryFlag::Value(0))),
            Decision::Skip(Refusal::HistoryDeclined)
        );
        assert_eq!(
            decide(&flag(HistoryFlag::Value(7))),
            Decision::Skip(Refusal::HistoryUnclear)
        );
        assert_eq!(
            decide(&flag(HistoryFlag::Unreadable)),
            Decision::Skip(Refusal::HistoryUnclear)
        );
    }

    #[test]
    fn an_explicit_yes_does_not_outweigh_another_refusal() {
        let signals = Signals {
            exclude_from_monitors: true,
            history_flag: HistoryFlag::Value(1),
            viewer_ignore: false,
        };
        assert!(!may_record(&signals));
    }

    #[test]
    fn the_history_flag_is_read_as_a_little_endian_value() {
        assert_eq!(
            HistoryFlag::from_bytes(&[1, 0, 0, 0]),
            HistoryFlag::Value(1)
        );
        assert_eq!(
            HistoryFlag::from_bytes(&[0, 0, 0, 0]),
            HistoryFlag::Value(0)
        );
        assert_eq!(
            HistoryFlag::from_bytes(&[0, 1, 0, 0, 9, 9]),
            HistoryFlag::Value(256)
        );
    }

    #[test]
    fn a_history_flag_that_is_too_short_is_unreadable() {
        assert_eq!(HistoryFlag::from_bytes(&[]), HistoryFlag::Unreadable);
        assert_eq!(HistoryFlag::from_bytes(&[1, 0, 0]), HistoryFlag::Unreadable);
    }

    #[test]
    fn formats_are_recognised_by_name_whatever_the_case() {
        let signals = Signals::default()
            .with_format("CF_UNICODETEXT", None)
            .with_format("excludeclipboardcontentfrommonitorprocessing", None);
        assert!(signals.exclude_from_monitors);
        assert!(!signals.viewer_ignore);

        let signals = Signals::default().with_format("CLIPBOARD VIEWER IGNORE", Some(&[]));
        assert!(signals.viewer_ignore);
        assert!(!may_record(&signals));
    }

    #[test]
    fn the_history_flag_format_carries_its_value() {
        let no = Signals::default().with_format(FORMAT_HISTORY_FLAG, Some(&[0, 0, 0, 0]));
        assert_eq!(no.history_flag, HistoryFlag::Value(0));
        assert!(!may_record(&no));

        let yes = Signals::default().with_format(FORMAT_HISTORY_FLAG, Some(&[1, 0, 0, 0]));
        assert!(may_record(&yes));

        let unread = Signals::default().with_format(FORMAT_HISTORY_FLAG, None);
        assert_eq!(unread.history_flag, HistoryFlag::Unreadable);
        assert!(!may_record(&unread));
    }

    #[test]
    fn similar_names_are_not_signals() {
        let signals = Signals::default()
            .with_format("Clipboard Viewer Ignore 2", None)
            .with_format("CanIncludeInClipboardHistoryX", None)
            .with_format("", None);
        assert_eq!(signals, Signals::default());
    }
}
