//! The world around the persona. It is decoration: nothing here says anything, and
//! neither node ever reads what a viewer wrote.

pub mod ambiance;
pub mod lens;
pub mod nodes;

pub use nodes::{AmbianceNode, LensNode};
