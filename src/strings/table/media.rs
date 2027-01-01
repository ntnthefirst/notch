//! What plays, and its live picture.

macro_rules! media {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// The home page while no app plays anything.
            MediaNothing => "Er speelt niets", "Nothing playing";
            MediaNothingHint => "Zet iets op.", "Put something on.";
            /// What a screen reader calls the zone with what plays.
            MediaNowPlaying => "Speelt nu", "Now playing";
            /// In place of the title of something that plays without saying what
            /// it is.
            MediaUntitled => "Zonder titel", "Untitled";
            /// What a screen reader calls the mark of the app that plays.
            MediaSource => "Speelt in", "Playing in";
            /// Before the name of an app, on its icon, which leads there.
            GoToApp => "Naar", "Go to";
            /// The buttons that steer what plays.
            MediaPrevious => "Vorige", "Previous";
            MediaPlay => "Afspelen", "Play";
            MediaPause => "Pauzeren", "Pause";
            MediaNext => "Volgende", "Next";

            /// In place of the live picture of a window: Windows keeps none of a
            /// window that is minimised.
            LiveMinimized => "Dit venster is geminimaliseerd.", "This window is minimised.";
            /// Followed by the code Windows gave.
            LiveFailed => "Meekijken met dit venster lukt niet.", "This window cannot be shown live.";

            /// The media page. Buttons that steer what plays; the two after
            /// repeat say what it does now.
            MediaStop => "Stoppen", "Stop";
            MediaRewind => "Terugspoelen", "Rewind";
            MediaForward => "Vooruitspoelen", "Fast forward";
            MediaShuffle => "Willekeurig", "Shuffle";
            MediaRepeat => "Herhalen", "Repeat";
            MediaRepeatAll => "Herhaalt alles", "Repeating all";
            MediaRepeatOne => "Herhaalt dit nummer", "Repeating this track";
            MediaSpeed => "Snelheid", "Speed";
            /// What a screen reader calls the slider that moves through a track.
            MediaTimeline => "Tijdlijn", "Timeline";
            /// The list of apps that play something.
            MediaPlayers => "Spelers", "Players";
            /// The output, when Windows gives it no name, and its tooltip.
            MediaOutput => "Uitvoer", "Output";
            MediaChooseOutput => "Kies een uitvoer in Windows", "Choose an output in Windows";
            MediaVolume => "Volume", "Volume";
            MediaMute => "Dempen", "Mute";
            MediaUnmute => "Geluid aan", "Unmute";
            /// What a screen reader calls the live picture of a window. Followed
            /// by the title of what plays.
            LivePicture => "Live beeld", "Live picture";
            LiveCloser => "Inzoomen", "Zoom in";
            LiveFurther => "Uitzoomen", "Zoom out";
            /// Beside the live picture: Windows shows no protected video in it.
            LiveProtected => "Beveiligde video blijft zwart.", "Protected video stays black.";
            /// Button after something failed.
            TryAgain => "Opnieuw proberen", "Try again";
        }
    };
}
