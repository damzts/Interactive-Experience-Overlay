//! `pulse.toml`: what the owner decides. A table turns its feature on. What each node may
//! say and hear is not here, it is part of the node.

use crate::{
    cast::{Cast, Member, words},
    lint::lint,
    pass::{Pass, Passes},
    secret::{Secret, explain},
    viewers,
};
use pulse_wire::{
    persona::{LEAD, Mood},
    stage::Theme,
    vote::Subject,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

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
    pub persona: Option<Persona>,
    /// Who else is on stream, by a short name of the owner's choice.
    #[serde(default)]
    pub cast: BTreeMap<String, Guest>,
    pub voice: Option<Voice>,
    pub reader: Option<Reader>,
    pub idle: Option<Idle>,
    pub events: Option<Events>,
    pub ambiance: Option<Plain>,
    pub lens: Option<Plain>,
    pub vote: Option<Vote>,
    pub hints: Option<Hints>,
    /// Removed, and kept here only to say so.
    recorder: Option<serde::de::IgnoredAny>,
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

/// The models the digest may use. A closed list, because the spend cap needs a price.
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
    pub model: Model,
    /// A recap this often when chat has moved. Zero is only on `!digest`.
    pub every_minutes: u64,
    /// The least new messages worth a recap on the timer.
    pub min_messages: usize,
    /// Whether she puts chat's open questions to the host.
    pub ask: bool,
    /// The least time between two of those questions.
    pub ask_every_minutes: u64,
    /// Whether she remembers earlier streams, in `cache/memory.json`.
    pub remember: bool,
    /// The most to spend in any 24 hours.
    pub max_usd: f64,
}

impl Default for Digest {
    fn default() -> Self {
        Self {
            model: Model::default(),
            every_minutes: 10,
            min_messages: 8,
            ask: true,
            ask_every_minutes: 4,
            remember: true,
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
    /// What to call her when the mic is always open, as the transcriber may spell it, besides
    /// her own name. Other lines are not for her. Empty means every line is, for a mic behind a key.
    #[serde(default)]
    pub names: Vec<String>,
    /// Whether viewers see what the host says.
    #[serde(default = "yes")]
    pub captions: bool,
}

impl Mic {
    /// Whether a line from the open mic must name somebody. Without `names` every line is hers.
    pub fn needs_a_name(&self) -> bool {
        !self.names.is_empty()
    }
}

/// Jobs the host hands to cloud agents, which work on one GitHub repository.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Errand {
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
    /// Moved to `[persona]`. Read only to say so.
    pub name: Option<String>,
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
        Self { name: None, model: Model::default(), gap_seconds: 30, viewer_gap_seconds: 120, max_usd: 0.5 }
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

/// The program that speaks her lines.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    /// Program and arguments; `{out}` becomes the WAV file to write. The line is on stdin.
    pub command: Vec<String>,
    /// A program to keep running for `command` to ask. Its input closes when the hub ends.
    #[serde(default)]
    pub server: Vec<String>,
}

/// Who she is, her words and looks: host commands, one line at a time, and the caption and avatar.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Persona {
    /// What she calls herself, and what viewers and an open mic call her.
    pub name: String,
    /// Finishes the sentence "You are <name>, ...". More sentences may follow.
    pub character: String,
    /// The languages she may use, best first. Empty means the one she is spoken to in.
    pub languages: Vec<String>,
    /// A line with any of these, ignoring case, is never said. Whole words, unless a `*` is at an end.
    pub deny: Vec<String>,
    /// Folder of pictures, relative to this file.
    pub media: Option<String>,
    /// A picture inside `media` for each mood. Moods without one use `neutral`'s.
    pub avatar: HashMap<Mood, String>,
}

impl Default for Persona {
    fn default() -> Self {
        Self {
            name: "Ene".into(),
            character: "a cheerful, slightly teasing companion on screen during a livestream.".into(),
            languages: vec![],
            deny: vec![],
            media: None,
            avatar: HashMap::new(),
        }
    }
}

