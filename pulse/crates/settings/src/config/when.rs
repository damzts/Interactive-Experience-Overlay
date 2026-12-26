use super::{Config, Table};
use crate::{effects, themes};
use pulse_wire::{
    host::{Cmd, Command},
    persona, topic, twitch,
    world::{self, By},
};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// A rule of the owner: when one thing is said or true, say another or use a command. What needs more is a program.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct When {
    /// Without it the rule acts by itself, as long as what is in `facts` holds.
    pub hear: Option<String>,
    /// Values of what is heard that must be exactly these.
    #[serde(default)]
    pub is: BTreeMap<String, Value>,
    /// One value of what is heard, which must be a number above this one.
    above: Option<BTreeMap<String, f64>>,
    /// What must be true on stage, by the id of the fact and the name of the value. A number is the least that it may be.
    #[serde(default, rename = "if")]
    pub facts: BTreeMap<String, BTreeMap<String, Value>>,
    /// For how long all of that has been true without a break.
    #[serde(default)]
    pub for_seconds: u64,
    /// From one time to the next. What is heard in between is not kept for later.
    #[serde(default)]
    pub rest_seconds: u64,
    pub say: Option<String>,
    /// Texts in it may have `{name}` where a value of what is heard goes.
    #[serde(default)]
    pub body: Map<String, Value>,
    /// Commands as the host types them, in place of `say`.
    #[serde(default, rename = "do")]
    pub does: Lines,
}

/// One line, or a list of them.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(from = "OneOrMany")]
pub struct Lines(pub Vec<String>);

#[derive(Deserialize)]
#[serde(untagged, expecting = "expected a text, or a list of texts")]
enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl From<OneOrMany> for Lines {
    fn from(lines: OneOrMany) -> Self {
        Self(match lines {
            OneOrMany::One(line) => vec![line],
            OneOrMany::Many(lines) => lines,
        })
    }
}

/// They change the repository or cannot be undone.
const ONLY_THE_HOST: [Command; 5] = [Command::Session, Command::Task, Command::Round, Command::Cancel, Command::Forget];
/// They ask Claude, which costs money.
const COSTS: [Command; 3] = [Command::Digest, Command::Talk, Command::Tidy];

impl When {
    /// The value and what it must be above, if there is such a condition.
    pub fn above(&self) -> Option<(&str, f64)> {
        self.above.iter().flatten().next().map(|(name, than)| (name.as_str(), *than))
    }

    /// Each line of `do` as a command.
    pub fn commands(&self) -> impl Iterator<Item = Cmd> {
        self.does.0.iter().filter_map(|line| Cmd::typed(line))
    }

    /// Every topic that it says.
    pub fn says(&self) -> impl Iterator<Item = String> {
        let done = self.commands().map(|cmd| match cmd.cmd {
            Command::Effect => world::ASK.into(),
            _ => cmd.topic(),
        });
        self.say.iter().cloned().chain(done)
    }

    /// One that uses a command again and again.
    pub fn every(seconds: u64, cmd: Command) -> Self {
        Self {
            hear: None,
            is: BTreeMap::new(),
            above: None,
            facts: BTreeMap::new(),
            for_seconds: 0,
            rest_seconds: seconds,
            say: None,
            body: Map::new(),
            does: Lines(vec![format!("!{}", cmd.word())]),
        }
    }

    pub fn looks_at_the_stage(&self) -> bool {
        !self.facts.is_empty()
    }

    fn hears(&self, topic: &str) -> bool {
        self.hear.as_ref().is_some_and(|hear| topic::matches(hear, topic))
    }

    /// How a message names this rule.
    fn named(&self) -> String {
        let says = || self.does.0.first().or(self.say.as_ref()).cloned().unwrap_or_default();
        self.hear
            .as_ref()
            .map_or_else(|| format!("without `hear` for {:?}", says()), |hear| format!("that hears {hear:?}"))
    }

    fn check_hear(&self, hear: &str) -> Result<(), String> {
        let words: Vec<_> = hear.split('.').collect();
        let star = |(at, word): (usize, &&str)| *word == "*" || *word == "**" && at + 1 == words.len();
        let plain: Vec<_> = words.iter().enumerate().map(|one| if star(one) { "x" } else { one.1 }).collect();
        if !topic::valid(&plain.join(".")) {
            return Err(format!("{hear:?} is no topic to `hear`. Write one like \"room.heat\" or \"room.*\""));
        }
        Ok(())
    }

