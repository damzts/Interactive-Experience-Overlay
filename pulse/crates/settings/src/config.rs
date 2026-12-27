//! `pulse.toml`: what the owner decides. A table turns its feature on, and has a file in `config/`, or in
//! `cast.rs` or `jobs.rs`. What each node may say and hear is not here, it is part of the node.

mod chat;
mod claude;
mod desk;
mod digest;
mod draw;
mod edit;
mod events;
mod feature;
mod hints;
mod host;
mod idle;
mod mic;
mod reader;
mod responder;
mod timers;
mod twitch;
mod view;
mod vote;
mod when;
mod world;

pub use chat::Chat;
pub use claude::{Claude, Model};
pub use desk::Desk;
pub use digest::Digest;
pub use draw::Draw;
pub use edit::Edit;
pub use events::Events;
pub use feature::{Feature, Need, Table};
pub use hints::Hints;
pub use host::Host;
pub use idle::Idle;
pub use mic::Mic;
pub use reader::Reader;
pub use responder::Responder;
pub use twitch::Twitch;
pub use view::{Position, ShownOne, ShownView};
pub use vote::Vote;
pub use when::When;
pub use world::{Listed, SHIPPED as SHIPPED_WORLD, World};

use crate::{
    cast::{Cast, Persona, Shared, Who, by_id},
    effects::{self, Effect},
    engine::{self, Nemo},
    jobs::{self, Agent, GitHub, SessionTable, TaskTable},
};
use pulse_core::{
    lint::lint,
    pass::{Pass, Passes},
    secret::{Secret, explain},
};
use pulse_wire::{host::Command, stage, topic, vote::Subject, world::By};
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
    pub vote: Option<Vote>,
    pub hints: Option<Hints>,
    pub mic: Option<Mic>,
    pub digest: Option<Digest>,
    pub responder: Option<Responder>,
    pub github: Option<GitHub>,
    pub session: Option<SessionTable>,
    pub task: Option<TaskTable>,
    #[serde(default)]
    pub agents: BTreeMap<String, Agent>,
    /// Skill folders and texts that the host adds to a job with `+name`.
    #[serde(default)]
    pub context: BTreeMap<String, String>,
    /// Viewers see what the model features think about and use.
    pub backstage: Option<Plain>,
    pub desk: Option<Desk>,

    /// From a file of its own, which holds no keys.
    #[serde(skip)]
    pub world: World,

    /// What is said when something is heard.
    #[serde(default)]
    pub when: Vec<When>,

    /// Programs outside the hub that may join it, each with a key.
    #[serde(default, rename = "pass")]
    passes: Vec<Pass>,
}

/// Topics of the features that mean something only from the right node, so at most one may say each. This holds while
/// that feature is off too.
pub const RESERVED: [&str; 18] = [
    "twitch.chat",
    "twitch.ignored",
    "twitch.event",
    "twitch.removed",
    "host.heard",
    "host.hearing",
    // They change the repository or cannot be undone, so only the host may ask for them.
    "do.session",
    "do.task",
    "do.round",
    "do.cancel",
    "do.forget",
    "host.now",
    "persona.speak",
    "persona.done",
    "cue.audio",
    "vote.open",
    "vote.result",
    "vote.soon",
];

/// A feature with nothing to set.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plain {}

/// What to do with a file from before the world had its own.
fn moved(text: &str) -> Option<String> {
    let old: toml::Table = text.parse().ok()?;
    let has = |name: &str| old.contains_key(name);
    let says = match (has("theme"), has("world")) {
        (false, false) => return None,
        (true, false) => "`theme` is now in world.toml",
        (false, true) => "[world] is now world.toml",
        (true, true) => "`theme` and [world] are now in world.toml",
    };
    Some(format!(
        "{says}, which is beside this file. Delete them here and set them there. [world.effects.<name>] is \
         [effects.<name>] there. docs/world/effects.md has an example"
    ))
}