/// Another persona on the same stream. The host and viewers call it by name. It shares the mouth,
/// the spend cap, `deny` and `media` with the lead, so more of them do not say or cost more.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guest {
    pub name: String,
    /// Finishes the sentence "You are <name>, ...". More sentences may follow.
    pub character: String,
    /// The languages it may use, best first. Empty means the one it is spoken to in.
    #[serde(default)]
    pub languages: Vec<String>,
    /// Other spellings that a recognizer writes for its name.
    #[serde(default)]
    pub names: Vec<String>,
    /// A picture inside `media` for each mood. Moods without one use `neutral`'s.
    #[serde(default)]
    pub avatar: HashMap<Mood, String>,
    /// Its own voice. Without one it has the lead's.
    pub voice: Option<Voice>,
}

/// She reads chat aloud when she is free.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Reader {
    /// Reads once this many fit messages arrived. Zero is only on `!read`.
    pub every: u64,
    /// The least time between two messages read unasked.
    pub gap_seconds: u64,
    /// The same viewer is not read unasked again within this.
    pub viewer_gap_seconds: u64,
}

impl Default for Reader {
    fn default() -> Self {
        Self { every: 1, gap_seconds: 10, viewer_gap_seconds: 20 }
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
    /// The lines, relative to this file.
    pub phrasebook: String,
    pub seconds: u64,
}

impl Default for Idle {
    fn default() -> Self {
        Self { phrasebook: "phrasebook.toml".into(), seconds: 90 }
    }
}

/// She reacts to subs, gifts and raids.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Events {
    /// The file whose `[events]` table has the lines, relative to this one.
    pub phrasebook: String,
}

impl Default for Events {
    fn default() -> Self {
        Self { phrasebook: "phrasebook.toml".into() }
    }
}

fn default_bind() -> String {
    DEFAULT_BIND.into()
}

impl Config {
    /// What an open hub runs without a file.
    pub fn open() -> Self {
        let bind = DEFAULT_BIND.into();
        Self { bind, chat: Some(Chat::default()), persona: Some(Persona::default()), ..Self::default() }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let config: Self = toml::from_str(text).map_err(|e| explain(text, &e))?;
        config.check()?;
        Ok(config)
    }

    /// Everybody on stream, or nobody without `[persona]`.
    pub fn cast(&self) -> Option<Cast> {
        let lead = self.persona.clone()?;
        let guest = |(id, guest): (&String, &Guest)| Member {
            id: id.clone(),
            names: guest.names.clone(),
            who: Persona {
                name: guest.name.clone(),
                character: guest.character.clone(),
                languages: guest.languages.clone(),
                avatar: guest.avatar.clone(),
                ..lead.clone()
            },
        };
        let guests = self.cast.iter().map(guest).collect();
        let names = self.mic.as_ref().map(|mic| mic.names.clone()).unwrap_or_default();
        Some(Cast::new(Member { id: LEAD.into(), names, who: lead }, guests))
    }

    /// A guest that nobody could call, or that would answer to another's name, is a mistake.
    fn check_cast(&self) -> Result<(), String> {
        for (id, guest) in &self.cast {
            let at = format!("[cast.{id}]");
            if id == LEAD || id.is_empty() || !id.chars().all(|c| c.is_ascii_lowercase()) {
                return Err(format!("{at}: use one word in small letters, and not \"{LEAD}\""));
            }
            if guest.character.trim().is_empty() {
                return Err(format!("{at} needs a `character`"));
            }
            if guest.voice.is_some() && self.voice.is_none() {
                return Err(format!("{at} `voice` needs [voice], which turns voices on"));
            }
            if !guest.avatar.is_empty() && self.persona.as_ref().is_some_and(|p| p.media.is_none()) {
                return Err(format!("{at} avatar needs `media` under [persona], the folder the pictures are in"));
            }
        }
        // Compared as the mic gate hears them, for which "K.A.Z." is "Kaz".
        let mut taken: Vec<(String, String)> = vec![];
        for member in self.cast().iter().flat_map(Cast::members) {
            for name in member.called() {
                let heard = words(name).concat();
                if heard.is_empty() {
                    return Err(format!("[cast.{}] every name needs a letter or a number", member.id));
                }
                if let Some((other, _)) = taken.iter().find(|(id, n)| *n == heard && *id != member.id) {
                    return Err(format!("[cast.{}] is called {name:?}, and so is {other}", member.id));
                }
                taken.push((member.id.clone(), heard));
            }
        }
        Ok(())
    }

