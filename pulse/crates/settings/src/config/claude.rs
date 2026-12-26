use pulse_core::secret::Secret;
use serde::Deserialize;

/// The models that a feature may use. A closed list, because the spend cap needs a price.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    #[default]
    Opus,
    Sonnet,
    Haiku,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Claude {
    /// Without one, nothing is ever sent.
    pub api_key: Secret,
    /// The most that recaps, answers, huddles and sessions may spend together in any 24 hours. The limits of each hold too.
    pub max_usd_per_day: Option<f64>,
}

impl Claude {
    pub(super) fn check(&self) -> Result<(), String> {
        if self.max_usd_per_day.is_some_and(|usd| !(usd.is_finite() && usd >= 0.01)) {
            let none = "For no limit over all of them, delete the line";
            return Err(format!("[claude] `max_usd_per_day` must be at least 0.01. {none}"));
        }
        Ok(())
    }
}
