//! `pulse.toml`: what the owner decides. A table turns its feature on. What each node may
//! say and hear is not here, it is part of the node.

use crate::{
    cast::{Cast, Persona, Shared, Who, by_id},
    effects::{self, Effect},
    jobs::{GitHub, SessionTable, TaskTable},
    lint::lint,
    pass::{Pass, Passes},
    secret::{Secret, explain},
    viewers,
};
use pulse_wire::{stage::Theme, vote::Subject, world::By};
use serde::Deserialize;
use std::collections::BTreeMap;

pub const DEFAULT_BIND: &str = "127.0.0.1:7777";

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Loopback unless the owner asks for LAN access.
    #[serde(default = "default_bind")]
    pub bind: String,
    /// Extra browser origins that may open a socket, needed only for LAN access.
    #[serde(default)]
    pub origins: Vec<String>,
    /// `!theme` changes it until the hub restarts.
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub host: Host,
    #[serde(default)]
    pub claude: Claude,

    pub twitch: Option<Twitch>,
    pub chat: Option<Chat>,
    cast: Option<Shared>,
    #[serde(default, deserialize_with = "by_id")]
    persona: Vec<Persona>,
    pub reader: Option<Reader>,
    pub idle: Option<Idle>,
    pub events: Option<Events>,
    pub world: Option<World>,
    pub vote: Option<Vote>,
    pub hints: Option<Hints>,
    pub mic: Option<Mic>,
    pub digest: Option<Digest>,
    pub responder: Option<Responder>,
    pub huddle: Option<Huddle>,
    pub github: Option<GitHub>,
    pub session: Option<SessionTable>,
    pub task: Option<TaskTable>,
    /// Viewers see what the model features think about and use.
    pub backstage: Option<Plain>,
    pub desk: Option<Desk>,

    /// Programs outside the hub that may join it, each with a key.
    #[serde(default, rename = "pass")]
    passes: Vec<Pass>,
}

/// A feature with nothing to set.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plain {}

/// The line over the picture, a bird for each message, and what can happen there.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct World {
    /// By the names in `world/effects.toml`.
    effects: BTreeMap<String, Allowed>,
    /// From the end of an effect that a viewer brought until the next one of any viewer.
    pub viewers_rest_seconds: u64,
    /// Only the demo sets it.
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
    /// Those that are on, each with who may bring it here.
    fn effects(&self) -> Vec<Effect> {
        let mut effects = effects::all().to_vec();
        effects.retain_mut(|effect| {
            effect.seconds = effect.seconds.min(self.most_effect_seconds.unwrap_or(u64::MAX));
            let Some(set) = self.effects.get(&effect.name) else { return true };
            effect.by = set.by.clone().unwrap_or(std::mem::take(&mut effect.by));
            set.on
        });
        effects
    }

    fn check(&self) -> Result<(), String> {
        let names: Vec<&str> = effects::all().iter().map(|effect| effect.name.as_str()).collect();
        match self.effects.keys().find(|name| !names.contains(&name.as_str())) {
            Some(name) => Err(format!("[world.effects.{name}] is no effect. There are: {}", names.join(", "))),
            None => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Chat {
    /// Messages on screen at once. A newer one takes the oldest down.
    pub lines: usize,
    pub seconds: u64,
}

impl Default for Chat {
    fn default() -> Self {
        Self { lines: Self::MOST_LINES, seconds: 8 }
    }
}

impl Chat {
    /// As many as fit in the area when each is as long as it can be.
    const MOST_LINES: usize = 8;

    fn check(&self) -> Result<(), String> {
        if !(1..=Self::MOST_LINES).contains(&self.lines) || self.seconds < 1 {
            return Err(format!("[chat] `lines` must be 1 to {}, and `seconds` at least 1", Self::MOST_LINES));
        }
        Ok(())
    }
}

/// A window for the viewer's question she works on.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Desk {
    /// The least time from the end of one window to the next. A question within it is only answered.
    pub cooldown_seconds: u64,
}

/// The models that a feature may use. A closed list, because the spend cap needs a price.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    #[default]
    Opus,
    Sonnet,
    Haiku,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Digest {
    /// Who says the recaps, and who puts chat's questions to the host.
    pub who: Who,
    pub model: Model,
    /// A recap this often when chat has moved. Zero is only on `!digest`.
    pub every_minutes: u64,
    /// The least new messages worth a recap on the timer.
    pub min_messages: usize,
    /// Whether she puts chat's open questions to the host.
    pub ask: bool,
    /// The least time between two of those questions.
    pub ask_every_minutes: u64,
    /// Whether she remembers earlier streams, in `cache/memory`.
    pub remember: bool,
    /// Who tidies up a day of the memory. Nobody waits for it, and what it drops is gone.
    pub tidy_model: Model,
    /// The most to spend in any 24 hours.
    pub max_usd: f64,
}

impl Default for Digest {
    fn default() -> Self {
        Self {
            who: Who::default(),
            // Somebody waits for it, or it is simple.
            model: Model::Haiku,
            every_minutes: 10,
            min_messages: 8,
            ask: true,
            ask_every_minutes: 4,
            remember: true,
            tidy_model: Model::Sonnet,
            max_usd: 0.5,
        }
    }
}

/// The programs that listen to the host. Each is a program and its arguments.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mic {
    /// Prints the path of a WAV file for each thing said.
    pub record: Vec<String>,
    /// A program to keep running for `transcribe` to ask. Its input closes when the hub ends.
    pub server: Vec<String>,
    /// Gets that path as its last argument, or in place of `{wav}`, and prints what was said.
    pub transcribe: Vec<String>,
    /// Whether an open mic acts only on a line with the name of a persona. A held key needs none.
    pub needs_name: bool,
    /// Whether viewers see what the host says.
    pub captions: bool,
}

