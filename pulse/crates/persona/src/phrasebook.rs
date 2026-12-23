//! Lines the host wrote for the persona, picked by mood weight. A line rests after it
//! is said. The pick is seeded, so a logged seed replays the same choices.

use crate::thanks::Lines;
use pulse_link::rng::Rng;
use pulse_wire::persona::Mood;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phrase {
    pub text: String,
    #[serde(default)]
    pub mood: Mood,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default = "half_hour")]
    cooldown_minutes: u64,
    /// How often each mood comes up. Unlisted moods weigh 1, and 0 silences one.
    #[serde(default)]
    weights: HashMap<Mood, u32>,
    #[serde(default, rename = "line")]
    lines: Vec<Phrase>,
    #[serde(default)]
    events: Lines,
}

/// The host's words for subs, gifts, raids and followers, or her own where the file has none.
pub fn events(text: &str) -> Result<Lines, String> {
    let file: File = toml::from_str(text).map_err(|e| e.to_string())?;
    file.events.check()?;
    Ok(file.events)
}

fn half_hour() -> u64 {
    30
}

#[derive(Clone)]
pub struct Phrasebook {
    lines: Vec<(Phrase, u32)>,
    said: Vec<Option<u64>>,
    cooldown_ms: u64,
    rng: Rng,
}

impl Phrasebook {
    pub fn parse(text: &str, seed: u64) -> Result<Self, String> {
        let file: File = toml::from_str(text).map_err(|e| e.to_string())?;
        let weigh = |p: Phrase| {
            let weight = file.weights.get(&p.mood).copied().unwrap_or(1);
            (p, weight)
        };
        let lines: Vec<_> = file.lines.into_iter().map(weigh).collect();
        Ok(Self {
            said: vec![None; lines.len()],
            lines,
            cooldown_ms: file.cooldown_minutes * 60_000,
            rng: Rng::new(seed),
        })
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// A rested line, or nothing when every line is still resting.
    pub fn pick(&mut self, now: u64) -> Option<Phrase> {
        let rested = |i: usize| self.said[i].is_none_or(|at| now.saturating_sub(at) >= self.cooldown_ms);
        let ready: Vec<(usize, u64)> =
            (0..self.lines.len()).filter(|&i| rested(i)).map(|i| (i, u64::from(self.lines[i].1))).collect();
        let total: u64 = ready.iter().map(|(_, w)| w).sum();
        if total == 0 {
            return None;
        }
        let mut roll = self.rng.range(0, total);
        let (i, _) = ready.into_iter().find(|&(_, w)| roll.checked_sub(w).map(|rest| roll = rest).is_none())?;
        self.said[i] = Some(now);
        Some(self.lines[i].0.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOK: &str = "cooldown_minutes = 1\nweights = { happy = 9, sad = 0 }\n\
        line = [{ text = 'a' }, { text = 'b', mood = 'happy' }, { text = 'c', mood = 'sad' }]";

    fn run(seed: u64, times: u64) -> Vec<String> {
        let mut book = Phrasebook::parse(BOOK, seed).unwrap();
        (0..times).map(|i| book.pick(i * 60_000).unwrap().text).collect()
    }

    #[test]
    fn the_same_seed_makes_the_same_choices() {
        assert_eq!(run(5, 50), run(5, 50));
        assert_ne!(run(5, 50), run(6, 50));
    }

    #[test]
    fn weights_bias_the_pick_and_zero_silences() {
        let said = run(1, 1000);
        let count = |t| said.iter().filter(|s| *s == t).count();
        assert!(count("b") > 800 && count("a") > 50, "a {} b {}", count("a"), count("b"));
        assert_eq!(count("c"), 0);
    }

    #[test]
    fn a_line_rests_after_it_is_said() {
        let mut book = Phrasebook::parse(BOOK, 1).unwrap();
        let mut first = vec![book.pick(0).unwrap().text, book.pick(1).unwrap().text];
        first.sort();
        assert_eq!(first, ["a", "b"]);
        assert!(book.pick(2).is_none());
        assert!(book.pick(60_001).is_some());
    }
}
