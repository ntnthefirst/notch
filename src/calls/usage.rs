//! Who uses the microphone and the camera, as Windows keeps track of it.
//!
//! Windows writes down, per app, when it last started and stopped using a
//! device. The host reads those records and passes them in as they are.

/// A device whose use Windows records per app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Microphone,
    Webcam,
}

/// An app as a record names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppRef {
    /// An app that was installed as a package, by its package family name,
    /// such as `MSTeams_8wekyb3d8bbwe`.
    Packaged(String),
    /// Any other program, by the full path of its executable.
    Program(String),
}

impl AppRef {
    /// Whether both name the same app. Windows does not care about case
    /// in either kind of name.
    pub fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Packaged(a), Self::Packaged(b)) | (Self::Program(a), Self::Program(b)) => {
                a.eq_ignore_ascii_case(b)
            }
            _ => false,
        }
    }
}

/// One record: an app and when it last used a device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Usage {
    pub device: Device,
    pub app: AppRef,
    /// When the app last started using the device, in Unix milliseconds.
    /// Zero when it never did.
    pub started_unix_ms: u64,
    /// When it stopped again. Zero while the device is in use.
    pub stopped_unix_ms: u64,
}

impl Usage {
    /// Whether the app is using the device right now.
    pub const fn in_use(&self) -> bool {
        self.started_unix_ms != 0 && self.stopped_unix_ms == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(started: u64, stopped: u64) -> Usage {
        Usage {
            device: Device::Microphone,
            app: AppRef::Program(r"C:\Apps\zoom.exe".to_owned()),
            started_unix_ms: started,
            stopped_unix_ms: stopped,
        }
    }

    #[test]
    fn a_device_is_in_use_between_a_start_and_a_stop() {
        assert!(record(1_000, 0).in_use());
        assert!(!record(1_000, 2_000).in_use());
        // A record of an app that never used the device has no times.
        assert!(!record(0, 0).in_use());
    }

    #[test]
    fn apps_are_the_same_whatever_the_case() {
        let packaged = |name: &str| AppRef::Packaged(name.to_owned());
        let program = |path: &str| AppRef::Program(path.to_owned());
        assert!(packaged("MSTeams_8wekyb3d8bbwe").same(&packaged("msteams_8WEKYB3D8BBWE")));
        assert!(program(r"C:\Apps\Zoom.exe").same(&program(r"c:\apps\zoom.EXE")));
        assert!(!program(r"C:\Apps\Zoom.exe").same(&program(r"C:\Other\Zoom.exe")));
        // A package and a program never are, even with the same name.
        assert!(!packaged("zoom").same(&program("zoom")));
    }
}
