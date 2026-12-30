//! Drawing with Direct2D.
//!
//! Features draw through a [`Canvas`], in device-independent pixels, and
//! never touch Direct2D themselves. A window and the off-screen images of
//! the dev tooling share that canvas: each only brings its own render target.

mod bitmap;
mod canvas;
mod convert;
mod factory;
mod glow;
mod layers;
mod light;
mod painter;
mod path;
mod shape;
pub mod text;

pub use bitmap::Bitmap;
pub use canvas::{Canvas, draw};
pub use factory::Factory;
pub use layers::Fade;
pub use painter::Painter;
pub use path::Group;
pub use shape::{Figure, FillRule, GradientStop, Paint};
pub use windows::core::Result;