fn default_bind() -> String {
    DEFAULT_BIND.into()
}

impl Config {
    /// What an open hub runs without a file.
    pub fn open() -> Self {
        let somebody = Persona::new("pulse", "Pulse", "a cheerful companion on screen during a livestream.");
        Self {
            bind: DEFAULT_BIND.into(),
            chat: Some(Chat::default()),
            persona: vec![somebody],
            world: World::shipped(),
            ..Self::default()
        }
    }

    /// Only the address and the look of the owner's file are left. Every key and program is dropped here, so
    /// add no table that reaches outside or writes a file.
    pub fn demo(owners: Self) -> Self {
        let Self { bind, origins, world, chat, cast, mut persona, .. } = owners;
        if persona.is_empty() {
            persona = Self::open().persona;
        }
        for persona in &mut persona {
            persona.voice = None;
            persona.rest_seconds = 0;
        }
        // Everybody has a turn, so that each picture is seen.
        let who = Who::from(persona.iter().map(|persona| persona.id.clone()).collect::<Vec<_>>());
        // Never on the theme, which is the owner's.
        let vote = Vote { about: vec![Subject::Weather], seconds: 20, show_seconds: 8, ..Vote::default() };
        Self {
            bind,
            origins,
            chat: Some(chat.unwrap_or_default()),
            cast,
            persona,
            events: Some(Events::by(who.clone())),
            world: world.demo(),
            vote: Some(Vote { who, ..vote }),
            hints: Some(Hints {}),
            when: vec![When::every(60, Command::Hint)],
            backstage: Some(Plain {}),
            desk: Some(Desk::default()),
            ..Self::default()
        }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        Self::read(text, None)
    }

    /// Both files. Without a `world.toml` it is the one that Pulse was built with.
    pub fn read(text: &str, world: Option<&str>) -> Result<Self, String> {
        let mut config: Self = toml::from_str(text)
            .map_err(|e| moved(text).or_else(|| timers::gone(text)).unwrap_or_else(|| explain(text, &e)))?;
        config.world = match world {
            Some(text) => World::parse(text).map_err(|why| format!("world.toml: {why}"))?,
            None => World::shipped(),
        };
        let nemo = Nemo::new(config.mic.as_ref(), &config.persona);
        if let Some(mic) = &mut config.mic {
            engine::fit_mic(mic, &config.persona, &nemo)?;
        }
        engine::fit_voices(&mut config.persona, &nemo)?;
        config.check()?;
        Ok(config)
    }

    /// `world.toml`, when there is no other file.
    pub fn with_world(mut self, text: &str) -> Result<Self, String> {
        self.world = World::parse(text).map_err(|why| format!("world.toml: {why}"))?;
        Ok(self)
    }

    pub fn cast(&self) -> Result<Option<Cast>, String> {
        let shared = self.cast.clone().unwrap_or_default();
        if self.persona.is_empty() { Ok(None) } else { Cast::new(shared, self.persona.clone()).map(Some) }
    }

    /// The folder of the owner's pictures, relative to the file. It is there without a persona too.
    pub fn media(&self) -> Option<&str> {
        self.cast.as_ref()?.media.as_deref()
    }

    /// What can happen in the world.
    pub fn effects(&self) -> Vec<Effect> {
        self.world.effects()
    }

