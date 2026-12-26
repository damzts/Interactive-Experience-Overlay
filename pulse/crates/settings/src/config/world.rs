use super::draw::Draw;
use crate::{
    components::{self, Component, Position},
    effects::{self, Effect},
    themes,
};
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
    /// Those that are on, by the names of the folders in `world/components/`.
    components: BTreeMap<String, Placed>,
    /// By the names in `world/effects.toml`.
    effects: BTreeMap<String, Allowed>,
    /// From the end of an effect that a viewer brought until the next one of any viewer.
    pub viewers_rest_seconds: u64,
}

impl Default for World {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            components: BTreeMap::new(),
            effects: BTreeMap::new(),
            viewers_rest_seconds: 120,
        }
    }
}

/// Where the owner wants a component. The rest is as its own file says.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Placed {
    x: Option<f64>,
    y: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
    /// Only at its own address, and not on the page that shows all of them.
    alone: bool,
    /// Then it has no folder, and this says how it looks.
    draw: Option<Draw>,
}

/// Of a component that is only a table.
const DRAWN: Position = Position { x: 4.0, y: 4.0, width: 26.0, height: 24.0 };

impl Placed {
    fn position(&self, own: Option<Position>) -> Result<Option<Position>, String> {
        let Some(own) = own else {
            let set = [self.x, self.y, self.width, self.height].iter().any(Option::is_some);
            return if set { Err("it fills the canvas, so it has no position".into()) } else { Ok(None) };
        };
        let position = Position {
            x: self.x.unwrap_or(own.x),
            y: self.y.unwrap_or(own.y),
            width: self.width.unwrap_or(own.width),
            height: self.height.unwrap_or(own.height),
        };
        position.check().map(|()| Some(position))
    }
}

/// A component, as the page is told.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shown {
    pub name: String,
    /// On the page that shows all of them. Without one it fills the canvas.
    pub position: Option<Position>,
    /// On the page that shows all of them. Without this, only a page that asks for it by name has it.
    pub on: bool,
    /// How much of the height it has by itself. Its text has the size that goes with that.
    pub height: f64,
    /// How the page draws it. Without this it has a file for that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draw: Option<Draw>,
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
const SHIPPED: &str = include_str!("../../../../world.toml");

impl World {
    pub(super) fn shipped() -> Self {
        Self::parse(SHIPPED).unwrap_or_else(|e| panic!("world.toml: {e}"))
    }

    pub(super) fn parse(text: &str) -> Result<Self, String> {
        let world: Self = toml::from_str(text).map_err(|e| explain(text, &e))?;
        world.check()?;
        Ok(world)
    }

    /// Each effect as short as a long one can be, so that all of them fit in a round. The look is the owner's.
    pub(super) fn demo(self) -> Self {
        let long = effects::all().iter().filter(|effect| effect.is_long());
        let short = || Allowed { seconds: Some(effects::LONG_SECONDS), ..Allowed::default() };
        Self { effects: long.map(|effect| (effect.name.clone(), short())).collect(), ..self }
    }

    fn on(&self) -> impl Iterator<Item = (&'static Component, &Placed)> {
        components::all().iter().filter_map(|one| Some((one, self.components.get(&one.name)?)))
    }

    /// Those of the owner that are only a table.
    fn drawn(&self) -> impl Iterator<Item = (&String, &Placed, &Draw)> {
        self.components.iter().filter_map(|(name, placed)| Some((name, placed, placed.draw.as_ref()?)))
    }

    /// The components that are on, back to front.
    pub fn shown(&self) -> Vec<Shown> {
        let mut on: Vec<_> = self.on().collect();
        // What fills the canvas is behind what is on it.
        on.sort_by_key(|(one, _)| one.position.is_some());
        let shown = on.into_iter().map(|(one, placed)| Shown {
            name: one.name.clone(),
            position: placed.position(one.position).unwrap_or(one.position),
            on: !placed.alone,
            height: one.position.map_or(100.0, |own| own.height),
            draw: None,
        });
        let drawn = self.drawn().map(|(name, placed, draw)| Shown {
            name: name.clone(),
            position: placed.position(Some(DRAWN)).unwrap_or(Some(DRAWN)),
            on: !placed.alone,
            height: DRAWN.height,
            draw: Some(draw.clone()),
        });
        shown.chain(drawn).collect()
    }

    /// Those that are on, and then the rest for whoever asks for one by name. A demo has them all, to place them in OBS.
    pub fn placeable(&self) -> Vec<Shown> {
        let mut all = self.shown();
        let off = components::all().iter().filter(|one| !self.components.contains_key(&one.name));
        all.extend(off.map(|one| Shown {
            name: one.name.clone(),
            position: one.position,
            on: false,
            height: one.position.map_or(100.0, |own| own.height),
            draw: None,
        }));
        all
    }

