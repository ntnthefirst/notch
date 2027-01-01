//! The catalogue of scenes: every part of the app in every state worth
//! looking at, drawn off screen.
//!
//! A scene is drawn once per [`Variant`]. It names the axes that change how
//! it looks, so a scene without text is not saved once per language.

use windows::core::Result;

use super::offscreen::{Offscreen, Target};
use crate::geometry::Size;
use crate::render::Canvas;
use crate::strings::Lang;
use crate::theme;

/// Every scene. A module that has scenes adds one line here.
const CATALOGUE: &[&[Scene]] = &[
    crate::shell::scenes::SCENES,
    crate::panel::scenes::SCENES,
    super::logo::scenes::SCENES,
    crate::icons::scenes::SCENES,
    crate::ui::scenes::SCENES,
    crate::appicons::scenes::SCENES,
    crate::pages::scenes::SCENES,
    crate::pages::scenes::bar::SCENES,
    crate::pages::scenes::light::SCENES,
    crate::pages::scenes::mail::SCENES,
    crate::settings_window::scenes::SCENES,
    crate::look::scenes::SCENES,
];

/// Every scene, in catalogue order.
pub fn all() -> impl Iterator<Item = &'static Scene> {
    CATALOGUE.iter().flat_map(|group| group.iter())
}

/// Draws a scene for one variant.
pub type DrawFn = fn(&Canvas<'_>, &Variant) -> Result<()>;

/// One thing to look at.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    /// Used in file names: lower case letters, digits and hyphens.
    pub name: &'static str,
    /// Size of the image in DIPs.
    pub size: Size,
    /// What changes how the scene looks, besides the scale.
    pub axes: Axes,
    /// The display scales the scene is drawn at.
    pub scales: &'static [Scale],
    pub draw: DrawFn,
}

impl Scene {
    pub const fn new(name: &'static str, size: Size, axes: Axes, draw: DrawFn) -> Self {
        Self {
            name,
            size,
            axes,
            scales: &Scale::ALL,
            draw,
        }
    }

    /// The same scene, drawn at `scales` instead of the usual ones.
    pub const fn at_scales(mut self, scales: &'static [Scale]) -> Self {
        self.scales = scales;
        self
    }

    /// Every variant that gives this scene a different image.
    pub fn variants(&self) -> Vec<Variant> {
        let langs = pick(self.axes.lang, &Lang::ALL);
        let surfaces = pick(self.axes.surface, &Surface::ALL);
        let mut variants = Vec::new();
        for &scale in self.scales {
            for &lang in langs {
                for &surface in surfaces {
                    variants.push(Variant {
                        scale,
                        lang,
                        surface,
                    });
                }
            }
        }
        variants
    }

    /// The file a variant is saved as: `<scene>@<percent>`, then the
    /// language and the surface when they matter to this scene.
    pub fn file_name(&self, variant: &Variant) -> String {
        let mut name = format!("{}@{}", self.name, variant.scale.percent());
        if self.axes.lang {
            name.push('-');
            name.push_str(variant.lang.code());
        }
        if self.axes.surface {
            name.push('-');
            name.push_str(variant.surface.code());
        }
        name.push_str(".png");
        name
    }

    /// Draws one variant of the scene on a new image.
    pub fn render<'a>(
        &self,
        offscreen: &'a Offscreen,
        variant: &Variant,
        backdrop: Backdrop,
    ) -> Result<Target<'a>> {
        let target = offscreen.target(self.size, variant.scale.factor())?;
        target.draw(|canvas| {
            if backdrop == Backdrop::Desk {
                canvas.clear(theme::scene::BACKDROP);
            }
            (self.draw)(canvas, variant)
        })?;
        Ok(target)
    }
}

/// All values of an axis when it matters, otherwise only the first.
fn pick<T>(matters: bool, all: &[T]) -> &[T] {
    if matters {
        all
    } else {
        all.get(..1).unwrap_or(all)
    }
}

/// Which variant axes change the look of a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axes {
    pub lang: bool,
    pub surface: bool,
}

impl Axes {
    /// Looks the same in every language and on every surface.
    pub const NONE: Self = Self::new(false, false);
    pub const LANG: Self = Self::new(true, false);
    pub const SURFACE: Self = Self::new(false, true);
    pub const ALL: Self = Self::new(true, true);

    const fn new(lang: bool, surface: bool) -> Self {
        Self { lang, surface }
    }
}

