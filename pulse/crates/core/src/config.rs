//! `pulse.toml`: what the owner decides. A table turns its feature on. What each node may
//! say and hear is not here, it is part of the node.

use crate::{
    cast::{Cast, Persona, Shared, Who, by_id},
    lint::lint,
    moved::moved,
    pass::{Pass, Passes},
    secret::{Secret, explain},
    viewers,
};
use pulse_wire::{stage::Theme, vote::Subject};
use serde::{Deserialize, Serialize};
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
    /// How the overlay looks. `!theme` changes it until the hub restarts.
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub host: Host,
    #[serde(default)]
    pub claude: Claude,

    pub twitch: Option<Twitch>,
    pub chat: Option<Chat>,
    /// What all personas share.
    cast: Option<Shared>,
    /// Everybody on stream, by a short name of the owner's choice.
    #[serde(default, deserialize_with = "by_id")]
    persona: Vec<Persona>,
    pub reader: Option<Reader>,
    pub idle: Option<Idle>,
    pub events: Option<Events>,
    pub ambiance: Option<Plain>,
    pub lens: Option<Plain>,
    pub vote: Option<Vote>,
    pub hints: Option<Hints>,
    pub mic: Option<Mic>,
    pub digest: Option<Digest>,
    pub responder: Option<Responder>,
    pub banter: Option<Banter>,
    pub errand: Option<Errand>,
    /// Viewers see what the model features think about and use.
    pub backstage: Option<Plain>,
    /// A viewer's question has a window while she works on it.
    pub desk: Option<Desk>,

    /// Programs outside the hub that may join it, each with a key.
    #[serde(default, rename = "pass")]
    passes: Vec<Pass>,
}

/// A feature with nothing to set.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plain {}

/// Recent chat on screen.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Chat {
    /// Messages on screen at once. A newer one takes the oldest down.
    pub lines: usize,
    /// How long a message stays, if no newer one takes its place.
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
#[serde(deny_unknown_fields)]
pub struct Mic {
    /// Prints the path of a WAV file for each thing said.
    pub record: Vec<String>,
    /// A program to keep running for `transcribe` to ask. Its input closes when the hub ends.
    pub server: Option<Vec<String>>,
    /// Gets that path as its last argument, or in place of `{wav}`, and prints what was said.
    pub transcribe: Vec<String>,
    /// Whether an open mic acts only on a line with the name of a persona. A held key needs none.
    #[serde(default = "yes")]
    pub needs_name: bool,
    /// Whether viewers see what the host says.
    #[serde(default = "yes")]
    pub captions: bool,
}

/// Jobs the host hands to cloud agents, which work on one GitHub repository.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Errand {
    /// Who tells the host and viewers about one, from its code to its result.
    #[serde(default)]
    pub who: Who,
    /// A fine-grained token for that repository only.
    #[serde(default)]
    pub github_token: Secret,
    /// The id of a routine on claude.ai, `trig_...`, which does errands on the owner's subscription.
    #[serde(default)]
    pub routine: Option<String>,
    /// Fires that routine and nothing else.
    #[serde(default)]
    pub routine_token: Secret,
    /// For every agent that does not set its own. See [`Errand::runs_on`].
    #[serde(default)]
    runs_on: Option<RunsOn>,
    /// `https://github.com/owner/name`
    pub repo: String,
    /// The branch they start from, and open pull requests into.
    pub base: String,
    /// Used by every agent that does not set its own.
    #[serde(default)]
    pub model: Model,
    #[serde(default)]
    pub effort: Option<Effort>,
    /// Whether one starts only after the host repeats a code.
    #[serde(default = "yes")]
    pub confirm: bool,
    /// The most one errand may spend.
    #[serde(default = "default_errand_usd")]
    pub max_usd: f64,
    /// The most all errands may spend in any 24 hours.
    #[serde(default = "default_errand_day_usd")]
    pub max_usd_per_day: f64,
    /// Whether viewers see and hear the goal, the questions and the result.
    #[serde(default = "yes")]
    pub on_stream: bool,
    /// Whether viewers see the agent's whole report, and she knows it. Secrets are left out.
    /// Nothing without `on_stream`.
    #[serde(default = "yes")]
    pub full_report: bool,
    /// The least time the result stays on screen. A long report stays until it has been read.
    #[serde(default = "default_show_seconds")]
    pub show_seconds: u64,
    /// Who can be sent, by the name the host says.
    #[serde(default)]
    pub agents: BTreeMap<String, Agent>,
}
fn default_errand_usd() -> f64 {
    5.0
}
fn default_errand_day_usd() -> f64 {
    10.0
}
fn default_show_seconds() -> u64 {
    60
}
fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Agent {
    /// What it is for. An errand that names nobody goes to the one whose description fits.
    pub description: String,
    /// How it should work.
    #[serde(default)]
    pub instructions: String,
    /// Folders with a `SKILL.md`, or Anthropic's own `pdf`, `docx`, `xlsx` and `pptx`.
    #[serde(default)]
    pub skills: Vec<String>,
    /// What it may open on GitHub.
    #[serde(default = "opens_both")]
    pub opens: Vec<Opens>,
    runs_on: Option<RunsOn>,
    pub model: Option<Model>,
    pub effort: Option<Effort>,
    pub max_usd: Option<f64>,
}
fn opens_both() -> Vec<Opens> {
    vec![Opens::PullRequest, Opens::Issue]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Opens {
    PullRequest,
    Issue,
}

/// Who pays for an errand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunsOn {
    /// `api_key` under `[claude]`.
    #[default]
    Key,
    /// The owner's Claude subscription, by `routine`.
    Subscription,
}