    /// Whether something on the canvas draws props of this kind.
    pub fn shows(&self, kind: &str) -> bool {
        self.on().any(|(one, _)| one.shows.iter().any(|shown| shown == kind))
            || self.drawn().any(|(_, _, draw)| draw.shows() == kind)
    }

    /// The components that are on and have nothing to show, each with the tables of which it needs one. `says` is whether something of
    /// the owner may say a fact of this kind.
    pub(super) fn waiting(
        &self,
        is_on: impl Fn(&str) -> bool,
        says: impl Fn(&str) -> bool,
    ) -> Vec<(&'static str, &'static [String])> {
        let idle = self.on().filter(|(one, _)| !one.needs.is_empty() && !one.needs.iter().any(|need| is_on(need)));
        let idle = idle.filter(|(one, _)| !one.shows.iter().any(|kind| says(kind)));
        idle.map(|(one, _)| (one.name.as_str(), one.needs.as_slice())).collect()
    }

    fn check(&self) -> Result<(), String> {
        if !themes::all().contains(&self.theme) {
            return Err(format!("{:?} is no theme. There are: {}", self.theme.name(), themes::names()));
        }
        for (name, placed) in &self.components {
            let one = components::all().iter().find(|one| one.name == *name);
            let own = match (one, &placed.draw) {
                (Some(one), None) => one.position,
                (None, Some(draw)) => {
                    components::named(name)
                        .and_then(|()| draw.check())
                        .map_err(|e| format!("[components.{name}] {e}"))?;
                    Some(DRAWN)
                }
                (Some(_), Some(_)) => {
                    return Err(format!(
                        "[components.{name}] has a look already. Give yours another name, or delete `draw`"
                    ));
                }
                (None, None) => {
                    let names: Vec<&str> = components::all().iter().map(|one| one.name.as_str()).collect();
                    let names = names.join(", ");
                    return Err(format!(
                        "[components.{name}] is no component. There are: {names}. Or give it a `draw`"
                    ));
                }
            };
            placed.position(own).map_err(|why| format!("[components.{name}] {why}"))?;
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
    fn a_component_is_on_with_its_table_and_is_where_the_owner_wants_it() {
        let shown = |text: &str| World::parse(text).unwrap().shown();
        assert_eq!(shown(""), []);
        let two = shown("[components.chat]\ny = 20\n[components.wires]");
        assert_eq!(two.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["wires", "chat"], "back to front");
        assert_eq!(two[0], Shown { name: "wires".into(), position: None, on: true, height: 100.0, draw: None });
        let own = components::all().iter().find(|one| one.name == "chat").unwrap().position.unwrap();
        assert_eq!(two[1].position, Some(Position { y: 20.0, ..own }));
        assert_eq!(shown("[components.chat]\nheight = 30")[0].height, own.height, "a smaller box has no smaller text");
        for (text, says) in [
            ("[components.char]", "[components.char] is no component. There are: caption, chat"),
            ("[components.wires]\nx = 3", "[components.wires] it fills the canvas"),
            ("[components.chat]\nx = 80", "[components.chat] `x` must be 0 or more"),
            ("[components.chat]\nleft = 80", "line 2: unknown field `left`"),
        ] {
            let why = World::parse(text).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
    }

    #[test]
    fn one_that_is_alone_is_only_for_a_page_that_asks_for_it() {
        let drawn = "[components.room]\nalone = true\ndraw = { shows = 'room', as = 'text', text = 'x' }";
        let world = World::parse(&format!("[components.chat]\nalone = true\n[components.wires]\n{drawn}")).unwrap();
        let on: Vec<_> = world.shown().into_iter().map(|one| (one.name, one.on)).collect();
        assert_eq!(on, [("wires".into(), true), ("chat".into(), false), ("room".into(), false)]);
        assert!(world.shows("message") && world.shows("room"), "somebody may look at it");
    }

    #[test]
    fn a_demo_has_every_component_and_knows_which_are_off() {
        let all = World::parse("[components.job-card]").unwrap().placeable();
        assert_eq!(all.len(), components::all().len());
        assert_eq!(all.iter().filter(|one| one.on).map(|one| one.name.as_str()).collect::<Vec<_>>(), ["job-card"]);
    }

    #[test]
    fn a_component_without_its_feature_is_named() {
        let world = World::parse("[components.job-card]\n[components.chat]\n[components.wires]").unwrap();
        let names = |on: &[&str]| {
            world.waiting(|name| on.contains(&name), |_| false).into_iter().map(|(name, _)| name).collect::<Vec<_>>()
        };
        assert_eq!(names(&[]), ["chat", "job-card"]);
        assert_eq!(names(&["task", "chat"]), Vec::<&str>::new(), "one of the two is enough");
    }

    #[test]
    fn the_shipped_file_turns_the_usual_ones_on() {
        let names: Vec<_> = World::shipped().shown().into_iter().map(|one| one.name).collect();
        assert_eq!(names, ["wires", "caption", "chat", "persona"]);
    }
}
