use super::{
    draw::Draw,
    view::{ShownView, View},
};
use crate::{
    components::{self, Component, Size},
    effects::{self, Effect},
    themes,
};
use indexmap::IndexMap;
use pulse_core::secret::explain;
use pulse_wire::{stage::Theme, world::By};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, ops::RangeInclusive};

/// `world.toml`: what is on the canvas, how it looks, and what can happen there. The canvas itself is always there.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct World {
    /// `!theme` changes it until the hub restarts.
    pub theme: Theme,
    /// Those that are only a table here. Whether one is on screen, the views say.
    components: BTreeMap<String, Made>,
    /// The first is at the plain address, and the others at `/?view=` and their name.
    views: IndexMap<String, View>,
    /// By the names in `world/effects.toml`.
    effects: BTreeMap<String, Allowed>,
    /// From the end of an effect that a viewer brought until the next one of any viewer.
    pub viewers_rest_seconds: u64,
    /// It is the file that comes with Pulse, as the owner has none.
    #[serde(skip)]
    pub(super) is_shipped: bool,
}

impl Default for World {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            components: BTreeMap::new(),
            views: IndexMap::new(),
            effects: BTreeMap::new(),
            viewers_rest_seconds: 120,
            is_shipped: false,
        }
    }
}

/// A component of the owner without a folder.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Made {
    draw: Draw,
    size: Option<Size>,
}

/// A component, as the page and the editor are told.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Listed {
    pub name: String,
    pub shows: Vec<String>,
    /// Without one it fills the canvas.
    pub size: Option<Size>,
    pub scales: bool,
    /// How the page draws it. Without this it has a file for that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draw: Option<Draw>,
    /// The tables of `pulse.toml` of which it needs one, while all of them are off.
    pub lacks: Vec<String>,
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

/// The file that Pulse was built with, for whoever has none.
pub const SHIPPED: &str = include_str!("../../../../world.example.toml");

impl World {
    pub(super) fn shipped() -> Self {
        let world = Self::parse(SHIPPED).unwrap_or_else(|e| panic!("world.toml: {e}"));
        Self { is_shipped: true, ..world }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let world: Self = toml::from_str(text).map_err(|e| older(text).unwrap_or_else(|| explain(text, &e)))?;
        world.check()?;
        Ok(world)
    }

    /// Each effect as short as a long one can be, so that all of them fit in a round. The look is the owner's.
    pub(super) fn demo(self) -> Self {
        let long = effects::all().iter().filter(|effect| effect.is_long());
        let short = || Allowed { seconds: Some(effects::LONG_SECONDS), ..Allowed::default() };
        Self { effects: long.map(|effect| (effect.name.clone(), short())).collect(), ..self }
    }

    /// Every component there is, those that are only a table here last.
    fn all(&self) -> Vec<Component> {
        let made = self.components.iter().filter_map(|(name, one)| Component::drawn(name, &one.draw, one.size).ok());
        components::all().iter().cloned().chain(made).collect()
    }

    /// Those that some view has.
    fn on(&self) -> Vec<Component> {
        let mut all = self.all();
        all.retain(|one| self.views.values().any(|view| view.has(&one.name)));
        all
    }

    /// The names of those that some view has.
    pub fn names(&self) -> Vec<String> {
        self.on().into_iter().map(|one| one.name).collect()
    }

    /// `is_on` tells whether a table of `pulse.toml` is there.
    pub(super) fn listed(&self, is_on: impl Fn(&str) -> bool) -> Vec<Listed> {
        let listed = |one: Component| Listed {
            lacks: if one.needs.iter().any(|need| is_on(need)) { vec![] } else { one.needs },
            name: one.name,
            shows: one.shows,
            size: one.size,
            scales: one.scales,
            draw: one.draw,
        };
        self.all().into_iter().map(listed).collect()
    }

    pub fn views(&self) -> Vec<ShownView> {
        let all = self.all();
        self.views.iter().enumerate().map(|(nth, (name, view))| view.shown(name, nth == 0, &all)).collect()
    }

    /// Whether some view draws props of this kind.
    pub fn shows(&self, kind: &str) -> bool {
        self.on().iter().any(|one| one.shows(kind))
    }

    /// The components on some view that have nothing to show, each with the tables of which it needs one. `says` is whether something of
    /// the owner may say a fact of this kind.
    pub(super) fn waiting(
        &self,
        is_on: impl Fn(&str) -> bool,
        says: impl Fn(&str) -> bool,
    ) -> Vec<(String, Vec<String>)> {
        let mut idle = self.on();
        idle.retain(|one| !one.needs.is_empty() && !one.needs.iter().any(|need| is_on(need)));
        idle.retain(|one| !one.shows.iter().any(|kind| says(kind)));
        idle.into_iter().map(|one| (one.name, one.needs)).collect()
    }

