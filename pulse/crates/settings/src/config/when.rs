use super::{Config, Table};
use pulse_wire::topic;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// A rule of the owner: when one thing is said, say another. It has one condition at most. What needs more is a program.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct When {
    pub hear: String,
    /// One value of what is heard, which must be a number above this one.
    above: Option<BTreeMap<String, f64>>,
    /// From one time to the next. What is heard in between is not kept for later.
    #[serde(default)]
    pub rest_seconds: u64,
    pub say: String,
    /// Texts in it may have `{name}` where a value of what is heard goes.
    #[serde(default)]
    pub body: Map<String, Value>,
}

impl When {
    /// The value and what it must be above, if there is a condition.
    pub fn above(&self) -> Option<(&str, f64)> {
        self.above.iter().flatten().next().map(|(name, than)| (name.as_str(), *than))
    }

    fn check(&self) -> Result<(), String> {
        let words: Vec<_> = self.hear.split('.').collect();
        let star = |(at, word): (usize, &&str)| *word == "*" || *word == "**" && at + 1 == words.len();
        let plain: Vec<_> = words.iter().enumerate().map(|one| if star(one) { "x" } else { one.1 }).collect();
        if !topic::valid(&plain.join(".")) {
            return Err(format!("{:?} is no topic to `hear`. Write one like \"room.heat\" or \"room.*\"", self.hear));
        }
        if !topic::valid(&self.say) {
            return Err(format!("{:?} is no topic to `say`. Write a whole one, like \"room.hot\"", self.say));
        }
        if topic::matches(&self.hear, &self.say) {
            return Err(format!("it would hear its own {:?}, and never end", self.say));
        }
        if self.above.as_ref().is_some_and(|above| above.len() != 1) {
            return Err("`above` takes one value, like { celsius = 25 }".into());
        }
        Ok(())
    }
}

impl Table for When {
    /// All of them, because only the first stands for the feature.
    fn check(&self, config: &Config) -> Result<(), String> {
        let told = |rule: &When| rule.check().map_err(|why| format!("the [[when]] that hears {:?}: {why}", rule.hear));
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
        ] {
            let why = Config::parse(&format!("{good}[[when]]\n{rule}")).unwrap_err();
            assert!(why.contains(says), "{rule}: {why}");
        }
    }
}
