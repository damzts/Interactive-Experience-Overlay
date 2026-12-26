//! Looks things up in the days of the memory, by words and by dates. No model and no index: a year of
//! streams is a few hundred short files.

use crate::{
    claude::{Tool, quoted},
    day::{Note, named},
    past::{Past, read},
    record::Entry,
};
use chrono::{Duration, NaiveDate};
use pulse_settings::{system, when::when, words::fold};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{cmp::Reverse, collections::HashSet};

/// Goes with the rules of a request that has such a block.
const FOUND: &str = " The JSON array inside <recalled> tags is what the notes of earlier days have about this, newest first. It is \
part of what you remember and the same rules hold for it. If it is empty, nothing was noted, so say that you do not remember.";

/// Goes with the rules when she may look something up.
const MAY_LOOK: &str = " If somebody asks about something from an earlier stream or an earlier job, and neither <past> nor <recalled> has it, call \
`recall` before you answer, even if you feel sure. Do not call it for anything else. If it finds nothing, say that you do not remember.";

/// Somebody asks for something from before.
const BEFORE: [&str; 16] = [
    "remember when",
    "do you remember",
    "you remember",
    "last stream",
    "last time",
    "the other day",
    "back when",
    "a while ago",
    "te acuerdas",
    "se acuerdan",
    "recuerdas",
    "recuerdan",
    "ultimo stream",
    "stream pasado",
    "la ultima vez",
    "el otro dia",
];

/// Words that are in every question.
const COMMON: &str = "the and for was were are did does have has had been that this these those what when where who which how why \
    with about from into out you your our his her its they them any some all there then than ever remember last time times day days \
    week month year ago today before earlier stream streams thing things get got can could would should not get one \
    los las una uno unos unas del que por para con sin como cuando donde cual cuales cuanto cuantos cuanta cuantas quien quienes \
    fue era son hay han hemos hace esa ese eso esta este esto muy mas nos les sus sobre acuerdas acuerdan recuerdas recuerdan vez \
    veces dia dias semana mes ano hoy antes pasado pasada ultimo ultima otro otra";

/// Whether a word of a question may be meant by one of a note: "finish" and "finished", "voto" and "votos".
fn same(one: &str, other: &str) -> bool {
    let alike = one.chars().zip(other.chars()).take_while(|(a, b)| a == b).count();
    let shorter = one.chars().count().min(other.chars().count());
    one == other || alike >= 4.max(shorter.saturating_sub(2))
}

struct Search {
    words: Vec<String>,
    from: NaiveDate,
    to: NaiveDate,
    /// The days were named, so what is noted for them is an answer even without the words.
    dated: bool,
}

struct Line {
    day: NaiveDate,
    /// Its words, the whole note without its time, and how it is told.
    text: String,
    note: String,
    told: String,
    score: f64,
    has_word: bool,
}

fn worth_it<'a>(words: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let common: HashSet<&str> = COMMON.split_whitespace().collect();
    let mut seen = HashSet::new();
    let words = words.into_iter().flat_map(str::split_whitespace).map(fold);
    words
        .filter(|w| (w.len() > 2 || w.parse::<u32>().is_ok()) && !common.contains(w.as_str()) && seen.insert(w.clone()))
        .collect()
}

/// The first of them, as many as may be sent.
fn within<T>(found: impl Iterator<Item = T>, line: impl Fn(&T) -> &String) -> impl Iterator<Item = T> {
    // The brackets and the commas count as well.
    let mut left = system::get().memory.found_bytes - 2;
    found.take(system::get().memory.found_lines).take_while(move |one| {
        let size = quoted(line(one).as_str()).len() + 1;
        let fits = size <= left;
        left = left.saturating_sub(size);
        fits
    })
}

/// What goes with a question besides what they always know.
#[derive(Default)]
pub(crate) struct Recalled {
    pub block: String,
    pub rules: &'static str,
    /// And the rules for it.
    pub tool: Option<(Tool, &'static str)>,
}

impl Past {
    /// Clear cases are looked up at once, which saves a second call. For the others there is the tool.
    pub(crate) fn recall(&self, question: &str) -> Recalled {
        let (block, found, dated) = match self.asked(question) {
            Some((found, dated)) => (format!("<recalled>{}</recalled>", quoted(found)), FOUND, dated),
            None => (String::new(), "", false),
        };
        // All that there is about a day has been looked at. Words may have a better match.
        Recalled { block, rules: found, tool: self.tool().filter(|_| !dated) }
    }

    /// What the notes have about a question that clearly asks about earlier. Nothing if it does not,
    /// and also if it named no day and nothing was found, because other words may still find it.
    fn asked(&self, question: &str) -> Option<(Vec<String>, bool)> {
        let words: Vec<String> = question.split_whitespace().map(fold).filter(|w| !w.is_empty()).collect();
        let today = self.today();
        let when = when(&words, today);
        let line = format!(" {} ", words.join(" "));
        // "#12" is the pull request or the issue of a job.
        let numbered = question.split_whitespace().any(|word| {
            word.trim_start_matches('(')
                .strip_prefix('#')
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
        });
        let before = numbered || BEFORE.iter().any(|phrase| line.contains(&format!(" {phrase} ")));
        // What there is of today is in the prompt already.
        if when.is_none_or(|when| when.from == today) && !before {
            return None;
        }
        let search = match when {
            Some(when) => Search { words: worth_it(when.rest(&words)), from: when.from, to: when.to, dated: true },
            None => Search {
                words: worth_it(words.iter().map(String::as_str)),
                from: NaiveDate::MIN,
                to: today,
                dated: false,
            },
        };
        let found = self.search(&search);
        (search.dated || !found.is_empty()).then_some((found, search.dated))
    }

