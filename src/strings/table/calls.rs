//! Calls, the microphone and the camera.

macro_rules! calls {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// The calls page while nobody is in a call.
            CallsNone => "Geen gesprek", "No call";
            CallsNoneHint => "Als je belt, staat het hier.", "Your call shows up here.";
            /// Above the sentence that says why Notch cannot tell.
            CallsUnknown => "Onbekend", "Unknown";
            /// What a screen reader calls the place of the window of the call.
            CallWindow => "Gespreksvenster", "Call window";
            /// The microphone and the camera, and how they stand.
            Microphone => "Microfoon", "Microphone";
            MicrophoneOn => "Aan", "On";
            MicrophoneMuted => "Gedempt", "Muted";
            MicrophoneNone => "Niet gevonden", "Not found";
            MicrophoneMute => "Microfoon dempen", "Mute microphone";
            MicrophoneUnmute => "Dempen opheffen", "Unmute microphone";
            CameraName => "Camera", "Camera";
            CameraOn => "Aan", "On";
            CameraOff => "Uit", "Off";
            /// The buttons of the camera mirror, and what its picture is called.
            MirrorOpen => "Spiegel", "Mirror";
            MirrorClose => "Spiegel sluiten", "Close mirror";
            MirrorPicture => "Beeld van je camera", "Your camera picture";
            /// Why the camera mirror shows nothing. The last is followed by the
            /// code Windows gave.
            CameraNotFound => "Geen camera gevonden.", "No camera found.";
            CameraDenied => "Camera staat uit in Windows.", "Camera is off in Windows.";
            CameraFailed => "De camera start niet.", "The camera does not start.";
        }
    };
}
