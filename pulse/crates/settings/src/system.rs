//! `system.toml`: how the parts behave. The file is the only home of these values, and the program has a copy of it for
//! whoever has none. What follows from others is worked out here and is no value of its own.

use crate::config::Model;
use pulse_core::{Limits, bus::Tuning, secret::explain};
use serde::Deserialize;
use std::sync::OnceLock;
use toml::{Table, Value};

pub const FILE: &str = "system.toml";
const SHIPPED: &str = include_str!("../../../system.toml");

/// What each value may be, by its table and its name. The tables of all models share theirs. Every value needs one.
const RANGES: &[(&str, &str, f64, f64)] = &[
    ("hub", "signals_per_second", 50.0, 1_000.0),
    ("hub", "queue", 256.0, 65_536.0),
    ("hub", "log", 1_024.0, 65_536.0),
    ("hub", "chain_length", 8.0, 32.0),
    ("hub", "chain_width", 64.0, 1_024.0),
    ("hub", "restart_seconds", 1.0, 60.0),
    ("hub", "restart_most_seconds", 1.0, 600.0),
    ("hub", "rejoin_seconds", 1.0, 600.0),
    ("mouth", "queue", 1.0, 100.0),
    ("mouth", "gap_seconds", 0.0, 60.0),
    ("mouth", "repeat_seconds", 0.0, 3_600.0),
    ("mouth", "longest_clip_seconds", 5.0, 120.0),
    ("mouth", "reply_gap_seconds", 0.0, 600.0),
    ("mouth", "read_gap_seconds", 0.0, 600.0),
    ("mouth", "recap_gap_seconds", 0.0, 600.0),
    ("mouth", "idle_gap_seconds", 0.0, 600.0),
    ("mouth", "reply_late_seconds", 5.0, 600.0),
    ("mouth", "read_late_seconds", 5.0, 600.0),
    ("mouth", "late_seconds", 5.0, 600.0),
    ("thanks", "together_seconds", 0.0, 60.0),
    ("thanks", "names", 1.0, 10.0),
    ("mic", "caption_most_seconds", 2.0, 60.0),
    ("mic", "before_seconds", 1.0, 60.0),
    ("chat", "letters", 20.0, 78.0),
    ("chat", "lines_at_once", 1.0, 50.0),
    ("chat", "active_minutes", 1.0, 60.0),
    ("chat", "read_letters", 20.0, 150.0),
    ("chat", "read_within_seconds", 10.0, 600.0),
    ("chat", "recap_messages", 10.0, 100.0),
    ("chat", "recap_each", 1.0, 100.0),
    ("chat", "recap_letters", 60.0, 250.0),
    ("votes", "notice_seconds", 0.0, 600.0),
    ("votes", "countdown_seconds", 1.0, 30.0),
    ("world", "effect_most_seconds", 30.0, 600.0),
    ("world", "raid_seconds", 5.0, 600.0),
    ("hints", "show_seconds", 5.0, 120.0),
    ("hints", "rest_minutes", 1.0, 240.0),
    ("memory", "exchanges", 1.0, 30.0),
    ("memory", "minutes", 1.0, 120.0),
    ("memory", "talk_bytes", 500.0, 8_000.0),
    ("memory", "always_letters", 500.0, 8_000.0),
    ("memory", "learned_letters", 500.0, 8_000.0),
    ("memory", "today_letters", 500.0, 8_000.0),
    ("memory", "days_letters", 500.0, 8_000.0),
    ("memory", "days", 1.0, 60.0),
    ("memory", "full_notes", 10.0, 200.0),
    ("memory", "worth_notes", 1.0, 10.0),
    ("memory", "retry_minutes", 1.0, 1_440.0),
    ("memory", "recap_notes", 1.0, 10.0),
    ("memory", "tidied_lines", 3.0, 40.0),
    ("memory", "raid_viewers", 1.0, 10_000.0),
    ("memory", "asked_notes", 1.0, 100.0),
    ("memory", "jobs", 10.0, 5_000.0),
    ("memory", "jobs_letters", 0.0, 8_000.0),
    ("memory", "found_report_letters", 0.0, 3_000.0),
    ("memory", "found_lines", 1.0, 100.0),
    ("memory", "found_bytes", 500.0, 16_000.0),
    ("jobs", "look_seconds", 5.0, 60.0),
    ("jobs", "lost_looks", 2.0, 60.0),
    ("jobs", "goal_letters", 100.0, 4_000.0),
    ("jobs", "least_usd", 0.01, 5.0),
    ("jobs", "stands_minutes", 1.0, 1_440.0),
    ("jobs", "stands_most", 1.0, 100.0),
    ("jobs", "rounds", 1.0, 500.0),
    ("jobs", "task_minutes", 10.0, 1_440.0),
    ("twitch", "retry_seconds", 1.0, 60.0),
    ("twitch", "retry_most_seconds", 1.0, 600.0),
    ("twitch", "silence_seconds", 10.0, 300.0),
    ("twitch", "followers_each", 1.0, 20.0),
    ("twitch", "crowd_quiet_seconds", 1.0, 60.0),
    ("twitch", "crowd_most_seconds", 5.0, 600.0),
    ("voice", "clip_seconds", 2.0, 120.0),
    ("voice", "kept_megabytes", 10.0, 10_000.0),
    ("claude", "request_seconds", 20.0, 300.0),
    ("claude", "answer_seconds", 2.0, 60.0),
    ("claude", "answer_haiku_seconds", 2.0, 60.0),
    ("claude", "lookup_haiku_seconds", 2.0, 60.0),
    ("claude", "answer_tokens", 500.0, 16_000.0),
    ("claude", "recap_tokens", 500.0, 16_000.0),
    ("claude", "tidy_tokens", 500.0, 16_000.0),
    ("claude", "pick_tokens", 500.0, 16_000.0),
    ("claude.price", "input", 0.01, 1_000.0),
    ("claude.price", "output", 0.01, 1_000.0),
];