impl Default for Mic {
    /// Our own scripts, from the folder of `pulse.toml`. They need Windows and no download.
    fn default() -> Self {
        let script = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File"];
        let run = |args: &[&str]| script.iter().chain(args).map(|arg| arg.to_string()).collect();
        Self {
            record: run(&["listen.ps1", "-HoldKey", "F9", "-OpenKey", "F10"]),
            server: vec![],
            transcribe: run(&["transcribe.ps1"]),
            needs_name: true,
            captions: true,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Claude {
    /// Without one, nothing is ever sent.
    pub api_key: Secret,
}

/// Answering viewers who speak to the persona.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Responder {
    pub model: Model,
    /// The least time between two calls.
    pub gap_seconds: u64,
    pub viewer_gap_seconds: u64,
    pub max_usd: f64,
}

impl Default for Responder {
    fn default() -> Self {
        Self { model: Model::Haiku, gap_seconds: 30, viewer_gap_seconds: 120, max_usd: 0.5 }
    }
}

/// The personas put their heads together about what has happened.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Huddle {
    pub model: Model,
    /// The least time between two. The host may ask for one sooner.
    pub gap_minutes: u64,
    pub max_usd: f64,
}

impl Default for Huddle {
    fn default() -> Self {
        // Nobody waits for it.
        Self { model: Model::Sonnet, gap_minutes: 15, max_usd: 0.5 }
    }
}

/// The one person allowed to command the persona.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Host {
    /// Twitch `user_id`. A login can be renamed, an id cannot.
    #[serde(default)]
    pub user_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Twitch {
    /// Channel login, without `#`.
    pub channel: String,
    /// Of the app that the owner registered on dev.twitch.tv, for new followers. It is public.
    #[serde(default)]
    client_id: String,
}

impl Twitch {
    /// Nothing without one, and then there is no login and no news of followers.
    pub fn client_id(&self) -> Option<&str> {
        Some(self.client_id.as_str()).filter(|id| !id.is_empty())
    }
}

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

impl Vote {
    fn check(&self) -> Result<(), String> {
        if self.about.is_empty() {
            return Err("[vote] `about` needs \"weather\" or \"theme\"".into());
        }
        if self.seconds < 10 || self.min_voters < 1 || self.show_seconds < 1 {
            return Err("[vote] `seconds` must be at least 10, `min_voters` and `show_seconds` at least 1".into());
        }
        Ok(())
    }
}

/// Viewers are told what they can do.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Hints {
    /// The next one this long after the last, if chat is active.
    pub every_minutes: u64,
}

impl Default for Hints {
    fn default() -> Self {
        Self { every_minutes: 10 }
    }
}

