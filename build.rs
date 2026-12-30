//! Build steps. Each one lives in its own file under `build/`.

#[path = "build/icons.rs"]
mod icons;
#[path = "build/resources.rs"]
mod resources;

fn main() -> std::io::Result<()> {
    icons::build();
    resources::embed()
}
