use super::{Config, Table};
use crate::cast::Who;
use pulse_wire::vote::Subject;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Vote {
    /// Who announces a vote and its result.
    pub who: Who,
    /// What to ask about, in turn.
    pub about: Vec<Subject>,
    /// Asks by itself this long after the last vote, if chat is active. Zero is only on `!vote`.
    pub every_minutes: u64,
    pub seconds: u64,
    /// Fewer voters than this change nothing. As many people must be writing before it asks.
    pub min_voters: usize,
    pub show_seconds: u64,
}

impl Default for Vote {
    fn default() -> Self {
        Self {
            who: Who::default(),
            about: vec![Subject::Weather, Subject::Theme],
            every_minutes: 15,
            seconds: 60,
            min_voters: 3,
            show_seconds: 12,
        }
    }
}

impl Table for Vote {
    fn job(&self) -> Option<&Who> {
        Some(&self.who)
    }

    fn check(&self, config: &Config) -> Result<(), String> {
        if self.about.is_empty() {
            return Err("[vote] `about` needs \"weather\" or \"theme\"".into());
        }
        if self.seconds < 10 || self.min_voters < 1 || self.show_seconds < 1 {
            return Err("[vote] `seconds` must be at least 10, `min_voters` and `show_seconds` at least 1".into());
        }
        if !self.about.contains(&Subject::Theme) && config.weathers().is_empty() {
            return Err(
                "[vote] about the weather needs two effects or more that chat may bring. world.toml turned them off"
                    .into(),
            );
        }
        Ok(())
    }
}
