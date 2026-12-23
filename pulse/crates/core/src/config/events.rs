use super::{Config, Table};
use crate::cast::Who;
use pulse_wire::world::By;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Events {
    /// For every kind that does not set its own.
    pub who: Who,
    /// The file with the owner's lines, relative to this one.
    pub phrasebook: String,
    follow: Reaction,
    sub: Reaction,
    resub: Reaction,
    gift: Reaction,
    gifts: Reaction,
    raid: Reaction,
}

impl Default for Events {
    fn default() -> Self {
        let phrasebook = "phrasebook.toml".into();
        let [follow, sub, resub, gift, gifts, raid] = std::array::from_fn(|_| Reaction::default());
        Self { who: Who::default(), phrasebook, follow, sub, resub, gift, gifts, raid }
    }
}

/// What the owner set for one kind of event.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Reaction {
    pub(super) on: bool,
    /// Instead of the one for every kind.
    pub(super) who: Option<Who>,
    least: Option<u32>,
}

impl Default for Reaction {
    fn default() -> Self {
        Self { on: true, who: None, least: None }
    }
}

/// What happens on Twitch, the smallest news first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Alert {
    /// One new follower, or a crowd.
    Follow,
    Sub,
    Resub,
    Gift,
    Gifts,
    Raid,
}

impl Events {
    pub(super) fn by(who: Who) -> Self {
        Self { who, ..Self::default() }
    }

    /// Each with its table, and with its name as a trigger of an effect.
    pub(super) fn kinds(&self) -> [(&'static str, By, &Reaction); 6] {
        let Self { follow, sub, resub, gift, gifts, raid, .. } = self;
        [
            ("events.follow", By::Follow, follow),
            ("events.sub", By::Sub, sub),
            ("events.resub", By::Resub, resub),
            ("events.gift", By::Gift, gift),
            ("events.gifts", By::Gifts, gifts),
            ("events.raid", By::Raid, raid),
        ]
    }

    /// What is set for one kind, and who does those that do not say.
    fn set(&mut self, kind: Alert) -> (&mut Reaction, &mut Who) {
        let reaction = match kind {
            Alert::Follow => &mut self.follow,
            Alert::Sub => &mut self.sub,
            Alert::Resub => &mut self.resub,
            Alert::Gift => &mut self.gift,
            Alert::Gifts => &mut self.gifts,
            Alert::Raid => &mut self.raid,
        };
        (reaction, &mut self.who)
    }

    /// Whether anybody reacts to one of this size: months, gifts or viewers.
    pub fn reacts(&mut self, kind: Alert, size: u32) -> bool {
        let (set, _) = self.set(kind);
        set.on && set.least.is_none_or(|least| size >= least)
    }

    pub fn who(&mut self, kind: Alert) -> &mut Who {
        let (set, others) = self.set(kind);
        set.who.as_mut().unwrap_or(others)
    }
}

impl Table for Events {
    fn job(&self) -> Option<&Who> {
        Some(&self.who)
    }

    fn check(&self, _config: &Config) -> Result<(), String> {
        let sized = ["events.resub", "events.gifts", "events.raid"];
        match self.kinds().into_iter().find(|(kind, _, set)| set.least.is_some() && !sized.contains(kind)) {
            Some((kind, ..)) => {
                Err(format!("[{kind}] has no size, so delete its `least`. Only [{}] can have one", sized.join("], [")))
            }
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    const ENE: &str = "[persona.ene]\nname = 'Ene'\ncharacter = 'a tease'\n";

    #[test]
    fn each_kind_of_event_can_be_set_and_the_rest_stays_as_it_was() {
        let events = |more: &str| Config::parse(&format!("{ENE}[events]\n{more}")).map(|c| c.events.unwrap());
        let all = [Alert::Follow, Alert::Sub, Alert::Resub, Alert::Gift, Alert::Gifts, Alert::Raid];
        let mut plain = events("").unwrap();
        assert!(all.into_iter().all(|kind| plain.reacts(kind, 0)));
        let mut set = events("[events.follow]\non = false\n[events.raid]\nleast = 5\nwho = ['ene']").unwrap();
        assert_eq!(all.map(|kind| set.reacts(kind, 4)), [false, true, true, true, true, false]);
        assert!(set.reacts(Alert::Raid, 5) && !set.reacts(Alert::Follow, 300));
        assert_eq!((set.who(Alert::Raid).turn().as_deref(), set.who(Alert::Sub).turn()), (Some("ene"), None));

        for kind in ["follow", "sub", "gift"] {
            let why = events(&format!("[events.{kind}]\nleast = 5")).unwrap_err();
            assert!(why.contains(&format!("[events.{kind}] has no size")) && why.contains("[events.raid]"), "{why}");
        }
        assert!(events("[events.resub]\nleast = 2\n[events.gifts]\nleast = 5").is_ok());
        assert!(events("[events.follows]").unwrap_err().contains("expected one of"));
        assert!(events("[events.raid]\nleast = -1").is_err());
    }
}
