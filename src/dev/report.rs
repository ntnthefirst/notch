//! What a running instance knows about where it runs, written to a file
//! for the test harness to read.

use std::fs;
use std::io;
use std::path::Path;

use super::desktop;
use crate::profile::{Kind, Profile};

/// The identity of an instance, as `key=value` lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Name of the desktop the instance runs on.
    pub desktop: String,
    /// `user` or `test`.
    pub profile: String,
    pub data_dir: String,
    pub mutex: String,
    pub window_class: String,
}

impl Report {
    /// Describes the calling thread and the profile it runs with.
    pub fn gather(profile: &Profile) -> io::Result<Self> {
        let kind = match profile.kind() {
            Kind::User => "user",
            Kind::Test => "test",
        };
        Ok(Self {
            desktop: desktop::current_thread_desktop_name()?,
            profile: kind.to_owned(),
            data_dir: profile.data_dir().to_string_lossy().into_owned(),
            mutex: profile.mutex_name().to_owned(),
            window_class: profile.window_class().to_owned(),
        })
    }

    pub fn to_text(&self) -> String {
        format!(
            "desktop={}\nprofile={}\ndata_dir={}\nmutex={}\nwindow_class={}\n",
            self.desktop, self.profile, self.data_dir, self.mutex, self.window_class
        )
    }

    /// Reads a report back. `None` when a line is missing.
    pub fn parse(text: &str) -> Option<Self> {
        // Only the first `=` separates: a value may hold more of them.
        let value = |key: &str| {
            text.lines()
                .filter_map(|line| line.split_once('='))
                .find(|(found, _)| *found == key)
                .map(|(_, value)| value.to_owned())
        };
        Some(Self {
            desktop: value("desktop")?,
            profile: value("profile")?,
            data_dir: value("data_dir")?,
            mutex: value("mutex")?,
            window_class: value("window_class")?,
        })
    }

    pub fn write(&self, file: &Path) -> io::Result<()> {
        fs::write(file, self.to_text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Report {
        Report {
            desktop: "NotchTest-1-0-a".to_owned(),
            profile: "test".to_owned(),
            data_dir: r"C:\temp\a=b\profile one".to_owned(),
            mutex: r"Local\Notch.Test.0123456789abcdef".to_owned(),
            window_class: "Notch.Test.0123456789abcdef".to_owned(),
        }
    }

    #[test]
    fn the_text_has_one_line_per_fact() {
        let text = sample().to_text();
        assert_eq!(text.lines().count(), 5);
        assert!(text.starts_with("desktop=NotchTest-1-0-a\nprofile=test\n"));
        assert!(text.ends_with("window_class=Notch.Test.0123456789abcdef\n"));
    }

    #[test]
    fn a_report_reads_back_as_it_was_written() {
        let report = sample();
        assert_eq!(Report::parse(&report.to_text()), Some(report));
    }

    #[test]
    fn a_report_with_a_missing_line_is_not_a_report() {
        let text = sample().to_text().replace("mutex=", "other=");
        assert_eq!(Report::parse(&text), None);
        assert_eq!(Report::parse(""), None);
    }

    #[test]
    fn a_test_profile_is_reported_as_one() {
        let profile = Profile::test(Path::new(r"C:\temp\notch-report"));
        let report = Report::gather(&profile).unwrap();
        assert_eq!(report.profile, "test");
        assert_eq!(report.data_dir, r"C:\temp\notch-report");
        assert_eq!(report.mutex, profile.mutex_name());
        assert_eq!(report.window_class, profile.window_class());
        assert!(!report.desktop.is_empty());
    }

    #[test]
    fn the_user_profile_is_reported_as_one() {
        let profile = Profile::user(Path::new(r"C:\data"));
        assert_eq!(Report::gather(&profile).unwrap().profile, "user");
    }
}