/// She reads chat aloud when she is free.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Reader {
    pub who: Who,
    /// Reads once this many fit messages arrived. Zero is only on `!read`.
    pub every: u64,
    /// The least time between two messages read unasked.
    pub gap_seconds: u64,
    /// The same viewer is not read unasked again within this.
    pub viewer_gap_seconds: u64,
}

impl Default for Reader {
    fn default() -> Self {
        Self { who: Who::default(), every: 1, gap_seconds: 10, viewer_gap_seconds: 20 }
    }
}

impl Reader {
    /// The mouth takes one read this often, so a line offered sooner would be lost.
    const LEAST_GAP: u64 = 10;

    fn check(&self) -> Result<(), String> {
        if self.gap_seconds < Self::LEAST_GAP {
            return Err(format!("[reader] `gap_seconds` must be at least {}", Self::LEAST_GAP));
        }
        Ok(())
    }
}

/// She says a host-written line when it has been quiet.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Idle {
    pub who: Who,
    /// The lines, relative to this file.
    pub phrasebook: String,
    pub seconds: u64,
}

impl Default for Idle {
    fn default() -> Self {
        Self { who: Who::default(), phrasebook: "phrasebook.toml".into(), seconds: 90 }
    }
}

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
struct Reaction {
    on: bool,
    /// Instead of the one for every kind.
    who: Option<Who>,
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
    /// Each with its table, and with its name as a trigger of an effect.
    fn kinds(&self) -> [(&'static str, By, &Reaction); 6] {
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

    fn check(&self) -> Result<(), String> {
        let sized = ["events.resub", "events.gifts", "events.raid"];
        match self.kinds().into_iter().find(|(kind, _, set)| set.least.is_some() && !sized.contains(kind)) {
            Some((kind, ..)) => {
                Err(format!("[{kind}] has no size, so delete its `least`. Only [{}] can have one", sized.join("], [")))
            }
            None => Ok(()),
        }
    }
}

fn default_bind() -> String {
    DEFAULT_BIND.into()
}

impl Config {
    /// What an open hub runs without a file.
    pub fn open() -> Self {
        let somebody = Persona::new("pulse", "Pulse", "a cheerful companion on screen during a livestream.");
        Self { bind: DEFAULT_BIND.into(), chat: Some(Chat::default()), persona: vec![somebody], ..Self::default() }
    }

    /// Only the address and the look of the owner's file are left. Every key and program is dropped here, so
    /// add no table that reaches outside or writes a file.
    pub fn demo(owners: Self) -> Self {
        let Self { bind, origins, theme, chat, cast, mut persona, .. } = owners;
        if persona.is_empty() {
            persona = Self::open().persona;
        }
        persona.iter_mut().for_each(|persona| persona.voice = None);
        // Everybody has a turn, so that each picture is seen.
        let who = Who::from(persona.iter().map(|persona| persona.id.clone()).collect::<Vec<_>>());
        // Only on `!vote`, and never on the theme, which is the owner's.
        let vote =
            Vote { about: vec![Subject::Weather], every_minutes: 0, seconds: 20, show_seconds: 8, ..Vote::default() };
        Self {
            bind,
            origins,
            theme,
            chat: Some(chat.unwrap_or_default()),
            cast,
            persona,
            events: Some(Events { who: who.clone(), ..Events::default() }),
            // As short as a long effect can be, so that all of them fit in a round.
            world: Some(World { most_effect_seconds: Some(effects::LONG_SECONDS), ..World::default() }),
            vote: Some(Vote { who, ..vote }),
            hints: Some(Hints { every_minutes: 1 }),
            backstage: Some(Plain {}),
            desk: Some(Desk::default()),
            ..Self::default()
        }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let config: Self = toml::from_str(text).map_err(|e| explain(text, &e))?;
        config.check()?;
        Ok(config)
    }

    pub fn cast(&self) -> Result<Option<Cast>, String> {
        let shared = self.cast.clone().unwrap_or_default();
        if self.persona.is_empty() { Ok(None) } else { Cast::new(shared, self.persona.clone()).map(Some) }
    }

    /// What can happen in the world. Nothing without `[world]`.
    pub fn effects(&self) -> Vec<Effect> {
        self.world.as_ref().map(World::effects).unwrap_or_default()
    }

    /// One line about what is off in `[events]` and still brings an effect. That is allowed, but it surprises.
    pub fn off_but_seen(&self) -> Option<String> {
        let effects = self.effects();
        let off = self.events.iter().flat_map(Events::kinds).filter(|(.., set)| !set.on);
        let seen: Vec<_> = off
            .filter_map(|(table, by, _)| {
                let brings: Vec<_> = effects::open_to(&effects, by).iter().map(|e| format!("`{}`", e.name)).collect();
                (!brings.is_empty()).then(|| format!("[{table}] brings {}", brings.join(" and ")))
            })
            .collect();
        let where_to = "To stop an effect, leave the event out of `by` in [world.effects.<name>]";
        (!seen.is_empty()).then(|| format!("off in [events], but still seen: {}. {where_to}", seen.join(", ")))
    }

    /// The answers of a vote on the weather. Nothing if there are not two to choose from.
    pub fn weathers(&self) -> Vec<Effect> {
        Some(effects::open_to(&self.effects(), By::Vote)).filter(|found| found.len() > 1).unwrap_or_default()
    }

    /// Nobody can have a job who is not on stream.
    fn check_who(&self) -> Result<(), String> {
        let jobs = [
            ("reader", self.reader.as_ref().map(|t| &t.who)),
            ("idle", self.idle.as_ref().map(|t| &t.who)),
            ("events", self.events.as_ref().map(|t| &t.who)),
            ("vote", self.vote.as_ref().map(|t| &t.who)),
            ("digest", self.digest.as_ref().map(|t| &t.who)),
            ("session", self.session.as_ref().map(|t| &t.who)),
            ("task", self.task.as_ref().map(|t| &t.who)),
        ];
        let alerts = self.events.iter().flat_map(Events::kinds).map(|(table, _, set)| (table, set.who.as_ref()));
        let mut jobs = jobs.into_iter().chain(alerts).filter_map(|(table, who)| Some((table, who?)));
        jobs.try_for_each(|(table, who)| who.check(&self.persona).map_err(|why| format!("[{table}] {why}")))
    }

    /// Each feature with what it cannot work without, so a missing piece stops the hub
    /// instead of leaving the feature silent.
    fn check(&self) -> Result<(), String> {
        let (she, key) = (!self.persona.is_empty(), self.claude.api_key.reveal().is_some());
        let features = [
            ("twitch", self.twitch.is_some(), true, true),
            ("chat", self.chat.is_some(), true, true),
            ("persona", she, true, true),
            ("cast", self.cast.is_some(), she, true),
            ("reader", self.reader.is_some(), she, true),
            ("idle", self.idle.is_some(), she, true),
            ("events", self.events.is_some(), she, true),
            ("world", self.world.is_some(), true, true),
            ("vote", self.vote.is_some(), true, true),
            ("hints", self.hints.is_some(), true, true),
            ("mic", self.mic.is_some(), she, true),
            ("digest", self.digest.is_some(), she, key),
            ("responder", self.responder.is_some(), she, key),
            ("huddle", self.huddle.is_some(), she, key),
            ("session", self.session.is_some(), she, key),
            ("task", self.task.is_some(), she, true),
            ("backstage", self.backstage.is_some(), true, true),
            ("desk", self.desk.is_some(), she, true),
        ];
        for (name, on, persona, key) in features {
            if on && !persona {
                return Err(format!("[{name}] needs a persona: add a table [persona.<id>], see pulse.example.toml"));
            }
            if on && !key {
                return Err(format!("[{name}] needs `api_key` under [claude]"));
            }
        }
        if self.desk.is_some() && self.responder.is_none() {
            return Err("[desk] needs [responder], which answers the questions that its window shows".into());
        }
        if self.passes.is_empty() && !features.iter().any(|(_, on, ..)| *on) {
            return Err("nothing is turned on: add [twitch] and [chat], see pulse.example.toml".into());
        }
        if self.twitch.as_ref().is_some_and(|t| t.channel.is_empty()) {
            return Err("set `channel` under [twitch]".into());
        }
        if self.twitch.as_ref().is_some_and(|t| !t.client_id.chars().all(|c| c.is_ascii_alphanumeric())) {
            return Err("[twitch] `client_id` must be only the Client ID of your app on dev.twitch.tv".into());
        }
        if self.huddle.is_some() {
            if self.persona.len() < 2 {
                return Err("[huddle] needs two personas or more: add another table [persona.<id>]".into());
            }
            if !self.digest.as_ref().is_some_and(|digest| digest.remember) {
                return Err("[huddle] needs [digest] with `remember`, because it builds on what they remember".into());
            }
        }
        self.cast()?;
        self.check_who()?;
        if let Some(chat) = &self.chat {
            chat.check()?;
        }
        if let Some(events) = &self.events {
            events.check()?;
        }
        if let Some(world) = &self.world {
            world.check()?;
        }
        if let Some(reader) = &self.reader {
            reader.check()?;
        }
        if self.digest.as_ref().is_some_and(|d| d.ask_every_minutes < 1) {
            return Err("[digest] `ask_every_minutes` must be at least 1. For no questions, use `ask = false`".into());
        }
        if let Some(vote) = &self.vote {
            vote.check()?;
            if !vote.about.contains(&Subject::Theme) && self.weathers().is_empty() {
                return Err(
                    "[vote] about the weather needs [world], with two effects or more that chat may bring".into()
                );
            }
        }
        if let Some(hints) = &self.hints {
            if hints.every_minutes < 1 {
                return Err("[hints] `every_minutes` must be at least 1. For no hints, delete the table".into());
            }
            let votes = self.vote.as_ref().is_some_and(|vote| vote.every_minutes > 0);
            if !votes && viewers::can(self).is_empty() {
                return Err("[hints] has nothing to tell viewers: turn on [responder], [reader] with a voice, \
                            [digest], [vote] or [world]"
                    .into());
            }
        }
        let github = |table| {
            self.github
                .as_ref()
                .ok_or(format!("[{table}] needs a table [github] with `repo` and `base`, see docs/github.md"))
        };
        if let Some(session) = &self.session {
            github("session")?;
            session.check()?;
        }
        if let Some(task) = &self.task {
            task.check(github("task")?)?;
        }
        if let Some(pass) = self.passes.iter().find(|p| p.key.as_ref().and_then(Secret::reveal).is_none()) {
            return Err(format!("the [[pass]] for {} needs a `key`", pass.who));
        }
        lint(&self.passes)
    }

    /// The password a separate node process presents when it joins as `who`.
    pub fn key(&self, who: &str) -> Option<&str> {
        self.passes.iter().find(|p| p.who == who)?.key.as_ref()?.reveal()
    }

    pub fn passes(&self) -> Passes {
        Passes::new(self.passes.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENE: &str = "[persona.ene]\nname = 'Ene'\ncharacter = 'a tease'\n";
    const KAZ: &str = "[persona.kaz]\nname = 'Kaz'\ncharacter = 'a robot'\n";
    const ONE: &str = "[[pass]]\nwho = 'twitch'\nkey = 'k'\nsay = ['twitch.**']\n";

    #[test]
    fn reads_passes_and_defaults_to_loopback() {
        let c = Config::parse(ONE).unwrap();
        assert_eq!(c.bind, DEFAULT_BIND);
        assert!(c.passes().check("twitch", Some("k")).is_some());
        assert!(c.passes().check("twitch", Some("other")).is_none());
        assert!(c.passes().check("twitch", None).is_none());
        assert_eq!((c.key("twitch"), c.key("nobody")), (Some("k"), None));
    }

    #[test]
    fn a_broken_file_never_shows_a_key() {
        let broken = [
            ("a missing quote", "[claude]\napi_key = \"FAKE-KEY\n", "line 2"),
            ("no quotes", "[claude]\napi_key = FAKE-KEY\n", "line 2"),
            ("an unknown table", "[chat]\n[errand]\nrepo = \"FAKE-KEY\"\n", "line 2: unknown field `errand`"),
            ("a persona without an id", "[persona]\nname = \"FAKE-KEY\"\n", "line 2: expected"),
            ("a misspelled field", "[claude]\napi_kye = \"FAKE-KEY\"\n", "api_kye"),
            ("the wrong field", "[responder]\nmax_usd = \"FAKE-KEY\"\n", "line 2: expected"),
            ("a closed list", "[responder]\nmodel = \"FAKE-KEY\"\n", "opus"),
            ("the wrong place", "claude = \"FAKE-KEY\"\n", "line 1: expected"),
            ("a rate", "[[pass]]\nwho = \"x\"\nrate = \"FAKE-KEY\"\n", "20/s"),
            ("a trailing word", "[claude]\napi_key = \"FAKE-KEY\" x\n", "line 2"),
            ("twice", "[claude]\napi_key = \"FAKE-KEY\"\napi_key = \"FAKE-KEY\"\n", "line 3"),
        ];
        for (what, text, says) in broken {
            let why = Config::parse(text).unwrap_err();
            assert!(!why.contains("FAKE") && why.contains(says), "{what}: {why}");
        }
    }

    #[test]
    fn printing_a_config_shows_no_key() {
        let text = "claude = { api_key = 'FAKE-1' }\ngithub = { github_token = 'FAKE-2', repo = 'r', base = 'b' }\nsession = { agents = { coder = { description = 'x' } } }\npersona = { ene = { name = 'Ene', character = 'x' } }\n\
                    pass = [{ who = 'x', key = 'FAKE-3' }]";
        let config = Config::parse(text).unwrap();
        assert_eq!(config.claude.api_key.reveal(), Some("FAKE-1"));
        assert!(!format!("{config:?}").contains("FAKE"));
    }

    #[test]
    fn a_table_turns_a_feature_on_with_its_defaults() {
        let c = Config::parse(&format!("{ENE}[reader]\n[idle]\nseconds = 5\n")).unwrap();
        assert_eq!(c.reader.unwrap().every, 1);
        let idle = c.idle.unwrap();
        assert_eq!((idle.phrasebook.as_str(), idle.seconds), ("phrasebook.toml", 5));
        assert!(c.events.is_none() && c.chat.is_none());
    }

    #[test]
    fn what_somebody_waits_for_is_made_by_haiku_unless_the_file_says_otherwise() {
        let models = |set: &str| {
            let c =
                Config::parse(&format!("{ENE}[claude]\napi_key = 'k'\n[responder]\n{set}\n[digest]\n{set}")).unwrap();
            (c.responder.unwrap().model, c.digest.unwrap().model)
        };
        assert_eq!(models(""), (Model::Haiku, Model::Haiku));
        assert_eq!(models("model = 'opus'"), (Model::Opus, Model::Opus));
    }

    #[test]
    fn claude_stays_off_the_stream_unless_backstage_is_on() {
        assert!(Config::parse("[chat]").unwrap().backstage.is_none());
        assert!(Config::open().backstage.is_none());
        assert!(Config::parse("[backstage]").unwrap().backstage.is_some(), "it needs nothing else");
        assert!(Config::parse("[backstage]\nmoney = false").unwrap_err().contains("money"));
    }

    #[test]
    fn a_desk_needs_somebody_who_answers_and_rests_only_if_told() {
        let claude = format!("{ENE}[claude]\napi_key = 'k'\n");
        let rest = |more: &str| {
            Config::parse(&format!("{claude}[responder]\n[desk]\n{more}")).unwrap().desk.unwrap().cooldown_seconds
        };
        assert_eq!((rest(""), rest("cooldown_seconds = 90")), (0, 90));
        assert!(Config::parse(&format!("{claude}[desk]")).unwrap_err().contains("[responder]"));
        assert!(Config::parse(&format!("{claude}[responder]\n[desk]\nwindows = 3")).is_err());
    }

    #[test]
    fn a_mic_shows_captions_and_needs_a_name_unless_told() {
        let mic = |more: &str| Config::parse(&format!("{ENE}[mic]\n{more}")).unwrap().mic.unwrap();
        assert!(mic("").needs_name && mic("").captions);
        assert!(!mic("needs_name = false").needs_name && !mic("captions = false").captions);
    }

    #[test]
    fn personas_have_the_same_table_and_share_the_rest() {
        let voice =
            "voice = { command = ['v'] }\nnames = ['cass']\nlanguages = ['Spanish']\navatar = { sad = 'x.png' }\n";
        let shared = "[cast]\nmain = 'kaz'\ndeny = ['x']\nmedia = 'm'\n";
        let cast = Config::parse(&format!("{shared}{ENE}{voice}{KAZ}")).unwrap().cast().unwrap().unwrap();
        let ids: Vec<&str> = cast.personas().iter().map(|persona| persona.id.as_str()).collect();
        assert_eq!((ids, cast.main().id.as_str()), (vec!["ene", "kaz"], "kaz"));
        assert!(cast.personas()[0].voice.is_some() && cast.main().voice.is_none());
        assert_eq!((cast.deny.as_slice(), cast.media.as_deref()), (["x".to_string()].as_slice(), Some("m")));

        let alone = Config::parse(ENE).unwrap().cast().unwrap().unwrap();
        assert_eq!(alone.main().id, "ene", "nobody else could be meant");
        assert!(Config::parse("[chat]").unwrap().cast().unwrap().is_none());
    }

    #[test]
    fn a_cast_that_cannot_work_is_refused() {
        let main = "[cast]\nmain = 'ene'\n";
        for (text, says) in [
            (main.to_string(), "[cast] needs a persona"),
            (format!("{ENE}{KAZ}"), "[cast] `main` must be one of these: ene, kaz"),
            (format!("[cast]\nmain = 'FAKE'\n{ENE}{KAZ}"), "[cast] `main` must be one of these: ene, kaz"),
            (format!("{main}{ENE}avatar = {{ neutral = 'x.png' }}"), "[persona.ene] avatar needs `media` under [cast]"),
            (format!("{main}{ENE}names = ['K.A.Z.']\n{KAZ}"), "[persona.kaz] is called \"Kaz\", and so is ene"),
            (format!("{ENE}names = ['!']"), "needs a letter"),
            (ENE.replace("'Ene'", "' !'"), "needs a letter"),
            (ENE.replace("'a tease'", "' '"), "[persona.ene] `character` is empty"),
            (ENE.replace(".ene", ".Ene"), "one word in small letters"),
            ("[persona.ene]\nname = 'Ene'".into(), "missing field `character`"),
            (format!("{ENE}mood = 'FAKE'"), "unknown field `mood`"),
        ] {
            let why = Config::parse(&text).unwrap_err();
            assert!(why.contains(says) && !why.contains("FAKE"), "{text:?}: {why}");
        }
    }

    #[test]
    fn any_persona_can_have_any_job_and_nobody_else_can() {
        let github = "[github]\nrepo = 'https://github.com/o/r'\nbase = 'b'\n";
        let personas = format!("[claude]\napi_key = 'k'\n{github}[cast]\nmain = 'ene'\n{ENE}{KAZ}");
        let session = "[session]\nagents = { coder = { description = 'x' } }";
        let task = "[task]\nroutine = 'trig_1'\nroutine_token = 't'";
        let vote = "[vote]\nabout = ['theme']";
        for job in ["[reader]", "[idle]", "[events]", "[events.raid]", vote, "[digest]", session, task] {
            let with = |who: &str| Config::parse(&format!("{personas}{job}\nwho = {who}"));
            with("['kaz', 'ene']").unwrap();
            with("[]").unwrap();
            let why = with("['ene', 'FAKE']").unwrap_err();
            let table = job.lines().next().unwrap();
            assert_eq!(why, format!("{table} `who`: number 2 is not on stream. You have: ene, kaz"));
        }
        assert!(Config::parse("[vote]\nabout = ['theme']\nwho = ['ene']").unwrap_err().contains("You have: nobody"));
    }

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
    fn an_event_that_is_off_and_still_brings_an_effect_is_told() {
        let told = |more: &str| Config::parse(&format!("{ENE}{more}")).unwrap().off_but_seen();
        let off = "[events.follow]\non = false\n[events.raid]\non = false\n";
        let says = told(&format!("[world]\n{off}")).unwrap();
        for part in ["[events.follow] brings `spark`", "[events.raid] brings `fireworks`", "[world.effects.<name>]"] {
            assert!(says.contains(part), "{says}");
        }
        assert!(!says.contains("events.sub") && !says.contains('\n'), "{says}");
        let both = told(&format!("[world.effects.rain]\nby = ['raid']\n{off}")).unwrap();
        assert!(both.contains("[events.raid] brings `rain` and `fireworks`"), "{both}");

        let quiet = "[world.effects.spark]\nby = ['host']\n[world.effects.fireworks]\non = false\n";
        for nothing in ["[world]", "[world]\n[events]", off, &format!("{quiet}{off}")] {
            assert_eq!(told(nothing), None, "{nothing}");
        }
    }

    #[test]
    fn a_feature_missing_something_is_refused_by_name() {
        let alone = [
            ("", "nothing is turned on"),
            ("[chta]", "chta"),
            ("[chat]\nrows = 3", "rows"),
            ("[chat]\nlines = 0", "1 to 8"),
            ("[chat]\nlines = 9", "1 to 8"),
            ("[chat]\nseconds = 0", "at least 1"),
            ("[vote]\nshow_seconds = 0", "`show_seconds` at least 1"),
            ("[reader]", "[reader] needs a persona"),
            ("[events]", "[events] needs a persona"),
            ("[mic]\nrecord = []\ntranscribe = []", "[mic] needs a persona"),
            ("[twitch]\nchannel = ''", "channel"),
            ("[twitch]\nchannel = 'c'\nclient_id = 'https://dev.twitch.tv/x'", "only the Client ID"),
            ("[vote]\nabout = ['weather']", "needs [world]"),
            ("[vote]\nabout = ['scene']", "expected `weather` or `theme`"),
            ("[vote]\nabout = []", "`about` needs"),
            ("[vote]\nmin_voters = 0", "at least 1"),
            ("[hints]", "nothing to tell"),
            ("[vote]\nabout = ['theme']\nevery_minutes = 0\n[hints]", "nothing to tell"),
            ("[world]\n[hints]\nevery_minutes = 0", "at least 1"),
            ("[[pass]]\nwho = 'x'", "the [[pass]] for x needs a `key`"),
            ("[[pass]]\nwho = 'x'\nkey = ''", "needs a `key`"),
        ];
        let with_a_persona = [
            ("[reader]\ngap_seconds = 9", "at least 10"),
            ("[digest]\nask_every_minutes = 0\n[claude]\napi_key = 'k'", "`ask = false`"),
            ("[responder]", "[responder] needs `api_key`"),
            ("[digest]\n[claude]\napi_key = ''", "[digest] needs `api_key`"),
            ("[huddle]", "[huddle] needs `api_key`"),
            ("[huddle]\n[claude]\napi_key = 'k'", "[huddle] needs two personas"),
            (
                "[huddle]\n[digest]\nremember = false\n[claude]\napi_key = 'k'\n[persona.kaz]\nname = 'Kaz'\n\
                 character = 'x'\n[cast]\nmain = 'ene'",
                "[huddle] needs [digest] with `remember`",
            ),
        ];
        let alone = alone.map(|(text, says)| (text.to_string(), says));
        let with_a_persona = with_a_persona.map(|(text, says)| (format!("{ENE}{text}"), says));
        for (text, says) in alone.into_iter().chain(with_a_persona) {
            let why = Config::parse(&text).unwrap_err();
            assert!(why.contains(says), "{text:?}: {why}");
        }
    }

    #[test]
    fn a_theme_is_one_line_and_only_a_known_name() {
        assert_eq!(Config::parse("[chat]").unwrap().theme, Theme::Plain);
        assert_eq!(Config::parse("theme = 'signal-ghost'\n[chat]").unwrap().theme, Theme::SignalGhost);
        let why = Config::parse("theme = '../x'\n[chat]").unwrap_err();
        assert!(why.contains("amber-terminal"), "{why}");
    }

    #[test]
    fn a_built_in_node_brings_its_own_pass() {
        let mut passes = Config::parse(ONE).unwrap().passes();
        let brings = |who: &str, topic: &str| Pass { who: who.into(), say: vec![topic.into()], ..Default::default() };
        assert!(passes.admit(brings("twitch", "x.y")).unwrap_err().contains("delete the [[pass]] for twitch"));
        assert!(
            passes.admit(brings("other", "twitch.chat")).unwrap_err().contains("only one pass may say twitch.chat")
        );
        passes.admit(brings("desk", "stage.put")).unwrap();
        assert!(passes.named("desk").is_some());
        assert!(passes.check("desk", None).is_none(), "nobody can join as it from outside");
    }

    #[test]
    fn reserved_topics_have_at_most_one_sayer() {
        for topic in
            ["twitch.chat", "host.cmd", "persona.speak", "persona.done", "vote.open", "vote.result", "vote.soon"]
        {
            let two = format!(
                "pass = [{{ who = 'a', key = 'k', say = ['{topic}'] }}, {{ who = 'b', key = 'k', say = ['**'] }}]"
            );
            let why = Config::parse(&two).unwrap_err();
            assert!(why.contains(topic) && why.contains("a, b"), "{why}");
        }
    }
}
