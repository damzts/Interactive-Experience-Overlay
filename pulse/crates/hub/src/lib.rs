//! The hub carries signals between nodes and remembers the stage.

pub mod gate;
pub mod hub;
pub mod mind;
pub mod minds;
pub use hub::Hub;
pub use mind::{Mind, Out, host};
pub use pulse_core::{Pass, Passes, Refusal};
