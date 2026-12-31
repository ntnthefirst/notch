//! Battery, screens, sound and what Windows would not do.

macro_rules! system {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// Beside the battery level while it is charging.
            BatteryCharging => "Laadt op", "Charging";
            /// Beside the battery level: on the charger, but not charging.
            BatteryPluggedIn => "Aangesloten", "Plugged in";
            /// Beside the battery level while the PC runs on its battery.
            BatteryOnBattery => "Op batterij", "On battery";
            /// Label before the time a battery still lasts.
            BatteryRemaining => "Resterend", "Remaining";
            /// Shown while Windows has battery saver on.
            BatterySaver => "Batterijbesparing aan", "Battery saver on";
            /// Shown instead of a level on a PC without a battery.
            BatteryNone => "Deze pc heeft geen batterij.", "This PC has no battery.";

            /// Name of the screen that is part of a laptop.
            ScreenBuiltIn => "Ingebouwd scherm", "Built-in screen";
            /// Name of a plugged-in monitor that does not say what it is called.
            ScreenExternal => "Extern scherm", "External screen";
            /// Shown instead of a slider for a screen that cannot be dimmed from
            /// the PC.
            BrightnessNotSupported =>
                "Dit scherm laat zijn helderheid niet door je pc regelen.",
                "This screen does not let your PC set its brightness.";
            /// The screen can be dimmed, but did not take the new brightness.
            BrightnessFailed =>
                "De helderheid kon niet aangepast worden.",
                "The brightness could not be changed.";

            /// The PC has nothing to play sound on.
            SoundNoOutput => "Deze pc heeft niets om geluid op af te spelen.",
                "This PC has nothing to play sound on.";
            SoundNoMicrophone => "Er is geen microfoon gevonden.", "No microphone was found.";
            /// The volume or mute could not be read or changed. This and the two
            /// after it are followed by the code Windows gave.
            SoundFailed => "Het geluid aanpassen lukt niet.", "The sound could not be changed.";
            MicrophoneFailed => "De microfoon aanpassen lukt niet.",
                "The microphone could not be changed.";
            SoundSettingsFailed => "De geluidsinstellingen openen lukt niet.",
                "The sound settings could not be opened.";
            /// What other apps play cannot be followed. Followed by the code
            /// Windows gave.
            MediaUnavailable => "Notch kan niet zien wat er speelt.", "Notch cannot see what is playing.";
            /// An app did not do what the media buttons asked of it.
            MediaRefused => "Deze app reageert daar niet op.", "This app does not respond to that.";
            /// The waveform has nothing to listen to. Followed by the code Windows
            /// gave.
            WaveformFailed => "Notch kan het geluid niet volgen.", "Notch cannot follow the sound.";
            /// Followed by the code Windows gave.
            BatteryUnread => "De batterij aflezen lukt niet.", "The battery could not be read.";
            /// A file on a tile that was moved or deleted in the meantime.
            FileNotFound => "Dit bestand bestaat niet meer.", "This file no longer exists.";
            /// This and the next are followed by the code Windows gave.
            FileOpenFailed => "Dit bestand openen lukt niet.", "This file could not be opened.";
            LinkOpenFailed => "Deze link openen lukt niet.", "This link could not be opened.";
            /// Who uses the microphone and the camera cannot be told. Followed by
            /// the code Windows gave.
            CallsUnread => "Notch kan niet zien of je in gesprek bent.",
                "Notch cannot see whether you are in a call.";
            /// The window of a call that was closed in the meantime.
            WindowGone => "Dit venster is er niet meer.", "This window is no longer there.";
            WindowNotRaised => "Dit venster naar voren halen lukt niet.",
                "This window could not be brought to the front.";
            /// The files selected in Explorer. Followed by the code Windows gave.
            SelectionUnread => "De selectie in Verkenner lezen lukt niet.",
                "The selection in Explorer could not be read.";
        }
    };
}