    fn tables(&self) -> Vec<&'static str> {
        self.features().iter().filter(|one| one.table.is_some()).map(|one| one.name).collect()
    }

    /// Every component there is in this world, with what is off for it.
    pub fn listed(&self, world: &World) -> Vec<Listed> {
        let on = self.tables();
        world.listed(|table| on.contains(&table))
    }

    /// One line for each component that is on and has nothing to show, and one if none is on. Nobody chose those of the shipped file.
    pub fn waiting(&self) -> Vec<String> {
        if self.world.is_shipped {
            return vec![];
        }
        let on = self.tables();
        let line = |(name, needs): (String, Vec<String>)| {
            let tables: Vec<_> = needs.iter().map(|need| format!("[{need}]")).collect();
            format!("the component {name} has nothing to show without {} in pulse.toml", tables.join(" or "))
        };
        let mut told: Vec<_> =
            self.world.waiting(|name| on.contains(&name), |kind| self.may_show(kind)).into_iter().map(line).collect();
        if self.world.names().is_empty() {
            told.push("no view in world.toml has a component, so nothing is on screen. Add some at /edit".into());
        }
        told
    }

    /// Whether a rule or a program of the owner may use the command.
    pub fn asks_for(&self, cmd: &Command) -> bool {
        let topic = format!("do.{}", cmd.word());
        self.when.iter().flat_map(When::commands).any(|one| one.cmd == *cmd)
            || self.passes.iter().any(|pass| topic::matches_any(&pass.say, &topic))
    }

    /// One line for each feature that nothing but the host sets off.
    pub fn unasked(&self) -> Vec<String> {
        let all = [
            ("idle", self.idle.is_some(), Command::Idle),
            ("reader", self.reader.is_some(), Command::Read),
            ("vote", self.vote.is_some(), Command::Vote),
            ("hints", self.hints.is_some(), Command::Hint),
        ];
        let alone = all.into_iter().filter(|(_, is_on, cmd)| *is_on && !self.asks_for(cmd));
        alone
            .map(|(table, _, cmd)| {
                format!("[{table}] waits for your !{0}, because no [[when]] has `do = \"!{0}\"`", cmd.word())
            })
            .collect()
    }

    /// Whether a rule says a fact of this kind, or a program may. What a program says is not known before.
    fn may_show(&self, kind: &str) -> bool {
        let rule = |rule: &When| {
            let said = rule.body.get("kind").and_then(|kind| kind.as_str());
            rule.say.as_deref() == Some(stage::PUT) && said.is_some_and(|said| said == kind || said.contains('{'))
        };
        self.passes.iter().any(|pass| topic::matches_any(&pass.say, stage::PUT)) || self.when.iter().any(rule)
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
        let where_to = "To stop an effect, leave the event out of `by` in [effects.<name>] of world.toml";
        (!seen.is_empty()).then(|| format!("off in [events], but still seen: {}. {where_to}", seen.join(", ")))
    }

    /// The answers of a vote on the weather. Nothing if there are not two to choose from.
    pub fn weathers(&self) -> Vec<Effect> {
        Some(effects::open_to(&self.effects(), By::Vote)).filter(|found| found.len() > 1).unwrap_or_default()
    }

    /// The one list of what can be on. A table that is new in `Config` and not in here does not compile.
    /// `check` and `--check` go through it in this order.
    pub fn features(&self) -> Vec<Feature<'_>> {
        use Need::{GitHub, Key, Persona, Responder};
        fn feature<'a, T: Table>(name: &'static str, table: &'a Option<T>, needs: &'static [Need]) -> Feature<'a> {
            Feature { name, needs, table: table.as_ref().map(|table| table as _) }
        }
        let Self {
            twitch,
            chat,
            hints,
            persona,
            cast,
            reader,
            idle,
            events,
            vote,
            mic,
            digest,
            responder,
            session,
            task,
            backstage,
            desk,
            when,
            // Alone, these turn nothing on.
            bind: _,
            origins: _,
            world: _,
            host: _,
            claude: _,
            github: _,
            agents: _,
            context: _,
            passes: _,
        } = self;
        vec![
            feature("twitch", twitch, &[]),
            feature("chat", chat, &[]),
            feature("hints", hints, &[]),
            Feature { name: "persona", needs: &[], table: persona.first().map(|one| one as _) },
            feature("cast", cast, if cast.as_ref().is_some_and(Shared::needs_persona) { &[Persona] } else { &[] }),
            feature("reader", reader, &[Persona]),
            feature("idle", idle, &[Persona]),
            feature("events", events, &[Persona]),
            feature("vote", vote, &[]),
            feature("mic", mic, &[Persona]),
            feature("digest", digest, &[Persona, Key]),
            feature("responder", responder, &[Persona, Key]),
            feature("session", session, &[Persona, Key, GitHub]),
            feature("task", task, &[Persona, GitHub]),
            feature("backstage", backstage, &[]),
            feature("desk", desk, &[Persona, Responder]),
            Feature { name: "when", needs: &[], table: when.first().map(|one| one as _) },
        ]
    }

    fn check(&self) -> Result<(), String> {
        let features = self.features();
        let on: Vec<_> = features.iter().filter_map(|feature| Some((feature, feature.table?))).collect();
        for (feature, _) in &on {
            if let Some(what) = feature.needs.iter().find_map(|need| need.missing(self)) {
                return Err(format!("[{}] needs {what}", feature.name));
            }
        }
        if self.passes.is_empty() && on.is_empty() {
            return Err("nothing is turned on: add [twitch] and [chat], see pulse.example.toml".into());
        }
        self.cast()?;
        // Nobody can have a job who is not on stream.
        let jobs = on.iter().map(|(feature, table)| (feature.name, table.job()));
        let alerts = self.events.iter().flat_map(Events::kinds).map(|(table, _, set)| (table, set.who.as_ref()));
        for (table, who) in jobs.chain(alerts).filter_map(|(table, who)| Some((table, who?))) {
            who.check(&self.persona).map_err(|why| format!("[{table}] {why}"))?;
        }
        on.iter().try_for_each(|(_, table)| table.check(self))?;
        self.claude.check()?;
        jobs::check_agents(self)?;
        for pass in &self.passes {
            match (pass.key.as_ref().and_then(Secret::reveal), pass.run.is_empty()) {
                (None, true) => return Err(format!("the [[pass]] for {} needs a `key`, or a `run`", pass.who)),
                (Some(_), false) => {
                    return Err(format!(
                        "the [[pass]] for {} has a `run`, so the hub makes its key. Delete `key`",
                        pass.who
                    ));
                }
                _ => {}
            }
            if !pass.run.is_empty() && self.passes.iter().filter(|other| other.who == pass.who).count() > 1 {
                return Err(format!("there are two [[pass]] for {}, and the hub starts it only once", pass.who));
            }
        }
        lint(&self.passes, &RESERVED)
    }

    /// Every key and token in the file.
    pub fn secrets(&self) -> Vec<&Secret> {
        let github = self.github.as_ref().map(|github| &github.github_token);
        let routine = self.task.as_ref().map(|task| &task.routine_token);
        let passes = self.passes.iter().filter_map(|pass| pass.key.as_ref());
        [&self.claude.api_key].into_iter().chain(github).chain(routine).chain(passes).collect()
    }

    pub fn passes(&self) -> Passes {
        Passes::new(self.passes.clone()).reserving(&RESERVED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_wire::{persona::Mood, stage::Theme};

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
        let text = "claude = { api_key = 'FAKE-1' }\ngithub = { github_token = 'FAKE-2', repo = 'r', base = 'b' }\nsession = {}\nagents = { coder = { description = 'x' } }\npersona = { ene = { name = 'Ene', character = 'x' } }\n\
                    pass = [{ who = 'x', key = 'FAKE-3' }]";
        let config = Config::parse(text).unwrap();
        assert_eq!(config.claude.api_key.reveal(), Some("FAKE-1"));
        assert!(!format!("{config:?}").contains("FAKE"));
        assert_eq!(config.secrets().len(), 3);
    }

    #[test]
    fn a_table_turns_a_feature_on_with_its_defaults() {
        let c = Config::parse(&format!("{ENE}[reader]\n[idle]\n")).unwrap();
        assert_eq!(c.reader.unwrap().viewer_gap_seconds, 20);
        assert_eq!(c.idle.unwrap().phrasebook, "phrasebook.toml");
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
    fn the_limit_of_a_day_is_there_only_if_the_owner_sets_it() {
        let limit = |set: &str| Config::parse(&format!("[chat]\n[claude]\n{set}")).map(|c| c.claude.max_usd_per_day);
        assert_eq!((limit("").unwrap(), limit("max_usd_per_day = 5").unwrap()), (None, Some(5.0)));
        for wrong in ["0", "-1.0", "inf", "nan"] {
            let why = limit(&format!("max_usd_per_day = {wrong}")).unwrap_err();
            assert!(why.contains("[claude] `max_usd_per_day` must be at least 0.01"), "{why}");
        }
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
        assert_eq!(cast.deny, ["x"]);

        let alone = Config::parse(ENE).unwrap().cast().unwrap().unwrap();
        assert_eq!(alone.main().id, "ene", "nobody else could be meant");
        assert!(Config::parse("[chat]").unwrap().cast().unwrap().is_none());
    }

    #[test]
    fn the_folder_of_pictures_needs_no_persona() {
        let config = Config::parse("[cast]\nmedia = 'm'").unwrap();
        assert!(config.media() == Some("m") && config.cast().unwrap().is_none());
        assert_eq!(Config::parse("[chat]").unwrap().media(), None);
        let why = Config::parse("[cast]\nmedia = 'm'\ndeny = ['x']").unwrap_err();
        assert!(why.contains("[cast] needs a persona"), "{why}");
    }

    #[test]
    fn a_mood_has_one_picture_or_a_list_and_without_any_that_of_neutral() {
        let avatar = |set: &str| {
            let config = Config::parse(&format!("[cast]\nmedia = 'm'\n{ENE}avatar = {{ {set} }}\n"));
            config.map(|config| config.persona[0].avatar.clone())
        };
        let own = avatar("neutral = 'a.png', sad = ['b.png', 'c.png'], thinking = 'd.png', happy = []").unwrap();
        assert_eq!([own.of(Some(Mood::Sad)), own.of(None)].concat(), ["b.png", "c.png", "d.png"]);
        assert_eq!([own.of(Some(Mood::Happy)), own.of(Some(Mood::Excited))].concat(), ["a.png", "a.png"]);
        assert_eq!(avatar("neutral = 'a.png'").unwrap().of(None), ["a.png"]);
        let what: Vec<_> = own.all().map(|(what, _)| what).collect();
        assert_eq!(what, ["neutral", "sad", "sad", "thinking"]);
        for (wrong, says) in [("angry = 'x.png'", "`thinking`"), ("sad = 1", "expected a file, or a list of files")] {
            let why = avatar(wrong).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
    }

    #[test]
    fn a_voice_is_as_loud_as_its_clips_unless_the_owner_turns_it_down() {
        let volume = |set: &str| {
            let config = Config::parse(&format!("{ENE}[persona.ene.voice]\ncommand = ['v']\n{set}"));
            config.map(|config| config.persona[0].voice.as_ref().unwrap().volume)
        };
        assert_eq!(["", "volume = 0.4", "volume = 0"].map(|set| volume(set).unwrap()), [1.0, 0.4, 0.0]);
        for wrong in ["1.1", "-0.1", "nan"] {
            let why = volume(&format!("volume = {wrong}")).unwrap_err();
            assert!(why.contains("[persona.ene.voice] `volume` must be 0 to 1"), "{why}");
        }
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
            (format!("{ENE}answer_letters = 39"), "[persona.ene] `answer_letters` must be 40 to 250"),
            (format!("{ENE}answer_letters = 251"), "[persona.ene] `answer_letters` must be 40 to 250"),
            (format!("{ENE}rest_seconds = 3601"), "[persona.ene] `rest_seconds` must be 0 to 3600"),
            (format!("{ENE}mood = 'FAKE'"), "unknown field `mood`"),
        ] {
            let why = Config::parse(&text).unwrap_err();
            assert!(why.contains(says) && !why.contains("FAKE"), "{text:?}: {why}");
        }
    }

    #[test]
    fn any_persona_can_have_any_job_and_nobody_else_can() {
        let github = "[github]\nrepo = 'https://github.com/o/r'\nbase = 'b'\n";
        let agents = "[agents.coder]\ndescription = 'x'\n";
        let personas = format!("[claude]\napi_key = 'k'\n{github}{agents}[cast]\nmain = 'ene'\n{ENE}{KAZ}");
        let task = "[task]\nroutine = 'trig_1'\nroutine_token = 't'";
        let vote = "[vote]\nabout = ['theme']";
        for job in ["[reader]", "[idle]", "[events]", "[events.raid]", vote, "[digest]", "[session]", task] {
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
        let off = "[events.follow]\non = false\n[events.raid]\non = false\n";
        let told =
            |events: &str, world: &str| Config::read(&format!("{ENE}{events}"), Some(world)).unwrap().off_but_seen();
        let says = told(off, "").unwrap();
        for part in ["[events.follow] brings `spark`", "[events.raid] brings `fireworks`", "[effects.<name>]"] {
            assert!(says.contains(part), "{says}");
        }
        assert!(!says.contains("events.sub") && !says.contains('\n'), "{says}");
        let both = told(off, "[effects.rain]\nby = ['raid']").unwrap();
        assert!(both.contains("[events.raid] brings `rain` and `fireworks`"), "{both}");

        let quiet = "[effects.spark]\nby = ['host']\n[effects.fireworks]\non = false\n";
        for (events, world) in [("", ""), ("[events]", ""), (off, quiet)] {
            assert_eq!(told(events, world), None, "{events} {world}");
        }
    }

    #[test]
    fn what_was_in_pulse_toml_and_is_now_in_world_toml_is_told() {
        for (old, says) in [
            ("theme = 'plain'\n[chat]", "`theme` is now in world.toml"),
            ("[chat]\n[world]", "[world] is now world.toml"),
            ("theme = 'plain'\n[world.effects.rain]", "`theme` and [world] are now in world.toml"),
        ] {
            let why = Config::parse(old).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
        assert!(Config::read("[chat]", Some("them = 'plain'")).unwrap_err().starts_with("world.toml: line 1"));
    }

    #[test]
    fn a_component_without_its_table_is_told_with_what_it_needs() {
        let told = |text: &str, world: &str| Config::read(text, Some(world)).unwrap().waiting();
        let cards = "[views.wide]\ndeck-job = {}\ndeck-vote = {}";
        assert_eq!(
            told("[vote]", cards),
            ["the component deck-job has nothing to show without [session] or [task] in pulse.toml"]
        );
        assert_eq!(told(&format!("[chat]\n{ENE}"), "[views.wide]\nchat = {}\npersona = {}"), Vec::<String>::new());
        assert!(told("[chat]", "")[0].contains("nothing is on screen"));
        assert_eq!(Config::parse("[chat]").unwrap().waiting(), Vec::<String>::new(), "the owner chose none of them");
        // Something of the owner may fill it.
        let rule =
            |kind: &str| format!("[[when]]\nhear = 'a.b'\nsay = 'stage.put'\nbody = {{ id = 'x', kind = '{kind}' }}\n");
        let pass = |say: &str| format!("[[pass]]\nwho = 'lamp'\nkey = 'k'\nsay = ['{say}']\n");
        for (text, lines) in [(rule("notice"), 0), (rule("job"), 1), (pass("stage.*"), 0), (pass("lamp.lit"), 1)] {
            assert_eq!(told(&text, "[views.wide]\ndeck-hint = {}").len(), lines, "{text}");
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
            ("[mic]\nlisten = ['hear']", "[mic] needs a persona"),
            ("[twitch]\nchannel = ''", "channel"),
            ("[twitch]\nchannel = 'c'\nclient_id = 'https://dev.twitch.tv/x'", "only the Client ID"),
            ("[vote]\nabout = ['scene']", "expected `weather` or `theme`"),
            ("[vote]\nabout = []", "`about` needs"),
            ("[vote]\nmin_voters = 0", "at least 1"),
            ("[[pass]]\nwho = 'x'", "the [[pass]] for x needs a `key`"),
            ("[[pass]]\nwho = 'x'\nkey = ''", "needs a `key`"),
            ("[[pass]]\nwho = 'x'\nkey = 'k'\nrun = ['p']", "Delete `key`"),
            ("[[pass]]\nwho = 'x'\nrun = ['p']\n[[pass]]\nwho = 'x'\nkey = 'k'", "two [[pass]] for x"),
        ];
        let with_a_persona = [
            ("[digest]\nday_ends = 24\n[claude]\napi_key = 'k'", "`day_ends` must be 0 to 23"),
            ("[responder]", "[responder] needs `api_key`"),
            ("[digest]\n[claude]\napi_key = ''", "[digest] needs `api_key`"),
        ];
        let alone = alone.map(|(text, says)| (text.to_string(), says));
        let with_a_persona = with_a_persona.map(|(text, says)| (format!("{ENE}{text}"), says));
        for (text, says) in alone.into_iter().chain(with_a_persona) {
            let why = Config::parse(&text).unwrap_err();
            assert!(why.contains(says), "{text:?}: {why}");
        }
    }

    #[test]
    fn hints_need_something_that_viewers_can_do() {
        assert!(Config::parse("[hints]").is_ok(), "something on screen moves with chat");
        let vote = "[vote]\nabout = ['theme']\n[hints]\n";
        for text in ["[hints]", vote] {
            assert!(
                Config::read(text, Some("[views.wide]\nchat = {}")).unwrap_err().contains("nothing to tell"),
                "{text}"
            );
        }
        let asked = format!("{vote}[[when]]\nrest_seconds = 9\ndo = '!vote'");
        assert!(Config::read(&asked, Some("[views.wide]\nchat = {}")).is_ok());
    }

    #[test]
    fn a_feature_that_nothing_sets_off_is_told() {
        let told = |rules: &str| {
            let config = Config::parse(&format!("{ENE}[idle]\n[reader]\n[vote]\n[hints]\n{rules}")).unwrap();
            config.unasked().iter().map(|line| line.split(' ').next().unwrap().into()).collect::<Vec<String>>()
        };
        assert_eq!(told(""), ["[idle]", "[reader]", "[vote]", "[hints]"]);
        let rule = "[[when]]\nrest_seconds = 9\ndo = ['!idle', '!vote theme']\n";
        assert_eq!(told(&format!("{rule}[[pass]]\nwho = 'x'\nkey = 'k'\nsay = ['do.*']")), Vec::<String>::new());
        assert_eq!(told(rule), ["[reader]", "[hints]"]);
    }

    #[test]
    fn a_theme_is_one_line_and_only_a_known_name() {
        let theme = |world: &str| Config::read("[chat]", Some(world)).map(|config| config.world.theme);
        assert_eq!(theme(""), Ok(Theme::default()));
        assert_eq!(theme("theme = 'signal-ghost'").unwrap().name(), "signal-ghost");
        let why = theme("theme = 'neon'").unwrap_err();
        assert!(why.contains("\"neon\" is no theme") && why.contains("amber-terminal"), "{why}");
        assert!(theme("theme = '../x'").unwrap_err().contains("small letters"));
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
            ["twitch.chat", "do.session", "persona.speak", "persona.done", "vote.open", "vote.result", "vote.soon"]
        {
            let two = format!(
                "pass = [{{ who = 'a', key = 'k', say = ['{topic}'] }}, {{ who = 'b', key = 'k', say = ['**'] }}]"
            );
            let why = Config::parse(&two).unwrap_err();
            assert!(why.contains(topic) && why.contains("a, b"), "{why}");
        }
    }
}
