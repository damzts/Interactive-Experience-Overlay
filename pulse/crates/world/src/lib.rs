//! The world around the persona. It is decoration: nothing here says anything, and
//! no node ever reads what a viewer wrote.

pub mod ambiance;
pub mod lens;
pub mod nodes;
pub mod theme;

pub use nodes::{AmbianceNode, LensNode};
pub use theme::ThemeNode;
