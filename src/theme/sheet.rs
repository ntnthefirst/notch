//! The sheets on which the dev tooling sets drawings side by side.

/// Free space around every picture on a sheet, in pixels.
pub const GAP: f32 = 16.0;

/// Side of the large picture of each drawing, in pixels.
pub const LARGE: f32 = 256.0;

/// The small sizes a drawing is judged at, each with the factor its pixels
/// are enlarged by so that every single one can be seen. The factors bring
/// all three to about the same size on the sheet.
pub const SMALL: [(u32, u32); 3] = [(16, 12), (24, 8), (32, 6)];