/// How hard a model works. More costs more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
    XHigh,
    Max,
}

/// Longer names do not fit in what she says about them.
const AGENT_NAME: usize = 20;

impl Errand {
    /// `owner/name`, if the repository is on github.com.
    pub fn on_github(&self) -> Option<&str> {
        let path = self.repo.strip_prefix("https://github.com/")?.trim_end_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let (owner, name) = path.split_once('/')?;
        let fits = |part: &str| {
            !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || ['-', '_', '.'].contains(&c))
        };
        (fits(owner) && fits(name)).then_some(path)
    }

    fn routine_id(&self) -> Option<&String> {
        self.routine.as_ref().filter(|id| !id.is_empty())
    }

    /// What the agent's errands run on: its own choice, then the one for all, then the subscription
    /// if there is a routine for it, because it costs nothing more.
    pub fn runs_on(&self, agent: &str) -> RunsOn {
        let own = self.agents.get(agent).and_then(|agent| agent.runs_on);
        let routine = if self.routine_id().is_some() { RunsOn::Subscription } else { RunsOn::Key };
        own.or(self.runs_on).unwrap_or(routine)
    }

    /// Whether any agent runs on it.
    pub fn uses(&self, on: RunsOn) -> bool {
        self.agents.keys().any(|agent| self.runs_on(agent) == on)
    }

    fn check_routine(&self) -> Result<(), String> {
        let Some(id) = self.routine_id() else { return Ok(()) };
        if self.routine_token.reveal().is_none() {
            return Err(
                "[errand] `routine` needs its `routine_token`. docs/features/errand.md says how to make one".into()
            );
        }
        if !id.strip_prefix("trig_").is_some_and(|id| id.chars().all(|c| c.is_ascii_alphanumeric())) {
            return Err("[errand] `routine` must be only the id in the routine's address, like \"trig_01AB\"".into());
        }
        if self.on_github().is_none() {
            return Err("[errand] `routine` needs a `repo` like \"https://github.com/you/your_repo\"".into());
        }
        Ok(())
    }

    /// `key` is whether there is an API key.
    fn check(&self, key: bool) -> Result<(), String> {
        self.check_routine()?;
        if self.agents.is_empty() {
            return Err("[errand] needs an agent: add [errand.agents.coder] with a `description`".into());
        }
        if self.uses(RunsOn::Key) && !key {
            return Err("[errand] needs `api_key` under [claude], or `routine` and `routine_token` \
                        to run on your Claude subscription. docs/features/errand.md says how to make them"
                .into());
        }
        if self.uses(RunsOn::Subscription) && self.routine_id().is_none() {
            return Err("[errand] `runs_on = \"subscription\"` needs `routine` and `routine_token`".into());
        }
        let money = |usd: f64| usd.is_finite() && usd >= 0.01;
        if !money(self.max_usd) || !money(self.max_usd_per_day) {
            return Err("[errand] `max_usd` and `max_usd_per_day` must be at least 0.01".into());
        }
        for (name, agent) in &self.agents {
            let at = format!("[errand.agents.{name}]");
            if name.len() > AGENT_NAME || !name.chars().all(|c| c.is_ascii_lowercase()) {
                return Err(format!("{at}: the name must be one word in small letters, so that you can say it"));
            }
            if agent.description.trim().is_empty() {
                return Err(format!("{at} needs a `description`, which decides the errands it gets"));
            }
            if agent.opens.is_empty() {
                return Err(format!("{at} `opens` needs \"pull_request\" or \"issue\""));
            }
            if agent.max_usd.is_some_and(|usd| !money(usd)) {
                return Err(format!("{at} `max_usd` must be at least 0.01"));
            }
        }
        Ok(())
    }
}

