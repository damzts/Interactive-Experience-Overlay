use super::{Config, Plain};
use crate::cast::{Persona, Shared, Who};

/// Something that the owner turns on with a table in `pulse.toml`.
pub struct Feature<'a> {
    /// Of its table.
    pub name: &'static str,
    pub needs: &'static [Need],
    /// Nothing if it is off.
    pub table: Option<&'a dyn Table>,
}

/// What `Config` asks a table, whatever its settings are.
pub trait Table {
    /// Who does the job, if it is one for a persona.
    fn job(&self) -> Option<&Who> {
        None
    }

    /// Whether its settings make sense, alone and with the other tables.
    fn check(&self, _config: &Config) -> Result<(), String> {
        Ok(())
    }
}

impl Table for Persona {}
impl Table for Shared {}
impl Table for Plain {}

/// What a feature cannot work without. A missing piece stops the hub instead of leaving the feature silent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    Persona,
    TwoPersonas,
    /// The one under `[claude]`.
    Key,
    GitHub,
    /// `remember` under `[digest]`.
    Memory,
    Responder,
}

impl Need {
    /// What to do about it, if `config` does not have it.
    pub(super) fn missing(self, config: &Config) -> Option<&'static str> {
        let (is_there, what) = match self {
            Self::Persona => {
                (!config.persona.is_empty(), "a persona: add a table [persona.<id>], see pulse.example.toml")
            }
            Self::TwoPersonas => (config.persona.len() > 1, "two personas or more: add another table [persona.<id>]"),
            Self::Key => (config.claude.api_key.reveal().is_some(), "`api_key` under [claude]"),
            Self::GitHub => {
                (config.github.is_some(), "a table [github] with `repo` and `base`, see docs/features/jobs.md")
            }
            Self::Memory => (
                config.digest.as_ref().is_some_and(|digest| digest.remember),
                "[digest] with `remember`, because it builds on what they remember",
            ),
            Self::Responder => {
                (config.responder.is_some(), "[responder], which answers the questions that its window shows")
            }
        };
        (!is_there).then_some(what)
    }
}
