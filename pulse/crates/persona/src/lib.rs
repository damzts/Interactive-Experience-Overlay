//! The persona: who may command it, what it says next, and how that looks. Each rule
//! is a pure piece with a thin node around it (`nodes`).

pub mod host_gate;
pub mod mouth;
pub mod nodes;
pub mod presenter;

pub use nodes::{HostGate, MouthNode, Presenter};
