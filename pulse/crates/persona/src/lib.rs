//! The persona: who may command it, what it says next, and how that looks. Each rule
//! is a pure piece with a thin node around it, in the same file.

mod built_in;
pub mod chat_asker;
pub mod chat_reader;
pub mod features;
pub mod host_caption;
pub mod host_gate;
pub mod host_mic;
pub mod idle;
pub mod mouth;
pub mod now;
pub mod phrasebook;
pub mod presenter;
pub mod thanks;
pub mod viewer_gate;
pub mod voice;

pub use chat_asker::ChatAskerNode;
pub use chat_reader::ChatReaderNode;
pub use host_caption::HostCaption;
pub use host_gate::HostGate;
pub use idle::IdleNode;
pub use mouth::MouthNode;
pub use now::NowNode;
pub use presenter::Presenter;
pub use thanks::ThanksNode;
pub use viewer_gate::ViewerGate;
pub use voice::VoiceNode;
