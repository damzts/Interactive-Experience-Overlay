use super::{Config, Table};
use crate::effects::{self, Effect};
use pulse_wire::world::By;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The line over the picture, a bird for each message, and what can happen there.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct World {
    /// By the names in `world/effects.toml`.
    effects: BTreeMap<String, Allowed>,
    /// From the end of an effect that a viewer brought until the next one of any viewer.
    pub viewers_rest_seconds: u64,
    /// Only [`World::demo`] sets it.
    #[serde(skip)]
    most_effect_seconds: Option<u64>,
}

impl Default for World {
    fn default() -> Self {
        Self { effects: BTreeMap::new(), viewers_rest_seconds: 120, most_effect_seconds: None }
    }
}

/// What the owner set for one effect.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Allowed {
    on: bool,
    /// Who may bring it, instead of what the list says.
    by: Option<Vec<By>>,
}

impl Default for Allowed {
    fn default() -> Self {
        Self { on: true, by: None }
    }
}

impl World {
    /// Each effect as short as a long one can be, so that all of them fit in a round.
    pub(super) fn demo() -> Self {
        Self { most_effect_seconds: Some(effects::LONG_SECONDS), ..Self::default() }
    }

    /// Those that are on, each with who may bring it here.
    pub(super) fn effects(&self) -> Vec<Effect> {
        let mut effects = effects::all().to_vec();
        effects.retain_mut(|effect| {
            effect.seconds = effect.seconds.min(self.most_effect_seconds.unwrap_or(u64::MAX));
            let Some(set) = self.effects.get(&effect.name) else { return true };
            effect.by = set.by.clone().unwrap_or(std::mem::take(&mut effect.by));
            set.on
        });
        effects
    }
}

impl Table for World {
    fn check(&self, _config: &Config) -> Result<(), String> {
        let names: Vec<&str> = effects::all().iter().map(|effect| effect.name.as_str()).collect();
        match self.effects.keys().find(|name| !names.contains(&name.as_str())) {
            Some(name) => Err(format!("[world.effects.{name}] is no effect. There are: {}", names.join(", "))),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn effects_come_from_the_list_and_the_owner_may_turn_one_off_or_change_who_brings_it() {
        let names = |found: Vec<Effect>| found.into_iter().map(|effect| effect.name).collect::<Vec<_>>();
        let all: Vec<String> = names(effects::all().to_vec());
        let config = |text: &str| Config::parse(text).unwrap();
        assert!(config("[chat]").effects().is_empty());
        assert_eq!(names(config("[world]").effects()), all);
        let less = config(&format!("[world.effects.{}]\non = false", all[0]));
        assert_eq!(names(less.effects()), all[1..]);
        let host = config(&format!("[world.effects.{}]\nby = ['host']", all[0]));
        assert_eq!(names(host.effects()), all);
        assert!(!names(host.weathers()).contains(&all[0]), "chat may not bring it");
        let viewers = config(&format!("[world.effects.{}]\nby = ['viewer']", all[0]));
        assert_eq!(names(effects::open_to(&viewers.effects(), By::Viewer)), all[..1]);

        let why = Config::parse("[world.effects.no-such]").unwrap_err();
        assert!(why.contains("no-such") && why.contains(&all.join(", ")), "{why}");
        assert!(Config::parse(&format!("[world.effects.{}]\nby = ['cat']", all[0])).unwrap_err().contains("`host`"));
        let mut one: String = all[1..].iter().map(|name| format!("[world.effects.{name}]\non = false\n")).collect();
        assert!(config(&one).weathers().is_empty(), "one answer is no vote");
        one += "[vote]\nabout = ['weather']";
        assert!(Config::parse(&one).unwrap_err().contains("two effects or more"));
    }
}
