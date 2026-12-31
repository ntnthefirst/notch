//! What a screen reader is told about the panel.

macro_rules! reader {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// What a screen reader calls the small notch.
            ReaderNotch => "Notch", "Notch";
            /// What a screen reader calls the open panel.
            ReaderPanel => "Notch-paneel", "Notch panel";
            /// The kind of control a screen reader names after a switch.
            ReaderSwitchKind => "schakelaar", "toggle switch";
            /// What a screen reader says for a control that a page left without a
            /// name. A page never should; silence would be worse.
            ReaderButton => "Knop", "Button";
            ReaderSwitch => "Schakelaar", "Switch";
            ReaderSlider => "Schuifregelaar", "Slider";
            ReaderTab => "Tabblad", "Tab";
            ReaderItem => "Item", "Item";
            ReaderField => "Tekstveld", "Text field";
            /// What a screen reader reads as the value of a field whose text is a
            /// secret, when there is something in it.
            ReaderFilledIn => "Ingevuld", "Filled in";
            ReaderPicture => "Beeld", "Picture";
        }
    };
}