    fn check(&self, config: &Config) -> Result<(), String> {
        match &self.hear {
            Some(hear) => self.check_hear(hear)?,
            None if !self.is.is_empty() || self.above.is_some() => {
                return Err("`is` and `above` are about what it hears, so it needs `hear`".into());
            }
            None if self.for_seconds == 0 && self.rest_seconds == 0 => {
                return Err("without `hear` it needs `rest_seconds`, or `if` with `for_seconds`".into());
            }
            None => {}
        }
        if self.for_seconds > 0 && self.facts.is_empty() {
            return Err("`for_seconds` is how long `if` holds, so it needs `if`".into());
        }
        match (&self.say, self.does.0.is_empty()) {
            (None, true) => return Err("it needs a `do`, like \"!say hello\", or a `say`".into()),
            (Some(_), false) => return Err("it has `do` and `say`. Make it two rules".into()),
            (Some(say), _) if !topic::valid(say) => {
                return Err(format!("{say:?} is no topic to `say`. Write a whole one, like \"room.hot\""));
            }
            (Some(say), _) if say.starts_with("do.") => {
                return Err(format!("write {say:?} as a command, like `do = \"!{}\"`", &say[3..]));
            }
            _ => {}
        }
        if !self.does.0.is_empty() && !self.body.is_empty() {
            return Err("`body` goes with `say`. What a command needs is in its line".into());
        }
        for line in &self.does.0 {
            let cmd = Cmd::typed(line);
            let cmd = cmd.ok_or(format!("{line:?} is no command. Write it as in chat, like \"!say hello\""))?;
            self.may(&cmd, config).map_err(|why| format!("{line:?} {why}"))?;
        }
        if let Some(own) = self.says().find(|topic| self.hears(topic)) {
            return Err(format!("it would hear its own {own:?}, and never end"));
        }
        let mut compared = self.is.values().chain(self.facts.values().flat_map(BTreeMap::values));
        if compared.any(|value| value.is_array() || value.is_object()) {
            return Err("`is` and `if` compare texts, numbers, true and false".into());
        }
        if self.above.as_ref().is_some_and(|above| above.len() != 1) {
            return Err("`above` takes one value, like { celsius = 25 }".into());
        }
        Ok(())
    }

    /// Whether a rule like this one may use the command.
    fn may(&self, cmd: &Cmd, config: &Config) -> Result<(), String> {
        let costs = COSTS.contains(&cmd.cmd);
        if ONLY_THE_HOST.contains(&cmd.cmd) {
            return Err("is only for you to type".into());
        }
        // A line of the mouth has no cause, so the hub could not stop such a chain.
        if self.hears(persona::SPEAK) || self.hear.as_ref().is_some_and(|hear| hear.starts_with("persona.")) {
            return Err("cannot follow what a persona says, because that could go on for ever".into());
        }
        if (costs || cmd.cmd == Command::Remember) && self.rest_seconds == 0 {
            return Err("needs `rest_seconds`, because it costs money or stays in the memory".into());
        }
        if costs && self.hears(twitch::CHAT) {
            return Err("costs money, so chat cannot bring it".into());
        }
        match cmd.cmd {
            Command::Effect => {
                let open = effects::open_to(&config.effects(), By::Program);
                let names: Vec<_> = open.iter().map(|effect| effect.name.as_str()).collect();
                let names = if names.is_empty() { "none yet".into() } else { names.join(", ") };
                effects::named(&open, &cmd.args).map(drop).ok_or(format!(
                    "is no effect that a rule may bring. Those are the ones with \"program\" in `by` in world.toml: {names}"
                ))
            }
            Command::Theme if themes::named(&cmd.args).is_none() => {
                Err(format!("names no theme. Those are {}", themes::names()))
            }
            _ => Ok(()),
        }
    }
}

