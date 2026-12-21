//! The hub carries signals between nodes and remembers the stage.

pub mod gate;
pub mod hub;
pub mod mind;
pub mod minds;
pub mod pass;
pub mod stage;

pub use hub::{Hub, Refusal};
pub use mind::{Mind, Out, host};
pub use pass::{Pass, Passes};