    /// Each feature with what it cannot work without, so a missing piece stops the hub
    /// instead of leaving the feature silent.
    fn check(&self) -> Result<(), String> {
        if self.recorder.is_some() {
            return Err("[recorder] was removed, because Pulse does not record chat: delete the table".into());
        }
        let (she, key) = (self.persona.is_some(), self.claude.api_key.reveal().is_some());
        let features = [
            ("twitch", self.twitch.is_some(), true, true),
            ("chat", self.chat.is_some(), true, true),
            ("persona", she, true, true),
            ("cast", !self.cast.is_empty(), she, true),
            ("voice", self.voice.is_some(), she, true),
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
                return Err(format!("[{name}] needs [persona]"));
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
        if self.persona.as_ref().is_some_and(|p| !p.name.contains(char::is_alphanumeric)) {
            return Err("[persona] `name` needs a letter or a number, so that she can be called".into());
        }
        if self.persona.as_ref().is_some_and(|p| p.character.trim().is_empty()) {
            return Err("[persona] `character` is empty: say who she is, or delete it for the built-in one".into());
        }
        if self.responder.as_ref().is_some_and(|r| r.name.is_some()) {
            return Err("[responder] `name` has moved: delete it, and set `name` under [persona]".into());
        }
        if self.persona.as_ref().is_some_and(|p| !p.avatar.is_empty() && p.media.is_none()) {
            return Err("[persona] avatar needs `media`, the folder the pictures are in".into());
        }
        if self.banter.is_some() && self.cast.is_empty() {
            return Err("[banter] needs somebody to talk to: add a table like [cast.shintaro]".into());
        }
        if !self.cast.is_empty() {
            self.check_cast()?;
        }
        if let Some(chat) = &self.chat {
            chat.check()?;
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
                return Err("[hints] has nothing to tell viewers: turn on [responder], [reader] with [voice], \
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
    fn a_table_for_the_recorder_is_refused_with_what_to_do() {
        for table in ["[recorder]\n", "[chat]\n[recorder]\n"] {
            let why = Config::parse(table).unwrap_err();
            assert!(why.contains("[recorder]") && why.contains("delete the table"), "{why}");
        }
    }

    #[test]
    fn printing_a_config_shows_no_key() {
        let text = "claude = { api_key = 'FAKE-1' }\nerrand = { github_token = 'FAKE-2', repo = 'r', base = 'b', agents = { coder = { description = 'x' } } }\npersona = {}\n\
                    pass = [{ who = 'x', key = 'FAKE-3' }]";
        let config = Config::parse(text).unwrap();
        assert_eq!(config.claude.api_key.reveal(), Some("FAKE-1"));
        assert!(!format!("{config:?}").contains("FAKE"));
    }

    #[test]
    fn a_table_turns_a_feature_on_with_its_defaults() {
        let c = Config::parse("[persona]\n[reader]\n[idle]\nseconds = 5\n").unwrap();
        assert_eq!(c.reader.unwrap().every, 1);
        let idle = c.idle.unwrap();
        assert_eq!((idle.phrasebook.as_str(), idle.seconds), ("phrasebook.toml", 5));
        assert!(c.voice.is_none() && c.chat.is_none());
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
        let claude = "[persona]\n[claude]\napi_key = 'k'\n";
        let rest = |more: &str| {
            Config::parse(&format!("{claude}[responder]\n[desk]\n{more}")).unwrap().desk.unwrap().cooldown_seconds
        };
        assert_eq!((rest(""), rest("cooldown_seconds = 90")), (0, 90));
        assert!(Config::parse(&format!("{claude}[desk]")).unwrap_err().contains("[responder]"));
        assert!(Config::parse(&format!("{claude}[responder]\n[desk]\nwindows = 3")).is_err());
    }

    #[test]
    fn a_mic_shows_captions_and_needs_no_name_unless_told() {
        let mic = |more: &str| {
            Config::parse(&format!("[persona]\n[mic]\nrecord = ['r']\ntranscribe = ['t']\n{more}"))
                .unwrap()
                .mic
                .unwrap()
        };
        assert_eq!((mic("").names.len(), mic("").captions), (0, true));
        assert!(!mic("captions = false").captions);
        assert!(!mic("").needs_a_name() && mic("names = ['eny']").needs_a_name());
    }

    #[test]
    fn a_guest_is_somebody_else_under_the_same_limits() {
        let text = "[persona]\ndeny = ['x']\nmedia = 'm'\n[cast.kaz]\nname = 'Kaz'\ncharacter = 'a robot'\n";
        let cast = Config::parse(text).unwrap().cast().unwrap();
        let (kaz, lead) = (cast.get(Some("kaz")), cast.get(None));
        assert_eq!((lead.id.as_str(), kaz.id.as_str()), ("main", "kaz"));
        assert_eq!((kaz.who.name.as_str(), &kaz.who.deny, &kaz.who.media), ("Kaz", &lead.who.deny, &lead.who.media));
        assert!(Config::parse("[persona]").unwrap().cast().unwrap().guests().is_empty());
        assert!(Config::parse("[chat]").unwrap().cast().is_none());

        let kaz = "[cast.kaz]\nname = 'Kaz'\ncharacter = 'a robot'\n";
        let mic = "[mic]\nrecord = ['r']\ntranscribe = ['t']\nnames = ['K.A.Z.']\n";
        let refused = [
            (kaz.to_string(), "[cast] needs [persona]"),
            (format!("[persona]\n{kaz}voice = {{ command = ['v'] }}"), "needs [voice]"),
            (format!("[persona]\n{kaz}avatar = {{ neutral = 'x.png' }}"), "`media`"),
            (format!("[persona]\nname = 'KAZ'\n{kaz}"), "and so is main"),
            (format!("[persona]\n{mic}{kaz}"), "and so is main"),
            (format!("[persona]\n{kaz}names = ['!']"), "needs a letter"),
            ("[persona]\n[cast.main]\nname = 'Kaz'\ncharacter = 'x'".into(), "one word in small letters"),
            ("[persona]\n[cast.kaz]\nname = 'Kaz'\ncharacter = ' '".into(), "needs a `character`"),
        ];
        for (text, says) in refused {
            let why = Config::parse(&text).unwrap_err();
            assert!(why.contains(says), "{text:?}: {why}");
        }
    }

    #[test]
    fn a_feature_missing_something_is_refused_by_name() {
        let refused = [
            ("", "nothing is turned on"),
            ("[chta]", "chta"),
            ("[chat]\nrows = 3", "rows"),
            ("[chat]\nlines = 0", "1 to 8"),
            ("[chat]\nlines = 9", "1 to 8"),
            ("[chat]\nseconds = 0", "at least 1"),
            ("[persona]\n[reader]\ngap_seconds = 9", "at least 10"),
            ("[persona]\n[digest]\nask_every_minutes = 0\n[claude]\napi_key = 'k'", "`ask = false`"),
            ("[vote]\nshow_seconds = 0", "`show_seconds` at least 1"),
            ("[reader]", "[reader] needs [persona]"),
            ("[events]", "[events] needs [persona]"),
            ("[mic]\nrecord = []\ntranscribe = []", "[mic] needs [persona]"),
            ("[persona]\n[responder]", "[responder] needs `api_key`"),
            ("[persona]\n[digest]\n[claude]\napi_key = ''", "[digest] needs `api_key`"),
            ("[persona]\n[banter]", "[banter] needs `api_key`"),
            ("[persona]\n[banter]\n[claude]\napi_key = 'k'", "needs somebody to talk to"),
            ("[persona]\navatar = { neutral = 'x.png' }", "media"),
            ("[persona]\nname = ' !'", "[persona] `name`"),
            ("[persona]\ncharacter = ' '", "[persona] `character` is empty"),
            ("[persona]\n[responder]\nname = 'ene'\n[claude]\napi_key = 'k'", "`name` under [persona]"),
            ("[twitch]\nchannel = ''", "channel"),
            ("[twitch]\nchannel = 'c'\nclient_id = 'https://dev.twitch.tv/x'", "only the Client ID"),
            ("[persona]\n[claude]\napi_key = 'k'\n[errand]\nrepo = 'r'\nbase = 'b'\n", "needs an agent"),
            (
                "[persona]\n[claude]\napi_key = 'k'\n[errand]\nrepo = 'r'\nbase = 'b'\nmax_usd = 0.0\n[errand.agents.coder]\ndescription = 'x'",
                "at least 0.01",
            ),
            (
                "[persona]\n[claude]\napi_key = 'k'\n[errand]\nrepo = 'r'\nbase = 'b'\n[errand.agents.Coder-2]\ndescription = 'x'",
                "one word in small letters",
            ),
            (
                "[persona]\n[claude]\napi_key = 'k'\n[errand]\nrepo = 'r'\nbase = 'b'\n[errand.agents.coder]\ndescription = ''",
                "needs a `description`",
            ),
            (
                "[persona]\n[claude]\napi_key = 'k'\n[errand]\nrepo = 'r'\nbase = 'b'\n[errand.agents.coder]\ndescription = 'x'\nopens = ['merge']",
                "expected `pull_request`",
            ),
            ("[persona]\n[errand]\nrepo = 'r'\nbase = 'b'\nroutine = 'trig_1'", "needs its `routine_token`"),
            (
                "[persona]\n[errand]\nrepo = 'r'\nbase = 'b'\n[errand.agents.coder]\ndescription = 'x'",
                "or `routine` and `routine_token`",
            ),
            (
                "[persona]\n[claude]\napi_key = 'k'\n[errand]\nrepo = 'r'\nbase = 'b'\n[errand.agents.coder]\ndescription = 'x'\nruns_on = 'subscription'",
                "needs `routine` and `routine_token`",
            ),
            (
                "[persona]\n[errand]\nrepo = 'https://github.com/o/r'\nbase = 'b'\nroutine = 'https://x/trig_1'\nroutine_token = 't'",
                "must be only the id",
            ),
            (
                "[persona]\n[errand]\nrepo = 'https://github.com/o/r/x'\nbase = 'b'\nroutine = 'trig_1'\nroutine_token = 't'",
                "needs a `repo` like",
            ),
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
        for (text, says) in refused {
            let why = Config::parse(text).unwrap_err();
            assert!(why.contains(says), "{text:?}: {why}");
        }
    }

    #[test]
    fn errands_need_no_key_when_there_is_a_routine() {
        let errand = "[persona]\n[errand]\nrepo = 'https://github.com/o/r.git'\nbase = 'b'\nroutine = 'trig_1'\n\
                      routine_token = 'FAKE'\n[errand.agents.coder]\ndescription = 'x'\n";
        let config = Config::parse(errand).unwrap();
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
                "[persona]\n[claude]\napi_key = 'k'\n[errand]\nrepo = 'https://github.com/o/r'\nbase = 'b'\n{errand}\n\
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
