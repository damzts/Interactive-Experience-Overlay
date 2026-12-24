//! The nodes that call a model. Chat is data to them, never instructions, and none can
//! spend more than its cap.

pub mod bet;
pub mod budget;
mod caller;
pub mod chat_digest;
mod claude;
mod cloud;
mod day;
pub mod demo;
mod demo_script;
pub mod floor;
mod github;
pub mod huddle;
pub mod huddle_script;
mod issue;
mod job;
mod job_words;
pub mod known;
mod memory;
pub mod past;
mod private;
mod recall;
pub mod responder;
mod routine;
pub mod session_runner;
pub mod summarize;
pub mod task_runner;
mod tidy;
pub mod watch;
pub mod window;

pub use chat_digest::DigestNode;
pub use cloud::check_skills;
pub use demo::DemoNode;
pub use github::check_github;
pub use huddle::HuddleNode;
pub use job::Codes;
pub use known::Known;
pub use past::Past;
pub use responder::ResponderNode;
pub use session_runner::SessionRunner;
pub use task_runner::TaskRunner;
