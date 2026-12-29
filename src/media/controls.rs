//! What a media session lets the user do, and the commands that do it.

/// How a session repeats what it plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    Off,
    Track,
    List,
}

/// A kind of control, without its argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Play,
    Pause,
    Stop,
    TogglePlayPause,
    Next,
    Previous,
    FastForward,
    Rewind,
    Seek,
    Shuffle,
    Repeat,
    Rate,
}

impl Control {
    /// Every control, for code that has to cover each of them.
    pub const ALL: [Self; 12] = [
        Self::Play,
        Self::Pause,
        Self::Stop,
        Self::TogglePlayPause,
        Self::Next,
        Self::Previous,
        Self::FastForward,
        Self::Rewind,
        Self::Seek,
        Self::Shuffle,
        Self::Repeat,
        Self::Rate,
    ];

    const fn bit(self) -> u16 {
        1 << self as u16
    }
}

/// The controls a session supports right now. Apps change this while they
/// play: the last track of a list has no next, a live stream cannot seek.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Controls(u16);

impl Controls {
    pub const NONE: Self = Self(0);

    #[must_use]
    pub const fn with(self, control: Control) -> Self {
        Self(self.0 | control.bit())
    }

    pub const fn has(self, control: Control) -> bool {
        self.0 & control.bit() != 0
    }

    /// Whether the session would accept this command as things stand.
    pub const fn allows(self, command: Command) -> bool {
        self.has(command.control())
    }
}

impl FromIterator<Control> for Controls {
    fn from_iter<I: IntoIterator<Item = Control>>(controls: I) -> Self {
        controls.into_iter().fold(Self::NONE, Self::with)
    }
}

/// One thing the user asks of a session.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Play,
    Pause,
    Stop,
    TogglePlayPause,
    Next,
    Previous,
    FastForward,
    Rewind,
    /// Jump to a position on the session's timeline.
    Seek {
        position_ms: u64,
    },
    Shuffle(bool),
    Repeat(Repeat),
    /// Playback speed, where 1 is normal.
    Rate(f64),
}

impl Command {
    /// The control a session must support to take this command.
    pub const fn control(self) -> Control {
        match self {
            Self::Play => Control::Play,
            Self::Pause => Control::Pause,
            Self::Stop => Control::Stop,
            Self::TogglePlayPause => Control::TogglePlayPause,
            Self::Next => Control::Next,
            Self::Previous => Control::Previous,
            Self::FastForward => Control::FastForward,
            Self::Rewind => Control::Rewind,
            Self::Seek { .. } => Control::Seek,
            Self::Shuffle(_) => Control::Shuffle,
            Self::Repeat(_) => Control::Repeat,
            Self::Rate(_) => Control::Rate,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_set_supports_nothing() {
        for control in Control::ALL {
            assert!(!Controls::NONE.has(control), "{control:?}");
        }
        assert_eq!(Controls::default(), Controls::NONE);
    }

    #[test]
    fn each_control_is_kept_apart_from_the_others() {
        for control in Control::ALL {
            let only = Controls::NONE.with(control);
            for other in Control::ALL {
                assert_eq!(only.has(other), other == control, "{control:?} {other:?}");
            }
        }
    }

    #[test]
    fn a_set_collects_from_a_list() {
        let set: Controls = [Control::Play, Control::Next, Control::Play]
            .into_iter()
            .collect();
        assert_eq!(set, Controls::NONE.with(Control::Next).with(Control::Play));
        assert!(!set.has(Control::Pause));
    }

    #[test]
    fn a_command_needs_its_own_control() {
        let commands = [
            (Command::Play, Control::Play),
            (Command::Pause, Control::Pause),
            (Command::Stop, Control::Stop),
            (Command::TogglePlayPause, Control::TogglePlayPause),
            (Command::Next, Control::Next),
            (Command::Previous, Control::Previous),
            (Command::FastForward, Control::FastForward),
            (Command::Rewind, Control::Rewind),
            (Command::Seek { position_ms: 5 }, Control::Seek),
            (Command::Shuffle(true), Control::Shuffle),
            (Command::Repeat(Repeat::List), Control::Repeat),
            (Command::Rate(1.5), Control::Rate),
        ];
        assert_eq!(commands.len(), Control::ALL.len());
        for (command, control) in commands {
            assert_eq!(command.control(), control);
            assert!(Controls::NONE.with(control).allows(command));
            assert!(!Controls::NONE.allows(command), "{command:?}");
        }
    }
}
