//! How the panel looks.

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
    /// What the panel is made of.
    Surface => surface: Surface = Surface::Automatic;
    /// What the bubble behind a page icon is filled with.
    Bubble => bubble: Bubble = Bubble::White;
}
