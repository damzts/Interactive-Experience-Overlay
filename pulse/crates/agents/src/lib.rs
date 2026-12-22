//! The nodes that call a model. Chat is data to them, never instructions, and none can
//! spend more than its cap.

mod account;
pub mod banter;
pub mod budget;
pub mod chat_digest;
mod claude;
mod cloud;
pub mod errand_runner;
mod memory;
pub mod past;
pub mod responder;
mod routine;
pub mod summarize;
pub mod watch;
pub mod window;

pub use banter::BanterNode;
pub use chat_digest::DigestNode;
pub use cloud::check_skills;
pub use errand_runner::ErrandNode;
pub use past::Past;
pub use responder::ResponderNode;
