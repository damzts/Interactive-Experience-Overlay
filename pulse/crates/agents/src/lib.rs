//! The nodes that call a model. Chat is data to them, never instructions, and none can
//! spend more than its cap.

pub mod budget;
pub mod chat_digest;
mod claude;
mod cloud;
pub mod errand_runner;
pub mod responder;
pub mod summarize;
pub mod watch;
pub mod window;

pub use chat_digest::DigestNode;
pub use errand_runner::ErrandNode;
pub use responder::ResponderNode;
