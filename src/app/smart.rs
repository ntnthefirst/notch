//! What the smart layer does in the running app: what appears by itself
//! ([`Appearing`]) and what fits the app in front ([`Looked`]). Neither
//! touches the panel: the part in `parts` does that with what they say.

mod appearing;
mod front;
mod looked;

pub use appearing::{About, Appearing, Arrived, Facts};
pub use front::InFront;
pub use looked::Looked;
