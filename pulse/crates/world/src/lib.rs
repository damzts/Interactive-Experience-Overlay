//! The world around the persona. It is decoration: nothing here says anything, and
//! no node reads what a viewer wrote, except `vote`, which only counts numbers.

pub mod ambiance;
pub mod lens;
pub mod nodes;
pub mod theme;
pub mod vote;

pub use nodes::{AmbianceNode, LensNode};
pub use theme::ThemeNode;
pub use vote::VoteNode;