    fn check(&self) -> Result<(), String> {
        if !themes::all().contains(&self.theme) {
            return Err(format!("{:?} is no theme. There are: {}", self.theme.name(), themes::names()));
        }
        for (name, one) in &self.components {
            let is_new = match components::all().iter().any(|other| other.name == *name) {
                true => Err("has a look already. Give yours another name".into()),
                false => Component::drawn(name, &one.draw, one.size).map(drop),
            };
            is_new.map_err(|why| format!("[components.{name}] {why}"))?;
        }
        let all = self.all();
        for (name, view) in &self.views {
            view.check(name, &all).map_err(|why| format!("[views.{name}] {why}"))?;
        }
        for (name, set) in &self.effects {
            let Some(effect) = effects::all().iter().find(|effect| effect.name == *name) else {
                let names: Vec<&str> = effects::all().iter().map(|effect| effect.name.as_str()).collect();
                return Err(format!("[effects.{name}] is no effect. There are: {}", names.join(", ")));
            };
            set.check(effect).map_err(|why| format!("[effects.{name}] {why}"))?;
        }
        Ok(())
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

/// What to do about a table for each component, which is how this file was before there were views.
fn older(text: &str) -> Option<String> {
    let file: toml::Table = text.parse().ok()?;
    let (name, _) = file.get("components")?.as_table()?.iter().find(|(_, one)| one.get("draw").is_none())?;
    Some(format!(
        "[components.{name}] does not turn it on any more. It is now a line in a view, such as `{name} = {{}}` under \
         [views.wide]. The page /edit writes those for you"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn effects_come_from_the_list_and_the_owner_may_turn_one_off_or_change_who_brings_it() {
        let names = |found: Vec<Effect>| found.into_iter().map(|effect| effect.name).collect::<Vec<_>>();
        let all: Vec<String> = names(effects::all().to_vec());
        let config = |text: &str| Config::read("[chat]", Some(text)).unwrap();
        assert_eq!(names(config("").effects()), all);
        let less = config(&format!("[effects.{}]\non = false", all[0]));
        assert_eq!(names(less.effects()), all[1..]);
        let host = config(&format!("[effects.{}]\nby = ['host']", all[0]));
        assert_eq!(names(host.effects()), all);
        assert!(!names(host.weathers()).contains(&all[0]), "chat may not bring it");
        let viewers = config(&format!("[effects.{}]\nby = ['viewer']", all[0]));
        assert_eq!(names(effects::open_to(&viewers.effects(), By::Viewer)), all[..1]);

        let why = World::parse("[effects.no-such]").unwrap_err();
        assert!(why.contains("no-such") && why.contains(&all.join(", ")), "{why}");
        assert!(World::parse(&format!("[effects.{}]\nby = ['cat']", all[0])).unwrap_err().contains("`host`"));
        let one: String = all[1..].iter().map(|name| format!("[effects.{name}]\non = false\n")).collect();
        assert!(config(&one).weathers().is_empty(), "one answer is no vote");
        let vote = Config::read("[vote]\nabout = ['weather']", Some(&one));
        assert!(vote.unwrap_err().contains("two effects or more"));
    }

    #[test]
    fn the_owner_decides_how_long_an_effect_lasts_and_rests_and_how_big_an_event_must_be() {
        let set = |more: &str| World::parse(&format!("[effects.fireworks]\n{more}"));
        let fireworks = |more: &str| {
            let effect = set(more).unwrap().effects().into_iter().find(|effect| effect.name == "fireworks").unwrap();
            (effect.seconds, effect.rest_seconds, effect.least)
        };
        let listed = effects::all().iter().find(|effect| effect.name == "fireworks").unwrap();
        assert_eq!(fireworks(""), (listed.seconds, listed.rest_seconds, None));
        assert_eq!(fireworks("seconds = 25\nrest_seconds = 0\nleast = 5"), (25, 0, Some(5)));
        for (wrong, says) in [
            ("seconds = 2", "[effects.fireworks] `seconds` must be 3 to 3600"),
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
        assert_eq!(seconds(&World::default().demo().effects()), listed.collect::<Vec<_>>());
    }

    #[test]
    fn a_component_is_on_in_the_views_that_have_it() {
        let world = World::parse("[views.wide]\nchat = {}\n[views.phone]\ndeck-vote = {}\nchat = {}").unwrap();
        assert_eq!(world.names(), ["chat", "deck-vote"]);
        assert!(world.shows("message") && world.shows("vote") && !world.shows("raid"));
        assert_eq!(World::parse("").unwrap().names(), Vec::<String>::new());
        let old = World::parse("[components.chat]\ny = 8").unwrap_err();
        assert!(old.contains("`chat = {}` under [views.wide]"), "{old}");
    }

    #[test]
    fn every_component_is_listed_with_what_it_lacks() {
        let world = World::parse("[components.room]\ndraw = { shows = 'room', as = 'text', text = 'x' }").unwrap();
        let listed = world.listed(|table| table == "task");
        assert_eq!(listed.len(), components::all().len() + 1);
        let lacks = |name: &str| listed.iter().find(|one| one.name == name).unwrap().lacks.clone();
        assert_eq!((lacks("deck-job"), lacks("chat"), lacks("room")), (vec![], vec!["chat".to_string()], vec![]));
    }

    #[test]
    fn a_component_without_its_feature_is_named() {
        let world = World::parse("[views.wide]\ndeck-job = {}\nchat = {}\ndeck-raid = {}").unwrap();
        let names = |on: &[&str]| {
            world.waiting(|name| on.contains(&name), |_| false).into_iter().map(|(name, _)| name).collect::<Vec<_>>()
        };
        assert_eq!(names(&[]), ["chat", "deck-job"]);
        assert_eq!(names(&["task", "chat"]), Vec::<&str>::new(), "one of the two is enough");
    }

    #[test]
    fn the_shipped_file_turns_the_usual_ones_on() {
        let views = World::shipped().views();
        let names: Vec<_> = views[0].components.iter().map(|one| one.name.as_str()).collect();
        let cards = ["deck-crowd", "deck-vote", "deck-job", "deck-question", "deck-hint", "deck-raid"];
        assert_eq!(
            (views[0].name.as_str(), names),
            ("wide", [&["chat"], &cards[..], &["persona", "caption"]].concat())
        );
    }
}
