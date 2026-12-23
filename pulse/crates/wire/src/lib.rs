//! The wire: everything two nodes must agree on, and nothing else.

pub mod claude;
pub mod cue;
pub mod digest;
pub mod frame;
pub mod host;
pub mod job;
pub mod part;
pub mod persona;
pub mod responder;
pub mod signal;
pub mod stage;
pub mod text;
pub mod topic;
pub mod twitch;
pub mod vote;
pub mod world;

pub use frame::{Code, Down, Resume, Up};
pub use signal::Signal;

/// Bumped on any breaking change to frames or reserved topics.
pub const PROTOCOL: u8 = 1;
