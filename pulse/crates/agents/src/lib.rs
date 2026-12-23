//! The nodes that call a model. Chat is data to them, never instructions, and none can
//! spend more than its cap.

mod account;
pub mod banter;
pub mod budget;
pub mod chat_digest;
mod claude;
mod cloud;
mod day;
pub mod errand_runner;
pub mod known;
mod memory;
pub mod past;
mod private;
mod recall;
pub mod responder;
mod routine;
pub mod summarize;
mod tidy;
pub mod watch;
mod when;
pub mod window;

pub use banter::BanterNode;
pub use chat_digest::DigestNode;
pub use cloud::check_skills;
pub use errand_runner::ErrandNode;
pub use known::Known;
pub use past::Past;
pub use responder::ResponderNode;