#[derive(Debug, Deserialize)]
pub struct System {
    pub hub: Tuning,
    pub mouth: Mouth,
    pub thanks: Thanks,
    pub mic: Mic,
    pub chat: Chat,
    pub votes: Votes,
    pub world: World,
    pub hints: Hints,
    pub memory: Memory,
    pub jobs: Jobs,
    pub twitch: Twitch,
    pub voice: Voice,
    pub claude: Claude,
}

#[derive(Debug, Deserialize)]
pub struct Mouth {
    pub queue: usize,
    pub gap_seconds: u64,
    pub repeat_seconds: u64,
    pub longest_clip_seconds: u64,
    pub reply_gap_seconds: u64,
    pub read_gap_seconds: u64,
    pub recap_gap_seconds: u64,
    pub idle_gap_seconds: u64,
    pub reply_late_seconds: u64,
    pub read_late_seconds: u64,
    pub late_seconds: u64,
}

#[derive(Debug, Deserialize)]
pub struct Thanks {
    pub together_seconds: u64,
    pub names: usize,
}

#[derive(Debug, Deserialize)]
pub struct Mic {
    pub caption_most_seconds: u64,
    pub before_seconds: u64,
}

#[derive(Debug, Deserialize)]
pub struct Chat {
    pub letters: usize,
    pub lines_at_once: usize,
    pub active_minutes: u64,
    pub read_letters: usize,
    pub read_within_seconds: u64,
    pub recap_messages: usize,
    pub recap_each: usize,
    pub recap_letters: usize,
}

impl Chat {
    /// How often the wall draws. Soon enough that a viewer sees no delay.
    pub const TICK_MS: u64 = 200;
}

#[derive(Debug, Deserialize)]
pub struct Votes {
    pub notice_seconds: u64,
    pub countdown_seconds: u64,
}

#[derive(Debug, Deserialize)]
pub struct World {
    pub effect_most_seconds: u64,
    pub raid_seconds: u64,
}

#[derive(Debug, Deserialize)]
pub struct Hints {
    pub show_seconds: u64,
    pub rest_minutes: u64,
}

