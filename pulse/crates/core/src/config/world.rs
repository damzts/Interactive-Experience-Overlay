use super::{Config, Table};
use crate::effects::{self, Effect};
use pulse_wire::world::By;
use serde::Deserialize;
use std::{collections::BTreeMap, ops::RangeInclusive};

/// The line over the picture, a bird for each message, and what can happen there.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct World {
    /// By the names in `world/effects.toml`.
    effects: BTreeMap<String, Allowed>,
    /// From the end of an effect that a viewer brought until the next one of any viewer.
    pub viewers_rest_seconds: u64,
}

impl Default for World {
    fn default() -> Self {
        Self { effects: BTreeMap::new(), viewers_rest_seconds: 120 }
    }
}

/// What the owner set for one effect. The rest is as the list says.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Allowed {
    on: bool,
    /// Who may bring it.
    by: Option<Vec<By>>,
    seconds: Option<u64>,
    rest_seconds: Option<u64>,
    /// A smaller event does not bring it.
    least: Option<u32>,
}

impl Default for Allowed {
    fn default() -> Self {
        Self { on: true, by: None, seconds: None, rest_seconds: None, least: None }
    }
}

impl Allowed {
    /// In less an effect does not get across the picture and off again. The host cannot end one, so there is a most.
    const SECONDS: RangeInclusive<u64> = 3..=3_600;
    const MOST_REST: u64 = 24 * 60 * 60;

    fn check(&self, effect: &Effect) -> Result<(), String> {
        if self.seconds.is_some_and(|seconds| !Self::SECONDS.contains(&seconds)) {
            return Err(format!("`seconds` must be {} to {}", Self::SECONDS.start(), Self::SECONDS.end()));
        }
        if self.rest_seconds.is_some_and(|seconds| seconds > Self::MOST_REST) {
            return Err(format!("`rest_seconds` must be at most {}, which is a day", Self::MOST_REST));
        }
        if self.least.is_some() && !self.by.as_ref().unwrap_or(&effect.by).iter().any(|by| by.has_size()) {
            let sized = "\"resub\", \"gifts\" and \"raid\"";
            return Err(format!("nothing in its `by` has a size, so delete its `least`. Only {sized} have one"));
        }
        Ok(())
    }
}

impl World {
    /// Each effect as short as a long one can be, so that all of them fit in a round.
    pub(super) fn demo() -> Self {
        let long = effects::all().iter().filter(|effect| effect.is_long());
        let short = || Allowed { seconds: Some(effects::LONG_SECONDS), ..Allowed::default() };
        Self { effects: long.map(|effect| (effect.name.clone(), short())).collect(), ..Self::default() }
    }

    /// Those that are on, each as the owner wants it.
    pub(super) fn effects(&self) -> Vec<Effect> {
        let mut effects = effects::all().to_vec();
        effects.retain_mut(|effect| {
            let Some(set) = self.effects.get(&effect.name) else { return true };
            effect.by = set.by.clone().unwrap_or(std::mem::take(&mut effect.by));
            effect.seconds = set.seconds.unwrap_or(effect.seconds);
            effect.rest_seconds = set.rest_seconds.unwrap_or(effect.rest_seconds);
            effect.least = set.least;
            set.on
        });
        effects
    }
}

impl Table for World {
    fn check(&self, _config: &Config) -> Result<(), String> {
        for (name, set) in &self.effects {
            let Some(effect) = effects::all().iter().find(|effect| effect.name == *name) else {
                let names: Vec<&str> = effects::all().iter().map(|effect| effect.name.as_str()).collect();
                return Err(format!("[world.effects.{name}] is no effect. There are: {}", names.join(", ")));
            };
            set.check(effect).map_err(|why| format!("[world.effects.{name}] {why}"))?;
        }
        Ok(())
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

    #[test]
    fn the_owner_decides_how_long_an_effect_lasts_and_rests_and_how_big_an_event_must_be() {
        let set = |more: &str| Config::parse(&format!("[world.effects.fireworks]\n{more}"));
        let fireworks = |more: &str| {
            let effect = set(more).unwrap().effects().into_iter().find(|effect| effect.name == "fireworks").unwrap();
            (effect.seconds, effect.rest_seconds, effect.least)
        };
        let listed = effects::all().iter().find(|effect| effect.name == "fireworks").unwrap();
        assert_eq!(fireworks(""), (listed.seconds, listed.rest_seconds, None));
        assert_eq!(fireworks("seconds = 25\nrest_seconds = 0\nleast = 5"), (25, 0, Some(5)));
        for (wrong, says) in [
            ("seconds = 2", "[world.effects.fireworks] `seconds` must be 3 to 3600"),
            ("seconds = 3601", "3 to 3600"),
            ("rest_seconds = 86401", "`rest_seconds` must be at most 86400"),
            ("by = ['follow', 'sub', 'gift', 'host']\nleast = 5", "delete its `least`. Only \"resub\""),
        ] {
            let why = set(wrong).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
        assert!(set("by = ['sub', 'gifts']\nleast = 5").is_ok());
    }

    #[test]
    fn a_demo_has_every_effect_and_none_takes_long() {
        let seconds = |all: &[Effect]| all.iter().map(|effect| effect.seconds).collect::<Vec<_>>();
        let listed = seconds(effects::all()).into_iter().map(|seconds| seconds.min(effects::LONG_SECONDS));
        assert_eq!(seconds(&World::demo().effects()), listed.collect::<Vec<_>>());
    }
}
