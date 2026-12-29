//! Build steps. Each one lives in its own file under `build/`.

#[path = "build/resources.rs"]
mod resources;

fn main() -> std::io::Result<()> {
    resources::embed()
}