#[derive(Debug, Deserialize)]
pub struct Memory {
    pub exchanges: usize,
    pub minutes: u64,
    pub talk_bytes: usize,
    pub always_letters: usize,
    pub learned_letters: usize,
    pub today_letters: usize,
    pub days_letters: usize,
    pub days: usize,
    pub full_notes: usize,
    pub worth_notes: usize,
    pub retry_minutes: u64,
    pub recap_notes: usize,
    pub tidied_lines: usize,
    pub raid_viewers: u32,
    pub asked_notes: usize,
    pub jobs: usize,
    pub jobs_letters: usize,
    pub found_report_letters: usize,
    pub found_lines: usize,
    pub found_bytes: usize,
}

#[derive(Debug, Deserialize)]
pub struct Jobs {
    pub look_seconds: u64,
    pub lost_looks: u8,
    pub goal_letters: usize,
    pub least_usd: f64,
    pub stands_minutes: u64,
    pub stands_most: usize,
    pub rounds: usize,
    pub task_minutes: u64,
}

#[derive(Debug, Deserialize)]
pub struct Twitch {
    pub retry_seconds: u64,
    pub retry_most_seconds: u64,
    pub silence_seconds: u64,
    pub followers_each: usize,
    pub crowd_quiet_seconds: u64,
    pub crowd_most_seconds: u64,
}

#[derive(Debug, Deserialize)]
pub struct Voice {
    pub clip_seconds: u64,
    pub kept_megabytes: u64,
}

#[derive(Debug, Deserialize)]
pub struct Claude {
    pub request_seconds: u64,
    answer_seconds: u64,
    answer_haiku_seconds: u64,
    lookup_haiku_seconds: u64,
    pub answer_tokens: u64,
    pub recap_tokens: u64,
    pub tidy_tokens: u64,
    pub pick_tokens: u64,
    price: Prices,
}

#[derive(Debug, Deserialize)]
struct Prices {
    opus: Price,
    sonnet: Price,
    haiku: Price,
    fallback: Price,
}

/// Dollars for a million tokens.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Price {
    pub input: f64,
    pub output: f64,
}

impl Claude {
    /// How long an answer may take, and with a lookup, which is two calls together.
    pub fn answer_seconds(&self, model: Model, lookup: bool) -> u64 {
        match (model, lookup) {
            (Model::Haiku, false) => self.answer_haiku_seconds,
            (Model::Haiku, true) => self.lookup_haiku_seconds,
            (Model::Sonnet | Model::Opus, _) => self.answer_seconds,
        }
    }

    /// `None` is a model that Pulse never asks for, which took over.
    pub fn price(&self, model: Option<Model>) -> Price {
        match model {
            Some(Model::Opus) => self.price.opus,
            Some(Model::Sonnet) => self.price.sonnet,
            Some(Model::Haiku) => self.price.haiku,
            None => self.price.fallback,
        }
    }
}

impl System {
    /// The longest from a question until its answer is said: it is made, it waits for the mouth, and some more.
    pub fn question_ms(&self) -> u64 {
        let claude = &self.claude;
        let made = claude.answer_seconds.max(claude.answer_haiku_seconds).max(claude.lookup_haiku_seconds);
        (made + 10 + self.mouth.reply_late_seconds) * 1_000
    }

    /// The longest from an offer until its line is over, and some more.
    pub fn line_ms(&self) -> u64 {
        (self.mouth.late_seconds + self.mouth.longest_clip_seconds + 30) * 1_000
    }

    pub fn longest_clip_ms(&self) -> u64 {
        self.mouth.longest_clip_seconds * 1_000
    }

    /// Causes are remembered for as long as two model calls in a row take, at 1,000 signals a second.
    pub fn causes(&self) -> usize {
        (2 * self.claude.request_seconds as usize * 1_000).next_power_of_two()
    }

    pub fn limits(&self) -> Limits {
        Limits { causes: self.causes(), ..Limits::tuned(&self.hub) }
    }

    /// The card of a job is renewed at each look, so it goes away by itself if this program does.
    pub fn job_card_ms(&self) -> u64 {
        6 * self.jobs.look_seconds * 1_000
    }

