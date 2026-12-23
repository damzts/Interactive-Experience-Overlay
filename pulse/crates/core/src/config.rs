//! `pulse.toml`: what the owner decides. A table turns its feature on, and has a file in `config/`, or in
//! `cast.rs` or `jobs.rs`. What each node may say and hear is not here, it is part of the node.

mod chat;
mod claude;
mod desk;
mod digest;
mod events;
mod hints;
mod host;
mod huddle;
mod idle;
mod mic;
mod reader;
mod responder;
mod twitch;
mod vote;
mod world;

pub use chat::Chat;
pub use claude::{Claude, Model};
pub use desk::Desk;
pub use digest::Digest;
pub use events::{Alert, Events};
pub use hints::Hints;
pub use host::Host;
pub use huddle::Huddle;
pub use idle::Idle;
pub use mic::Mic;
pub use reader::Reader;
pub use responder::Responder;
pub use twitch::Twitch;
pub use vote::Vote;
pub use world::World;

use crate::{
    cast::{Cast, Persona, Shared, Who, by_id},
    effects::{self, Effect},
    jobs::{GitHub, SessionTable, TaskTable},
    lint::lint,
    pass::{Pass, Passes},
    secret::{Secret, explain},
};
use pulse_wire::{stage::Theme, vote::Subject, world::By};
use serde::Deserialize;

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
            events: Some(Events::by(who.clone())),
            world: Some(World::demo()),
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
        if let Some(twitch) = &self.twitch {
            twitch.check()?;
        }
        if let Some(huddle) = &self.huddle {
            huddle.check(self)?;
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
        if let Some(digest) = &self.digest {
            digest.check()?;
        }
        if let Some(vote) = &self.vote {
            vote.check(self)?;
        }
        if let Some(hints) = &self.hints {
            hints.check(self)?;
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
