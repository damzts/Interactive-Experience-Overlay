//! What is around the personas: the world, votes, hints, the look, chat on screen, and what
//! Claude works on. `chat-wall` and `desk` show what a viewer wrote. No other node here reads it,
//! except `vote`, which only counts numbers.

pub mod backstage;
pub mod chat_wall;
pub mod crowd;
pub mod desk;
pub mod evening;
pub mod flow;
pub mod herald;
pub mod hints;
pub mod rules;
pub mod theme;
pub mod vote;
pub mod world_keeper;

pub use backstage::Backstage;
pub use chat_wall::ChatWall;
pub use crowd::CrowdNode;
pub use desk::DeskNode;
pub use evening::EveningNode;
pub use flow::FlowNode;
pub use herald::Herald;
pub use hints::HintsNode;
pub use rules::RulesNode;
pub use theme::ThemeNode;
pub use vote::VoteNode;
pub use world_keeper::WorldKeeper;