    fn parse(text: &str) -> Result<Self, String> {
        let own: Table = toml::from_str(text).map_err(|e| explain(text, &e))?;
        let mut all: Table = toml::from_str(SHIPPED).expect("a test reads it");
        // A file from before an update lacks what is new, and gets it from the copy.
        lay_over(&mut all, own, "")?;
        in_range(&all, "")?;
        let system: Self = Value::Table(all).try_into().map_err(|e: toml::de::Error| e.message().to_string())?;
        system.check()?;
        Ok(system)
    }

    /// Values that depend on each other.
    fn check(&self) -> Result<(), String> {
        let (hub, claude) = (&self.hub, &self.claude);
        if hub.restart_most_seconds < hub.restart_seconds {
            return Err("[hub] `restart_most_seconds` must be at least `restart_seconds`".into());
        }
        let twitch = &self.twitch;
        if twitch.retry_most_seconds < twitch.retry_seconds {
            return Err("[twitch] `retry_most_seconds` must be at least `retry_seconds`".into());
        }
        if twitch.crowd_most_seconds < twitch.crowd_quiet_seconds {
            return Err("[twitch] `crowd_most_seconds` must be at least `crowd_quiet_seconds`".into());
        }
        // Each new line takes an old one down.
        let wall = 2 * self.chat.lines_at_once as u64 * (1_000 / Chat::TICK_MS);
        if wall > hub.signals_per_second.into() {
            return Err(format!(
                "[chat] `lines_at_once` makes {wall} signals a second, and `signals_per_second` under [hub] is only {}",
                hub.signals_per_second
            ));
        }
        if claude.lookup_haiku_seconds < claude.answer_haiku_seconds {
            return Err("[claude] `lookup_haiku_seconds` must be at least `answer_haiku_seconds`".into());
        }
        if claude.answer_seconds.max(claude.lookup_haiku_seconds) > claude.request_seconds {
            return Err("[claude] an answer must not take longer than `request_seconds`".into());
        }
        let (most, price) = (claude.price.fallback, &claude.price);
        if [price.opus, price.sonnet].iter().any(|one| one.input > most.input || one.output > most.output) {
            return Err("[claude.price.fallback] must not be below the price of Opus or Sonnet".into());
        }
        Ok(())
    }
}

/// Puts what `own` says over `all`, which has every name there is.
pub(crate) fn lay_over(all: &mut Table, own: Table, table: &str) -> Result<(), String> {
    for (name, value) in own {
        let path = if table.is_empty() { name.clone() } else { format!("{table}.{name}") };
        let names = all.keys().cloned().collect::<Vec<_>>().join(", ");
        match (all.get_mut(&name), value) {
            (None, _) => return Err(format!("there is no `{path}`. There are: {names}")),
            (Some(Value::Table(all)), Value::Table(own)) => lay_over(all, own, &path)?,
            (Some(Value::Table(_)), _) => return Err(format!("`{path}` is a table, so write [{path}]")),
            (Some(old), value) => *old = value,
        }
    }
    Ok(())
}

fn range(table: &str, name: &str) -> Option<(f64, f64)> {
    let is_in = |of: &str| table.strip_prefix(of).is_some_and(|rest| rest.is_empty() || of == "claude.price");
    RANGES.iter().find(|(of, one, ..)| is_in(of) && *one == name).map(|(_, _, least, most)| (*least, *most))
}

fn in_range(values: &Table, table: &str) -> Result<(), String> {
    for (name, value) in values {
        if let Value::Table(inner) = value {
            in_range(inner, &if table.is_empty() { name.clone() } else { format!("{table}.{name}") })?;
            continue;
        }
        let (least, most) = range(table, name).ok_or_else(|| format!("[{table}] `{name}` has no range"))?;
        let whole = least.fract() == 0.0;
        let number = match value {
            Value::Integer(n) => Some(*n as f64),
            Value::Float(n) if !whole => Some(*n),
            _ => None,
        };
        if !number.is_some_and(|n| (least..=most).contains(&n)) {
            let kind = if whole { "a whole number, " } else { "" };
            return Err(format!("[{table}] `{name}` must be {kind}{least} to {most}"));
        }
    }
    Ok(())
}