impl Table for When {
    /// All of them, because only the first stands for the feature.
    fn check(&self, config: &Config) -> Result<(), String> {
        let told = |rule: &When| rule.check(config).map_err(|why| format!("the [[when]] {}: {why}", rule.named()));
        config.when.iter().try_for_each(told)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_that_cannot_work_stops_the_start_and_says_why() {
        let good = "[[when]]\nhear = 'a.*'\nsay = 'b.c'\n";
        assert_eq!(Config::parse(good).unwrap().when.len(), 1, "it is enough to turn something on");
        for (rule, says) in [
            ("hear = 'a*'\nsay = 'b.c'", "no topic to `hear`"),
            ("hear = 'a.**.b'\nsay = 'b.c'", "no topic to `hear`"),
            ("hear = 'a.b'\nsay = 'b.*'", "no topic to `say`"),
            ("hear = '**'\nsay = 'b.c'", "never end"),
            ("hear = 'a.b'\nsay = 'b.c'\nabove = { x = 1, y = 2 }", "one value"),
            ("hear = 'a.b'\nsay = 'b.c'\nbelow = { x = 1 }", "below"),
            ("hear = 'a.b'\nsay = 'b.c'\nis = { x = [1] }", "compare"),
            ("hear = 'a.b'", "needs a `do`"),
            ("do = '!clear'", "without `hear` it needs"),
            ("do = '!clear'\nif = { x.y = 1 }", "without `hear` it needs"),
            ("do = '!clear'\nfor_seconds = 9\nrest_seconds = 9", "needs `if`"),
            ("do = '!clear'\nis = { x = 1 }\nrest_seconds = 9", "needs `hear`"),
            ("do = '!clear'\nif = { x.y = [1] }\nrest_seconds = 9", "`if` compare"),
            ("do = '!clear'\nif = { x = 1 }\nrest_seconds = 9", "expected a map"),
            ("hear = 'a.b'\nsay = 'b.c'\ndo = '!clear'", "two rules"),
            ("hear = 'a.b'\nsay = 'do.clear'", "`do = \"!clear\"`"),
            ("hear = 'a.b'\ndo = '!clear'\nbody = { x = 1 }", "`body` goes with"),
            ("hear = 'a.b'\ndo = ['!clear', 'clear']", "\"clear\" is no command"),
            ("hear = 'a.b'\ndo = 1", "a list of texts"),
            ("hear = 'do.*'\ndo = '!lamp'", "never end"),
            ("hear = 'a.b'\ndo = '!task fix it'\nrest_seconds = 9", "only for you"),
            ("hear = 'a.b'\ndo = '!forget'", "only for you"),
            ("hear = 'persona.speak'\ndo = '!say hi'", "go on for ever"),
            ("hear = '*.*'\ndo = '!say hi'", "go on for ever"),
            ("hear = 'a.b'\ndo = '!digest'", "needs `rest_seconds`"),
            ("hear = 'a.b'\ndo = '!remember x'", "needs `rest_seconds`"),
            ("hear = 'twitch.*'\ndo = '!digest'\nrest_seconds = 9", "chat cannot"),
            ("hear = 'a.b'\ndo = '!effect rain'", "\"program\" in `by` in world.toml: none yet"),
            ("hear = 'a.b'\ndo = '!theme nope'", "names no theme"),
        ] {
            let why = Config::parse(&format!("{good}[[when]]\n{rule}")).unwrap_err();
            assert!(why.contains(says), "{rule}: {why}");
        }
    }

    #[test]
    fn a_rule_uses_the_commands_that_are_harmless_or_rest() {
        let rain = "[effects.rain]\nby = ['program']";
        for (rule, says) in [
            ("hear = 'a.b'\ndo = '!say {n} came'", vec!["do.say"]),
            ("if = { voice.quiet = true, chat.viewers = 3 }\nfor_seconds = 90\ndo = '!read'", vec!["do.read"]),
            ("rest_seconds = 900\ndo = '!vote'", vec!["do.vote"]),
            (
                "hear = 'twitch.event'\nis = { kind = 'raid' }\ndo = ['!effect lluvia', '!vote']",
                vec!["world.ask", "do.vote"],
            ),
            ("hear = 'a.b'\ndo = '!digest'\nrest_seconds = 600", vec!["do.digest"]),
            ("hear = 'do.brb'\ndo = ['!say Back soon', '!lamp off']", vec!["do.say", "do.lamp"]),
        ] {
            let config = Config::read(&format!("[[when]]\n{rule}"), Some(rain)).unwrap();
            assert_eq!(config.when[0].says().collect::<Vec<_>>(), says, "{rule}");
        }
    }
}
