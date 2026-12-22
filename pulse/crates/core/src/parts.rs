//! Which parts work, for the host. It is asked for while something is wrong, so it lists the
//! parts that are gone too.

use std::collections::BTreeMap;

/// What is told of a reason, in characters.
const REASON: usize = 300;

/// How a part does, as `/healthz` lists it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Part {
    pub who: String,
    /// What is wrong with it. Nothing when it works.
    pub down: Option<String>,
    /// How often it stopped working.
    pub stops: u64,
    /// Signals of its that the hub refused.
    pub refused: u64,
}

/// By the verified name, so there are no more than passes.
#[derive(Debug, Default)]
pub struct Parts(BTreeMap<String, Part>);

impl Parts {
    fn of(&mut self, who: &str) -> &mut Part {
        self.0.entry(who.into()).or_insert_with(|| Part { who: who.into(), ..Default::default() })
    }

    pub fn works(&mut self, who: &str) {
        self.of(who).down = None;
    }

    /// A second reason for the same stop replaces the first.
    pub fn stopped(&mut self, who: &str, why: &str) {
        let part = self.of(who);
        part.stops += u64::from(part.down.is_none());
        part.down = Some(why.chars().take(REASON).collect());
    }

    pub fn refused(&mut self, who: &str) {
        self.of(who).refused += 1;
    }

    pub fn list(&self) -> Vec<Part> {
        self.0.values().cloned().collect()
    }
}
