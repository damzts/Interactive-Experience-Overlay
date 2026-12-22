//! `pulse.toml`: passes, host identity and limits, in one file.

use crate::{
    lint::lint,
    pass::{Pass, Passes},
};
use pulse_wire::persona::Mood;
use serde::Deserialize;
use std::collections::HashMap;

pub const DEFAULT_BIND: &str = "127.0.0.1:7777";

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Loopback unless the owner asks for LAN access.
    #[serde(default = "default_bind")]
    pub bind: String,
    /// Nodes the hub runs in its own process.
    #[serde(default)]
    pub nodes: Vec<String>,
    /// Extra browser origins that may open a socket, needed only for LAN access.
    #[serde(default)]
    pub origins: Vec<String>,
    #[serde(default)]
    pub host: Host,
    #[serde(default)]
    pub twitch: Option<Twitch>,
    #[serde(default)]
    pub persona: Persona,
    #[serde(default)]
    pub mic: Option<Mic>,
    #[serde(default)]
    pub errand: Option<Errand>,
    #[serde(default)]
    pub digest: Digest,
    #[serde(default)]
    pub responder: Responder,
    #[serde(default)]
    pub claude: Claude,
    #[serde(default)]
    pub voice: Option<Voice>,
    #[serde(default, rename = "pass")]
    passes: Vec<Pass>,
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
    /// The most to spend between one start of the hub and the next.
    pub max_usd: f64,
}

impl Default for Digest {
    fn default() -> Self {
        Self { model: Model::default(), every_minutes: 10, min_messages: 8, max_usd: 0.5 }
    }
}

/// The programs that listen to the host. Each is a program and its arguments.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mic {
    /// Prints the path of a WAV file for each thing said.
    pub record: Vec<String>,
    /// Gets that path as its last argument and prints what was said.
    pub transcribe: Vec<String>,
}

/// Jobs the host hands to a cloud agent, which works on one GitHub repository.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Errand {
    /// A fine-grained token for that repository only.
    #[serde(default)]
    pub github_token: String,
    /// `https://github.com/owner/name`
    pub repo: String,
    /// The branch it starts from, and opens pull requests into.
    pub base: String,
    #[serde(default)]
    pub model: Model,
    /// The most one errand may spend.
    #[serde(default = "default_errand_usd")]
    pub max_usd: f64,
}

// Not derived: the token must not reach a log.
impl std::fmt::Debug for Errand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Errand").field("repo", &self.repo).field("base", &self.base).finish_non_exhaustive()
    }
}

fn default_errand_usd() -> f64 {
    5.0
}

/// The account the model features use.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Claude {
    /// Without one, nothing is ever sent.
    pub api_key: Option<String>,
}

/// Answering viewers who speak to the persona.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Responder {
    /// The word a viewer uses to speak to her.
    pub name: String,
    pub model: Model,
    /// The least time between two calls.
    pub gap_seconds: u64,
    /// The same viewer is not answered again within this.
    pub viewer_gap_seconds: u64,
    /// The most to spend between one start of the hub and the next.
    pub max_usd: f64,
}

impl Default for Responder {
    fn default() -> Self {
        Self { name: "ene".into(), model: Model::default(), gap_seconds: 30, viewer_gap_seconds: 120, max_usd: 0.5 }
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

/// What the `twitch` node reads, needed only when it is listed in `nodes`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Twitch {
    /// Channel login, without `#`.
    pub channel: String,
}

/// The speech program the `voice` node runs, needed only when it is listed.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    /// Program and arguments; `{out}` becomes the WAV file to write. The line is on stdin.
    pub command: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Persona {
    /// A line containing any of these, ignoring case, is never said.
    #[serde(default)]
    pub deny: Vec<String>,
    /// Folder of pictures, relative to this file.
    #[serde(default)]
    pub media: Option<String>,
    /// A picture inside `media` for each mood. Moods without one use `neutral`'s.
    #[serde(default)]
    pub avatar: HashMap<Mood, String>,
    /// The host-written lines the `idle` node picks from, relative to this file.
    #[serde(default)]
    pub phrasebook: Option<String>,
    /// How long the persona is quiet before it says one. Zero is never.
    #[serde(default = "default_idle_seconds")]
    pub idle_seconds: u64,
    /// Read chat unasked once this many fit messages arrived. Zero is only on `!read`.
    #[serde(default = "default_read_every")]
    pub read_every: u64,
}

fn default_read_every() -> u64 {
    1
}

fn default_idle_seconds() -> u64 {
    90
}

fn default_bind() -> String {
    DEFAULT_BIND.into()
}

impl Config {
    /// What an open hub runs without a file. It has no passes: the hub is given open ones.
    pub fn open(nodes: &[&str]) -> Self {
        Self { bind: DEFAULT_BIND.into(), nodes: nodes.iter().map(|n| n.to_string()).collect(), ..Default::default() }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let config: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        if config.passes.is_empty() {
            return Err("no [[pass]] entries: the hub is closed by default".into());
        }
        if config.passes.iter().any(|p| p.key.as_deref() == Some("")) {
            return Err("a pass has an empty key".into());
        }
        lint(&config.passes)?;
        if !config.persona.avatar.is_empty() && config.persona.media.is_none() {
            return Err("[persona] avatar needs `media`, the folder the pictures are in".into());
        }
        if config.nodes.iter().any(|n| n == "twitch") {
            if config.twitch.as_ref().is_none_or(|t| t.channel.is_empty()) {
                return Err("`nodes` lists twitch: set `channel` under [twitch]".into());
            }
            if config.key("twitch").is_none() {
                return Err("`nodes` lists twitch: it needs a [[pass]] with a key".into());
            }
        }
        Ok(config)
    }

    /// The password a separate node process presents when it joins as `who`.
    pub fn key(&self, who: &str) -> Option<&str> {
        self.passes.iter().find(|p| p.who == who)?.key.as_deref()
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
    fn refuses_configs_that_would_be_open_or_misread() {
        assert!(Config::parse("").is_err(), "no passes");
        assert!(Config::parse("[[pass]]\nwho = 'x'\nkey = ''\n").is_err(), "empty key");
        assert!(Config::parse(&format!("bnid = '0.0.0.0:1'\n{ONE}")).is_err(), "typo");
    }

    #[test]
    fn a_listed_twitch_node_needs_a_channel_and_a_key() {
        let listed = format!("nodes = ['twitch']\n{ONE}");
        assert!(Config::parse(&listed).unwrap_err().contains("channel"));
        assert!(Config::parse(&format!("{listed}[twitch]\nchannel = 'c'\n")).is_ok());
        let keyless = "nodes = ['twitch']\ntwitch = { channel = 'c' }\npass = [{ who = 'twitch' }]";
        assert!(Config::parse(keyless).unwrap_err().contains("key"));
    }

    #[test]
    fn reserved_topics_have_at_most_one_sayer() {
        for topic in ["twitch.chat", "host.cmd", "persona.speak", "persona.done"] {
            let two = format!("pass = [{{ who = 'a', say = ['{topic}'] }}, {{ who = 'b', say = ['**'] }}]");
            let why = Config::parse(&two).unwrap_err();
            assert!(why.contains(topic) && why.contains("a, b"), "{why}");
        }
    }

    #[test]
    fn the_example_file_parses() {
        Config::parse(include_str!("../../../pulse.example.toml")).unwrap();
    }
}