/// The account the model features use.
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
    /// The same viewer is not answered again within this.
    pub viewer_gap_seconds: u64,
    /// The most to spend in any 24 hours.
    pub max_usd: f64,
}

impl Default for Responder {
    fn default() -> Self {
        Self { model: Model::Haiku, gap_seconds: 30, viewer_gap_seconds: 120, max_usd: 0.5 }
    }
}

/// The personas talk to each other when it is quiet.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Banter {
    pub model: Model,
    /// A scene this often when chat is active. Zero is only on `!banter`.
    pub every_minutes: u64,
    /// The most to spend in any 24 hours.
    pub max_usd: f64,
}

impl Default for Banter {
    fn default() -> Self {
        Self { model: Model::default(), every_minutes: 15, max_usd: 0.5 }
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

/// The channel whose chat is read.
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

/// Chat decides on the weather or the theme together.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Vote {
    /// Who announces a vote and its result.
    pub who: Who,
    /// What to ask about, in turn.
    pub about: Vec<Subject>,
    /// Asks by itself this long after the last vote, if chat is active. Zero is only on `!vote`.
    pub every_minutes: u64,
    /// How long a vote is open.
    pub seconds: u64,
    /// Fewer voters than this change nothing. As many people must be writing before it asks.
    pub min_voters: usize,
    /// How long the result stays on screen.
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

/// They react to subs, gifts, raids and follows.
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
    /// Anything smaller is passed over.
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
    /// Several gifts at once.
    Gifts,
    Raid,
}

impl Events {
    fn kinds(&self) -> [(&'static str, &Reaction); 6] {
        let Self { follow, sub, resub, gift, gifts, raid, .. } = self;
        [
            ("events.follow", follow),
            ("events.sub", sub),
            ("events.resub", resub),
            ("events.gift", gift),
            ("events.gifts", gifts),
            ("events.raid", raid),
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

    /// Who says the line for it.
    pub fn who(&mut self, kind: Alert) -> &mut Who {
        let (set, others) = self.set(kind);
        set.who.as_mut().unwrap_or(others)
    }

    fn check(&self) -> Result<(), String> {
        let sized = ["events.resub", "events.gifts", "events.raid"];
        match self.kinds().into_iter().find(|(kind, set)| set.least.is_some() && !sized.contains(kind)) {
            Some((kind, _)) => {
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

    pub fn parse(text: &str) -> Result<Self, String> {
        let config: Self = toml::from_str(text).map_err(|e| moved(text).unwrap_or_else(|| explain(text, &e)))?;
        config.check()?;
        Ok(config)
    }

    /// Everybody on stream, if anybody is.
    pub fn cast(&self) -> Result<Option<Cast>, String> {
        let shared = self.cast.clone().unwrap_or_default();
        if self.persona.is_empty() { Ok(None) } else { Cast::new(shared, self.persona.clone()).map(Some) }
    }

    /// Nobody can have a job who is not on stream.
    fn check_who(&self) -> Result<(), String> {
        let jobs = [
            ("reader", self.reader.as_ref().map(|t| &t.who)),
            ("idle", self.idle.as_ref().map(|t| &t.who)),
            ("events", self.events.as_ref().map(|t| &t.who)),
            ("vote", self.vote.as_ref().map(|t| &t.who)),
            ("digest", self.digest.as_ref().map(|t| &t.who)),
            ("errand", self.errand.as_ref().map(|t| &t.who)),
        ];
        let alerts = self.events.iter().flat_map(Events::kinds).map(|(table, set)| (table, set.who.as_ref()));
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
            ("ambiance", self.ambiance.is_some(), true, true),
            ("lens", self.lens.is_some(), true, true),
            ("vote", self.vote.is_some(), true, true),
            ("hints", self.hints.is_some(), true, true),
            ("mic", self.mic.is_some(), she, true),
            ("digest", self.digest.is_some(), she, key),
            ("responder", self.responder.is_some(), she, key),
            ("banter", self.banter.is_some(), she, key),
            ("errand", self.errand.is_some(), she, true),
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
        if self.banter.is_some() && self.persona.len() < 2 {
            return Err("[banter] needs somebody to talk to: add another table [persona.<id>]".into());
        }
        self.cast()?;
        self.check_who()?;
        if let Some(chat) = &self.chat {
            chat.check()?;
        }
        if let Some(events) = &self.events {
            events.check()?;
        }
        if let Some(reader) = &self.reader {
            reader.check()?;
        }
        if self.digest.as_ref().is_some_and(|d| d.ask_every_minutes < 1) {
            return Err("[digest] `ask_every_minutes` must be at least 1. For no questions, use `ask = false`".into());
        }
        if let Some(vote) = &self.vote {
            vote.check()?;
            if self.ambiance.is_none() && !vote.about.contains(&Subject::Theme) {
                return Err("[vote] about the weather needs [ambiance]".into());
            }
        }
        if let Some(hints) = &self.hints {
            if hints.every_minutes < 1 {
                return Err("[hints] `every_minutes` must be at least 1. For no hints, delete the table".into());
            }
            let votes = self.vote.as_ref().is_some_and(|vote| vote.every_minutes > 0);
            if !votes && viewers::can(self).is_empty() {
                return Err("[hints] has nothing to tell viewers: turn on [responder], [reader] with a voice, \
                            [digest], [vote] or [lens]"
                    .into());
            }
        }
        if let Some(errand) = &self.errand {
            errand.check(key)?;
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
        let text = "claude = { api_key = 'FAKE-1' }\nerrand = { github_token = 'FAKE-2', repo = 'r', base = 'b', agents = { coder = { description = 'x' } } }\npersona = { ene = { name = 'Ene', character = 'x' } }\n\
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
        let mic = |more: &str| {
            Config::parse(&format!("{ENE}[mic]\nrecord = ['r']\ntranscribe = ['t']\n{more}")).unwrap().mic.unwrap()
        };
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
        let personas = format!("[claude]\napi_key = 'k'\n[cast]\nmain = 'ene'\n{ENE}{KAZ}");
        let errand = "[errand]\nrepo = 'r'\nbase = 'b'\nagents = { coder = { description = 'x' } }";
        for job in ["[reader]", "[idle]", "[events]", "[events.raid]", "[vote]\nabout = ['theme']", "[digest]", errand]
        {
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
    fn a_table_for_the_recorder_is_refused_with_what_to_do() {
        for table in ["[recorder]\n", "[chat]\n[recorder]\n"] {
            let why = Config::parse(table).unwrap_err();
            assert!(why.contains("[recorder]") && why.contains("delete the table"), "{why}");
        }
    }

    #[test]
    fn an_older_file_stops_the_hub_and_is_told_what_to_change() {
        for (old, says) in [
            ("[persona]\nname = 'Ene'\ncharacter = 'x'\n[chat]", "line 1: [persona] becomes [persona.<id>]"),
            ("[persona]\n[chat]", "line 1: [persona] becomes [persona.<id>]"),
            (&format!("{ENE}[voice]\ncommand = ['v']"), "line 4: [voice] becomes [persona.<id>.voice]"),
            (&format!("{ENE}[cast.kaz]\nname = 'Kaz'"), "line 4: [cast.kaz] becomes [persona.kaz]"),
            (&format!("{ENE}[mic]\nrecord = []\ntranscribe = []\nnames = ['eny']"), "line 7: move `names`"),
            (&format!("{ENE}[responder]\nname = 'ene'"), "line 5: delete `name`"),
        ] {
            let why = Config::parse(old).unwrap_err();
            assert!(why.contains(says), "{old:?}: {why}");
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
            ("[vote]\nabout = ['weather']", "needs [ambiance]"),
            ("[vote]\nabout = ['scene']", "expected `weather` or `theme`"),
            ("[vote]\nabout = []", "`about` needs"),
            ("[vote]\nmin_voters = 0", "at least 1"),
            ("[hints]", "nothing to tell"),
            ("[vote]\nabout = ['theme']\nevery_minutes = 0\n[hints]", "nothing to tell"),
            ("[lens]\n[hints]\nevery_minutes = 0", "at least 1"),
            ("[[pass]]\nwho = 'x'", "the [[pass]] for x needs a `key`"),
            ("[[pass]]\nwho = 'x'\nkey = ''", "needs a `key`"),
        ];
        let with_a_persona = [
            ("[reader]\ngap_seconds = 9", "at least 10"),
            ("[digest]\nask_every_minutes = 0\n[claude]\napi_key = 'k'", "`ask = false`"),
            ("[responder]", "[responder] needs `api_key`"),
            ("[digest]\n[claude]\napi_key = ''", "[digest] needs `api_key`"),
            ("[banter]", "[banter] needs `api_key`"),
            ("[banter]\n[claude]\napi_key = 'k'", "needs somebody to talk to"),
            ("[claude]\napi_key = 'k'\n[errand]\nrepo = 'r'\nbase = 'b'\n", "needs an agent"),
            (
                "[claude]\napi_key = 'k'\n[errand]\nrepo = 'r'\nbase = 'b'\nmax_usd = 0.0\n[errand.agents.coder]\ndescription = 'x'",
                "at least 0.01",
            ),
            (
                "[claude]\napi_key = 'k'\n[errand]\nrepo = 'r'\nbase = 'b'\n[errand.agents.Coder-2]\ndescription = 'x'",
                "one word in small letters",
            ),
            (
                "[claude]\napi_key = 'k'\n[errand]\nrepo = 'r'\nbase = 'b'\n[errand.agents.coder]\ndescription = ''",
                "needs a `description`",
            ),
            (
                "[claude]\napi_key = 'k'\n[errand]\nrepo = 'r'\nbase = 'b'\n[errand.agents.coder]\ndescription = 'x'\nopens = ['merge']",
                "expected `pull_request`",
            ),
            ("[errand]\nrepo = 'r'\nbase = 'b'\nroutine = 'trig_1'", "needs its `routine_token`"),
            (
                "[errand]\nrepo = 'r'\nbase = 'b'\n[errand.agents.coder]\ndescription = 'x'",
                "or `routine` and `routine_token`",
            ),
            (
                "[claude]\napi_key = 'k'\n[errand]\nrepo = 'r'\nbase = 'b'\n[errand.agents.coder]\ndescription = 'x'\nruns_on = 'subscription'",
                "needs `routine` and `routine_token`",
            ),
            (
                "[errand]\nrepo = 'https://github.com/o/r'\nbase = 'b'\nroutine = 'https://x/trig_1'\nroutine_token = 't'",
                "must be only the id",
            ),
            (
                "[errand]\nrepo = 'https://github.com/o/r/x'\nbase = 'b'\nroutine = 'trig_1'\nroutine_token = 't'",
                "needs a `repo` like",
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
    fn errands_need_no_key_when_there_is_a_routine() {
        let errand = "[errand]\nrepo = 'https://github.com/o/r.git'\nbase = 'b'\nroutine = 'trig_1'\n\
                      routine_token = 'FAKE'\n[errand.agents.coder]\ndescription = 'x'\n";
        let errand = format!("{ENE}{errand}");
        let config = Config::parse(&errand).unwrap();
        assert_eq!(config.errand.as_ref().unwrap().on_github(), Some("o/r"));
        assert!(!format!("{config:?}").contains("FAKE"));
        let why = Config::parse(&format!("{errand}[digest]")).unwrap_err();
        assert!(why.contains("[digest] needs `api_key`"), "{why}");
        let why = Config::parse(&format!("{errand}runs_on = 'key'")).unwrap_err();
        assert!(why.contains("[errand] needs `api_key`"), "{why}");
    }

    #[test]
    fn with_a_key_and_a_routine_each_agent_may_choose() {
        let on = |errand: &str, coder: &str| {
            let text = format!(
                "{ENE}[claude]\napi_key = 'k'\n[errand]\nrepo = 'https://github.com/o/r'\nbase = 'b'\n{errand}\n\
                 [errand.agents.coder]\ndescription = 'x'\n{coder}\n[errand.agents.writer]\ndescription = 'x'"
            );
            let errand = Config::parse(&text).unwrap().errand.unwrap();
            (errand.runs_on("coder"), errand.runs_on("writer"))
        };
        use RunsOn::{Key, Subscription};
        let routine = "routine = 'trig_1'\nroutine_token = 't'";
        assert_eq!(on("", ""), (Key, Key));
        assert_eq!(on("routine = ''\nroutine_token = ''", ""), (Key, Key));
        assert_eq!(on(routine, ""), (Subscription, Subscription));
        assert_eq!(on(routine, "runs_on = 'key'"), (Key, Subscription));
        assert_eq!(on(&format!("{routine}\nruns_on = 'key'"), "runs_on = 'subscription'"), (Subscription, Key));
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
        passes.admit(brings("lens", "stage.put")).unwrap();
        assert!(passes.named("lens").is_some());
        assert!(passes.check("lens", None).is_none(), "nobody can join as it from outside");
    }

    #[test]
    fn reserved_topics_have_at_most_one_sayer() {
        for topic in ["twitch.chat", "host.cmd", "persona.speak", "persona.done", "vote.result", "vote.soon"] {
            let two = format!(
                "pass = [{{ who = 'a', key = 'k', say = ['{topic}'] }}, {{ who = 'b', key = 'k', say = ['**'] }}]"
            );
            let why = Config::parse(&two).unwrap_err();
            assert!(why.contains(topic) && why.contains("a, b"), "{why}");
        }
    }

    #[test]
    fn the_example_file_parses() {
        Config::parse(include_str!("../../../pulse.example.toml")).unwrap();
    }
}
