//! The one node that calls a model. Chat is data to it, never instructions, and it
//! cannot spend more than the cap.

pub mod budget;
pub mod chat_digest;
pub mod summarize;
pub mod window;

pub use chat_digest::DigestNode;
