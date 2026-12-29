//! How the panel looks.

choices! {
    /// What the panel is made of.
    Surface;
    /// Glass where this PC draws it well, solid otherwise.
    Automatic => "automatic";
    Glass => "glass";
    Solid => "solid";
}

section! {
    /// How the panel looks.
    Appearance, "appearance";
    /// What the panel is made of.
    Surface => surface: Surface = Surface::Automatic;
}
