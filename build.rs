//! Build steps. Each one lives in its own file under `build/`.

#[path = "build/appicons.rs"]
mod appicons;
#[path = "build/geometry.rs"]
mod geometry;
#[path = "build/icons.rs"]
mod icons;
#[path = "build/resources.rs"]
mod resources;

fn main() -> std::io::Result<()> {
    appicons::generate()?;
    icons::build();
    resources::embed()
}
