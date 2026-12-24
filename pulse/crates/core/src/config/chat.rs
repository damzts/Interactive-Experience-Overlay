use super::{Config, Table};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Chat {
    /// Messages on screen at once. A newer one takes the oldest down.
    pub lines: usize,
    pub seconds: u64,
    /// Whether to show lines like `!vote` and `!1`. They work all the same.
    pub commands: bool,
}

impl Default for Chat {
    fn default() -> Self {
        Self { lines: Self::MOST_LINES, seconds: 8, commands: true }
    }
}

impl Chat {
    /// As many as fit in the area when each is as long as it can be.
    const MOST_LINES: usize = 8;
}

impl Table for Chat {
    fn check(&self, _config: &Config) -> Result<(), String> {
        if !(1..=Self::MOST_LINES).contains(&self.lines) || self.seconds < 1 {
            return Err(format!("[chat] `lines` must be 1 to {}, and `seconds` at least 1", Self::MOST_LINES));
        }
        Ok(())
    }
}