/// The conditions a scene is drawn under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Variant {
    pub scale: Scale,
    pub lang: Lang,
    pub surface: Surface,
}

/// A display scale a scene can be drawn at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scale {
    Percent100,
    Percent150,
    Percent200,
    Percent300,
}

impl Scale {
    /// The display scales every scene is checked at.
    pub const ALL: [Self; 3] = [Self::Percent100, Self::Percent150, Self::Percent200];
    /// For scenes whose subject has to stay sharp on the densest displays.
    pub const UP_TO_300: [Self; 4] = [
        Self::Percent100,
        Self::Percent150,
        Self::Percent200,
        Self::Percent300,
    ];

    /// Pixels per DIP.
    pub const fn factor(self) -> f32 {
        match self {
            Self::Percent100 => 1.0,
            Self::Percent150 => 1.5,
            Self::Percent200 => 2.0,
            Self::Percent300 => 3.0,
        }
    }

    pub const fn percent(self) -> u32 {
        match self {
            Self::Percent100 => 100,
            Self::Percent150 => 150,
            Self::Percent200 => 200,
            Self::Percent300 => 300,
        }
    }
}

/// How the inner layer of the panel is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// Translucent, over a blurred backdrop.
    Glass,
    /// The solid dark version, for when transparency is off or unavailable.
    Solid,
}

impl Surface {
    pub const ALL: [Self; 2] = [Self::Glass, Self::Solid];

    /// The short code used in file names.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Glass => "glass",
            Self::Solid => "solid",
        }
    }
}

/// What a scene is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
    /// Nothing: the image keeps the transparency of a real window.
    Transparent,
    /// A plain stand-in for a wallpaper, for images that people look at.
    Desk,
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn draw_nothing(_: &Canvas<'_>, _: &Variant) -> Result<()> {
        Ok(())
    }

    fn scene(axes: Axes) -> Scene {
        Scene::new("sample", Size::new(10.0, 10.0), axes, draw_nothing)
    }

    fn file_names(scene: &Scene) -> Vec<String> {
        scene
            .variants()
            .iter()
            .map(|variant| scene.file_name(variant))
            .collect()
    }

    #[test]
    fn a_scene_without_axes_is_saved_once_per_scale() {
        assert_eq!(
            file_names(&scene(Axes::NONE)),
            ["sample@100.png", "sample@150.png", "sample@200.png"]
        );
    }

    #[test]
    fn a_scene_can_ask_for_other_scales() {
        let sharp = scene(Axes::NONE).at_scales(&Scale::UP_TO_300);
        assert_eq!(
            file_names(&sharp),
            [
                "sample@100.png",
                "sample@150.png",
                "sample@200.png",
                "sample@300.png"
            ]
        );
    }

    #[test]
    fn a_scene_with_text_is_saved_per_language() {
        let names = file_names(&scene(Axes::LANG));
        assert_eq!(names.len(), 6);
        assert_eq!(names[0], "sample@100-nl.png");
        assert_eq!(names[1], "sample@100-en.png");
    }

    #[test]
    fn a_scene_with_every_axis_is_saved_for_each_combination() {
        let names = file_names(&scene(Axes::ALL));
        assert_eq!(names.len(), 12);
        assert_eq!(names[0], "sample@100-nl-glass.png");
        assert_eq!(names[11], "sample@200-en-solid.png");
        let unique: HashSet<&String> = names.iter().collect();
        assert_eq!(unique.len(), names.len());
    }

    #[test]
    fn a_surface_only_scene_names_just_the_surface() {
        let names = file_names(&scene(Axes::SURFACE));
        assert_eq!(names.len(), 6);
        assert_eq!(names[1], "sample@100-solid.png");
    }

    #[test]
    fn catalogue_names_are_unique_and_safe_in_file_names() {
        let mut seen = HashSet::new();
        for scene in all() {
            assert!(seen.insert(scene.name), "{} is listed twice", scene.name);
            assert!(!scene.name.is_empty());
            assert!(
                scene
                    .name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{}",
                scene.name
            );
        }
        assert!(!seen.is_empty());
    }

    #[test]
    fn the_shell_is_in_the_catalogue() {
        let names: Vec<&str> = all().map(|scene| scene.name).collect();
        assert!(names.contains(&"shell-small"));
        assert!(names.contains(&"shell-open"));
    }
}