static SYSTEM: OnceLock<System> = OnceLock::new();

/// Takes the owner's file. Call it before anything looks at a value.
pub fn open(text: &str) -> Result<(), String> {
    let system = System::parse(text).map_err(|why| format!("{FILE}: {why}"))?;
    SYSTEM.set(system).map_err(|_| format!("{FILE} was read too late, which is a mistake in Pulse"))
}

pub fn get() -> &'static System {
    SYSTEM.get_or_init(|| System::parse(SHIPPED).unwrap_or_else(|e| panic!("{FILE}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_of_the_file_says_its_range() {
        System::parse(SHIPPED).unwrap();
        let (mut table, mut seen) = ("", 0);
        for line in SHIPPED.lines().filter(|line| !line.starts_with('#') && !line.is_empty()) {
            if let Some(name) = line.strip_prefix('[') {
                table = name.trim_end_matches(']');
                continue;
            }
            let (name, rest) = line.split_once(" = ").unwrap();
            let (least, most) = range(table, name).unwrap_or_else(|| panic!("{table} {name} has no range"));
            let told = rest.split_once("# ").unwrap().1;
            assert!(told.starts_with(&format!("{least} to {most}")), "{line}");
            seen += 1;
        }
        // The prices of four models share two ranges.
        assert_eq!(seen, RANGES.len() + 6, "a range has no value");
    }

    #[test]
    fn what_follows_from_others_moves_with_them() {
        let system = System::parse("").unwrap();
        assert_eq!((system.question_ms(), system.longest_clip_ms(), system.causes()), (60_000, 30_000, 128 * 1024));
        assert_eq!(system.job_card_ms(), 60_000);
        assert_eq!(system.limits(), Limits::default(), "a hub without the file");
        let slow = System::parse("[claude]\nrequest_seconds = 120\nanswer_seconds = 45").unwrap();
        assert_eq!((slow.question_ms(), slow.causes()), (85_000, 256 * 1024));
        assert_eq!(System::parse("[mouth]\nreply_late_seconds = 60").unwrap().question_ms(), 90_000);
        assert_eq!(slow.claude.recap_tokens, system.claude.recap_tokens, "what a file leaves out stays");
    }

    #[test]
    fn a_value_that_cannot_work_is_named_with_what_is_allowed() {
        for (text, says) in [
            ("[hub]\nqueue = 1", "[hub] `queue` must be a whole number, 256 to 65536"),
            ("[hub]\nqueue = -1", "[hub] `queue` must be"),
            ("[mouth]\ngap_seconds = 1.5", "a whole number, 0 to 60"),
            ("[mouth]\nqueue = 'x'", "[mouth] `queue` must be"),
            ("[claude.price.haiku]\ninput = 0", "[claude.price.haiku] `input` must be 0.01 to 1000"),
            ("[claude.price.haiku]\ninput = nan", "`input` must be"),
            ("[claude.price.opus]\noutput = 30", "[claude.price.fallback] must not be below"),
            ("[claude]\nanswer_seconds = 60\nrequest_seconds = 30", "longer than `request_seconds`"),
            ("[claude]\nlookup_haiku_seconds = 3", "at least `answer_haiku_seconds`"),
            ("[hub]\nrestart_seconds = 60", "at least `restart_seconds`"),
            ("[chat]\nlines_at_once = 6", "makes 60 signals a second"),
            ("[twitch]\nretry_seconds = 60", "[twitch] `retry_most_seconds` must be at least"),
            ("[twitch]\ncrowd_most_seconds = 5\ncrowd_quiet_seconds = 9", "`crowd_most_seconds` must be at least"),
            ("[hub]\nqeue = 9", "there is no `hub.qeue`. There are: "),
            ("[ears]", "there is no `ears`. There are: "),
            ("hub = 1", "write [hub]"),
            ("[hub]\nqueue = ", "line 2"),
        ] {
            let why = System::parse(text).unwrap_err();
            assert!(why.contains(says), "{text}: {why}");
        }
    }
}