    /// At most 20 lines, the newest day first.
    fn search(&self, search: &Search) -> Vec<String> {
        let mut lines: Vec<Line> = vec![];
        for day in self.days().range(search.from..=search.to) {
            let text = read(&self.file(*day));
            for note in text.lines().filter_map(Note::read) {
                if let Some(told) = self.told(note, usize::MAX) {
                    let told = format!("{} {told}", named(*day));
                    let (text, note) = (note.text.into(), Note { time: "", ..note }.written());
                    lines.push(Line { day: *day, text, note, told, score: 0.0, has_word: false });
                }
            }
        }
        for job in self.jobs() {
            let day = job.date().filter(|day| (search.from..=search.to).contains(day));
            if let Some(day) = day
                && let Some(told) = self.told_job(&job, system::get().memory.found_report_letters)
            {
                lines.push(Line { day, text: job.words(), note: String::new(), told, score: 0.0, has_word: false });
            }
        }
        let folded: Vec<Vec<String>> =
            lines.iter().map(|line| line.text.split(|c: char| !c.is_alphanumeric()).map(fold).collect()).collect();
        for word in &search.words {
            let has: Vec<bool> = folded.iter().map(|words| words.iter().any(|w| same(w, word))).collect();
            let many = has.iter().filter(|has| **has).count();
            // A rare word says more. It also counts for the other notes of its day, because a question names
            // the game and asks about the raid.
            let weight = (1.0 + lines.len() as f64 / many.max(1) as f64).ln();
            let days: HashSet<NaiveDate> =
                lines.iter().zip(&has).filter(|(_, has)| **has).map(|(l, _)| l.day).collect();
            for (line, has) in lines.iter_mut().zip(has) {
                line.has_word |= has;
                line.score += if has {
                    weight
                } else if days.contains(&line.day) {
                    weight / 3.0
                } else {
                    0.0
                };
            }
        }
        let any = lines.iter().any(|line| line.has_word);
        if search.dated && !any && search.to - search.from > Duration::days(1) {
            // Many days and no word that helps, so a line about each of them.
            let days = self.days();
            let told = days.range(search.from..=search.to).rev().filter_map(|day| self.day(*day));
            let jobs = self.jobs().into_iter().rev();
            let jobs = jobs.filter(|job| job.date().is_some_and(|day| (search.from..=search.to).contains(&day)));
            return within(told.chain(jobs.filter_map(|job| self.told_job(&job, 0))), |line| line).collect();
        }
        if !search.dated || search.to != search.from {
            lines.retain(|line| line.score > 0.0);
        }
        let mut best: Vec<(usize, Line)> = lines.into_iter().enumerate().collect();
        best.sort_by(|(_, a), (_, b)| b.score.total_cmp(&a.score).then(b.day.cmp(&a.day)));
        if let Some((_, first)) = best.first().filter(|(_, line)| line.has_word && !line.note.is_empty()) {
            self.was_recalled(&first.note);
        }
        let mut best: Vec<(usize, Line)> = within(best.into_iter(), |(_, line)| &line.told).collect();
        // The newest day first, and each day in its order.
        best.sort_by_key(|(at, line)| (Reverse(line.day), *at));
        best.into_iter().map(|(_, line)| line.told).collect()
    }

    /// The tool for questions that nobody could tell from their words alone, and the rules for it. Nothing
    /// while there is no day to look at.
    fn tool(&self) -> Option<(Tool, &'static str)> {
        let first = self.days().first().copied().into_iter().chain(self.jobs().iter().filter_map(Entry::date)).min()?;
        let today = self.today();
        let days = json!({"type": "string", "description": "A day as YYYY-MM-DD, or empty for any"});
        let (past, most) = (self.clone(), system::get().memory.found_lines);
        let tool = Tool {
            name: "recall",
            description: format!(
                "Searches the notes of earlier streams and jobs, from {first} to today, {}, and returns at most {most} of them. \
                 Give a few single words that such a note would have, like the name of a game or a thing, or the number of a pull request, each in English and \
                 in Spanish, because a note may be in either. Give days only if the question does.",
                named(today)
            ),
            input: json!({
                "type": "object",
                "properties": {
                    "words": {"type": "array", "items": {"type": "string"}},
                    "from": days,
                    "to": days,
                },
                "required": ["words", "from", "to"],
                "additionalProperties": false,
            }),
            most: system::get().memory.found_bytes,
            run: Box::new(move |input| past.look_up(input)),
        };
        Some((tool, MAY_LOOK))
    }

    fn look_up(&self, input: &Value) -> String {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Input {
            words: Vec<String>,
            from: String,
            to: String,
        }
        // What is not as it should be is left out. A search for less still finds something.
        let Input { words, from, to } = Input::deserialize(input).unwrap_or_default();
        let (from, to) = (from.parse::<NaiveDate>().ok(), to.parse::<NaiveDate>().ok());
        let dated = from.is_some() || to.is_some();
        let (from, to) = (from.unwrap_or(NaiveDate::MIN), to.unwrap_or(self.today()));
        let search =
            Search { words: worth_it(words.iter().map(String::as_str)), from: from.min(to), to: from.max(to), dated };
        quoted(self.search(&search))
    }
}
