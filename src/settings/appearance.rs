//! How the panel looks.

choices! {
    /// Whether the notch, the panel and the window with the settings are
    /// light or dark.
    Colours;
    /// As Windows has apps look.
    Automatic => "automatic";
    Light => "light";
    Dark => "dark";
}

impl Colours {
    /// Whether that is light, where Windows has apps look light or not.
    pub const fn are_light(self, light_apps: bool) -> bool {
        match self {
            Self::Automatic => light_apps,
            Self::Light => true,
            Self::Dark => false,
        }
    }
}

choices! {
    /// What the panel is made of.
    Surface;
    /// Glass where this PC draws it well, solid otherwise.
    Automatic => "automatic";
    Glass => "glass";
    Solid => "solid";
}

choices! {
    /// What the bubble behind a page icon is filled with.
    Bubble;
    White => "white";
    Blue => "blue";
    Green => "green";
    Orange => "orange";
    Purple => "purple";
    Pink => "pink";
    /// Clear glass instead of a colour.
    Glass => "glass";
}

section! {
    /// How the panel looks.
    Appearance, "appearance";
    /// Light or dark.
    Colours => colours: Colours = Colours::Automatic;
    /// What the panel is made of.
    Surface => surface: Surface = Surface::Automatic;
    /// What the bubble behind a page icon is filled with.
    Bubble => bubble: Bubble = Bubble::White;
}
