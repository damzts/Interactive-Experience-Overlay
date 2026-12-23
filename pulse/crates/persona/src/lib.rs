//! The persona: who may command it, what it says next, and how that looks. Each rule
//! is a pure piece with a thin node around it (`nodes`).

mod built_in;
pub mod chat_asker;
pub mod chat_reader;
pub mod desk;
pub mod host_caption;
pub mod host_gate;
pub mod host_mic;
pub mod idle;
pub mod mouth;
pub mod nodes;
pub mod now;
pub mod phrasebook;
pub mod presenter;
pub mod program;
pub mod thanks;
pub mod viewer_gate;
pub mod voice;
pub mod when;

pub use chat_asker::ChatAskerNode;
pub use desk::DeskNode;
pub use host_caption::HostCaption;
pub use nodes::{ChatReaderNode, HostGate, IdleNode, MouthNode, Presenter, ThanksNode, VoiceNode};
pub use now::NowNode;
pub use viewer_gate::ViewerGate;
