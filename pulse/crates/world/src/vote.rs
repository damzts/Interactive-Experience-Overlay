//! Chat decides something small together. Viewers only choose from a list: a message counts
//! when all of it is `!` and the number of an answer, and nothing else in it is read. Only the
//! counted result acts.

use crate::crowd::Crowd;
use pulse_core::{Language, cast::Cast, config::Vote, effects::Effect};
use pulse_link::{Grant, Node, Out, PRIVATE, rng::Rng, steady_ms};
use pulse_wire::{
    Signal, host,
    persona::{self, Mood, Offer},
    stage::{self, Area, CardTone, SignProps, Theme},
    twitch,
    vote::{self, Choice, Open, Outcome, Soon, Subject},
    world::{self, Ask, By, Perch},
};
use serde_json::json;
use std::{collections::HashMap, time::Duration};

/// A vote that opens by itself is announced this long before, or up to a minute later than that.
const NOTICE_MS: u64 = 2 * 60_000;
/// The signs change at most this often, however fast chat is.
const TICK: Duration = Duration::from_millis(500);
/// The least time between two birds that go to a sign, so that a raid leaves room for the counts.
const PERCH_GAP_MS: u64 = 50;
/// Of the question. An answer has this and its number.
const SIGN: &str = "vote";
/// The countdown moves in steps of this many seconds.
const COUNTDOWN_S: u64 = 5;

fn choices(subject: Subject, weathers: &[Effect]) -> Vec<Choice> {
    match subject {
        Subject::Weather => weathers.iter().map(|effect| Choice::Weather(effect.name.clone())).collect(),
        Subject::Theme => Theme::ALL.map(Choice::Theme).to_vec(),
    }
}

/// What a vote decides on, as it goes in a sentence.
pub(crate) fn about(language: Language, subject: Subject) -> &'static str {
    match (language, subject) {
        (Language::English, Subject::Weather) => "the weather",
        (Language::English, Subject::Theme) => "how the stream looks",
        (Language::Spanish, Subject::Weather) => "el clima",
        (Language::Spanish, Subject::Theme) => "el aspecto del stream",
    }
}

fn title(language: Language, subject: Subject) -> &'static str {
    match (language, subject) {
        (Language::English, Subject::Weather) => "Vote: weather",
        (Language::English, Subject::Theme) => "Vote: theme",
        (Language::Spanish, Subject::Weather) => "Votación: clima",
        (Language::Spanish, Subject::Theme) => "Votación: aspecto",
    }
}

/// The prop of an answer, counted from zero, and the place that it is.
fn sign(answer: usize) -> String {
    format!("{SIGN}-{}", answer + 1)
}

/// A theme keeps its name, because `!theme` takes no other.
fn label(language: Language, choice: &Choice, weathers: &[Effect]) -> String {
    match choice {
        Choice::Theme(theme) => theme.name().replace('-', " "),
        Choice::Weather(name) => {
            weathers.iter().find(|effect| effect.name == *name).map_or(name.as_str(), |e| e.called(language)).into()
        }
    }
}

/// The answer a message picks, counted from zero. "!2" and nothing around it, so that "2",
/// "1 more game" and "!2 pls" stay chat.
fn pick(text: &str) -> Option<usize> {
    // Some chat programs add an invisible character, so that the same message can be sent twice.
    match text.trim_matches(|c: char| c.is_whitespace() || c == '\u{e0000}').as_bytes() {
        [b'!', digit @ b'1'..=b'9'] => Some(usize::from(digit - b'1')),
        _ => None,
    }
}

/// A question that is open.
struct Ballot {
    subject: Subject,
    choices: Vec<Choice>,
    until: u64,
    /// The last answer of each viewer, by `user_id`.
    votes: HashMap<String, usize>,
}

impl Ballot {
    fn counts(&self) -> Vec<u32> {
        let mut counts = vec![0; self.choices.len()];
        self.votes.values().for_each(|choice| counts[*choice] += 1);
        counts
    }

    /// Nobody wins below `min` voters. A tie is drawn by lot.
    fn outcome(&self, min: usize, rng: &mut Rng) -> Option<Outcome> {
        let counts = self.counts();
        let most = *counts.iter().max()?;
        if most == 0 || self.votes.len() < min {
            return None;
        }
        let tied: Vec<usize> = (0..counts.len()).filter(|i| counts[*i] == most).collect();
        let won = self.choices[tied[rng.range(0, tied.len() as u64) as usize]].clone();
        Some(Outcome { won, votes: most, voters: self.votes.len() as u32 })
    }

    /// The question, and then each of its answers.
    fn signs(&self, language: Language, weathers: &[Effect], now: u64) -> Vec<SignProps> {
        let left = self.until.saturating_sub(now).div_ceil(COUNTDOWN_S * 1_000) * COUNTDOWN_S;
        let of = self.choices.len();
        let (text, note) = match language {
            Language::English => (format!("Type !1 to !{of} in chat"), format!("{left} s left")),
            Language::Spanish => (format!("Escribe de !1 a !{of} en el chat"), format!("Quedan {left} s")),
        };
        let on = "line".to_string();
        let title = title(language, self.subject).into();
        let question = SignProps { on: on.clone(), title, text, note, tone: CardTone::Asks, of, ..Default::default() };
        let answers = self.choices.iter().zip(self.counts()).enumerate().map(|(i, (choice, count))| SignProps {
            on: on.clone(),
            title: format!("!{}", i + 1),
            text: label(language, choice, weathers),
            at: i + 1,
            of,
            count: Some(count),
            ..Default::default()
        });
        std::iter::once(question).chain(answers).collect()
    }
}

/// When to ask, what to ask, and what came out.
pub struct Votes {
    config: Vote,
    /// The answers about the weather.
    weathers: Vec<Effect>,
    rng: Rng,
    open: Option<Ballot>,
    crowd: Crowd,
    /// When to ask unasked. Unset until the first tick.
    next_at: Option<u64>,
    /// The `next_at` that was announced.
    announced: Option<u64>,
    /// How many votes there were, which also picks the next subject.
    asked: usize,
}

impl Votes {
    pub fn new(config: Vote, weathers: Vec<Effect>, seed: u64) -> Self {
        let (rng, crowd) = (Rng::new(seed), Crowd::default());
        Self { config, weathers, rng, open: None, crowd, next_at: None, announced: None, asked: 0 }
    }

    fn every_ms(&self) -> u64 {
        self.config.every_minutes.saturating_mul(60_000)
    }

    /// The answer that this message gave, counted from zero, if it changed the count.
    pub fn hear(&mut self, user_id: &str, text: &str, now: u64) -> Option<usize> {
        if user_id.is_empty() {
            return None;
        }
        if self.config.every_minutes > 0 {
            self.crowd.hear(user_id, now);
        }
        let ballot = self.open.as_mut().filter(|b| now < b.until)?;
        let choice = pick(text).filter(|i| *i < ballot.choices.len())?;
        (ballot.votes.insert(user_id.into(), choice) != Some(choice)).then_some(choice)
    }

    fn in_turn(&self) -> Option<Subject> {
        self.config.about.get(self.asked % self.config.about.len().max(1)).copied()
    }

    /// Asks about `subject`, or about the next one in turn. False if a vote is open already, or
    /// if this is not something to vote on here.
    pub fn open(&mut self, subject: Option<Subject>, now: u64) -> bool {
        let subject = subject.or(self.in_turn()).filter(|s| self.config.about.contains(s));
        let Some(subject) = subject.filter(|_| self.open.is_none()) else { return false };
        self.asked += 1;
        let until = now.saturating_add(self.config.seconds.saturating_mul(1_000));
        self.open = Some(Ballot { subject, choices: choices(subject, &self.weathers), until, votes: HashMap::new() });
        true
    }

    /// Opens a vote if it is time and chat is active.
    pub fn due(&mut self, now: u64) -> bool {
        let every = self.every_ms();
        let next = *self.next_at.get_or_insert(now.saturating_add(every));
        if every == 0 || self.open.is_some() || now < next {
            return false;
        }
        self.crowd.there(now) >= self.config.min_voters && self.open(None, now)
    }

    /// The vote that will open by itself in a while, once. Only if enough people will still count as
    /// there by then, so that what viewers are told comes true.
    pub fn coming(&mut self, now: u64) -> Option<Soon> {
        let next = self.next_at.filter(|at| self.open.is_none() && self.announced != Some(*at))?;
        let in_ms = next.checked_sub(now).filter(|ms| (NOTICE_MS / 2..=NOTICE_MS).contains(ms))?;
        let about = self.in_turn()?;
        if self.crowd.there(next) < self.config.min_voters {
            return None;
        }
        self.announced = Some(next);
        Some(Soon { about, in_ms })
    }

    /// Ends the vote if its time is up.
    fn close(&mut self, now: u64) -> Option<(Ballot, Option<Outcome>)> {
        let ballot = self.open.take_if(|b| b.until <= now)?;
        self.next_at = Some(now.saturating_add(self.every_ms()));
        let outcome = ballot.outcome(self.config.min_voters, &mut self.rng);
        Some((ballot, outcome))
    }
}

pub struct VoteNode {
    votes: Votes,
    /// Nobody can be on stream, and then there are only the signs.
    cast: Option<Cast>,
    /// Who announced the last vote, and so its result.
    by: Option<String>,
    /// The signs on screen while a vote is open, so that only a change is sent.
    shown: Vec<SignProps>,
    /// When a bird last went to a sign.
    perched_at: Option<u64>,
}

impl VoteNode {
    pub fn new(config: Vote, weathers: Vec<Effect>, cast: Option<Cast>, seed: u64) -> Self {
        Self { votes: Votes::new(config, weathers, seed), cast, by: None, shown: vec![], perched_at: None }
    }

    /// The language of the persona with this id. The signs are in that of the main one.
    fn language(&self, id: Option<&str>) -> Language {
        self.cast.as_ref().map(|cast| cast.get(id).language()).unwrap_or_default()
    }

    fn show(id: &str, props: &SignProps, ttl_ms: u64, out: &mut Out) {
        out.say(stage::PUT, json!({"id": id, "kind": "sign", "area": Area::Board, "props": props, "ttl_ms": ttl_ms}));
    }

    fn offer(&self, part: &str, text: String, out: &mut Out) {
        let line_id = format!("vote-{}-{part}", self.votes.asked);
        let persona = self.by.clone();
        out.say(persona::OFFER_REPLY, json!(Offer { line_id, text, mood: Mood::Excited, about: None, persona }));
    }

    /// Tells chat of the vote that has just opened. `named` is whoever the host told to.
    fn announce(&mut self, named: Option<String>, out: &mut Out) {
        self.by = named.or_else(|| self.votes.config.who.turn());
        let Some(ballot) = &self.votes.open else { return };
        let language = self.language(self.by.as_deref());
        let (subject, for_ms) = (ballot.subject, self.votes.config.seconds.saturating_mul(1_000));
        let what = about(language, subject);
        let text = match language {
            Language::English => format!("Chat, vote on {what}! The answers are on screen."),
            Language::Spanish => format!("¡Chat, a votar por {what}! Las opciones están en pantalla."),
        };
        self.offer("open", text, out);
        out.say(vote::OPEN, json!(Open { about: subject, for_ms }));
    }

    /// The winner stays up beside the result, and the other answers go.
    fn finish(&mut self, ballot: &Ballot, outcome: Option<Outcome>, now: u64, out: &mut Out) {
        self.shown.clear();
        let language = self.language(None);
        let weathers = &self.votes.weathers;
        let (text, tone) = match (language, &outcome) {
            (Language::English, Some(Outcome { won, votes, voters })) => {
                (format!("{} wins with {votes} of {voters}", label(language, won, weathers)), CardTone::Done)
            }
            (Language::Spanish, Some(Outcome { won, votes, voters })) => {
                (format!("Gana {} con {votes} de {voters}", label(language, won, weathers)), CardTone::Done)
            }
            (Language::English, None) => ("Not enough votes. Nothing changes.".into(), CardTone::Failed),
            (Language::Spanish, None) => ("Faltaron votos. Nada cambia.".into(), CardTone::Failed),
        };
        let ttl_ms = self.votes.config.show_seconds.saturating_mul(1_000);
        let mut signs = ballot.signs(language, weathers, now).into_iter();
        if let Some(question) = signs.next() {
            Self::show(SIGN, &SignProps { text, note: String::new(), tone, ..question }, ttl_ms, out);
        }
        for (i, (props, choice)) in signs.zip(&ballot.choices).enumerate() {
            if outcome.as_ref().is_some_and(|outcome| outcome.won == *choice) {
                Self::show(&sign(i), &SignProps { tone, ..props }, ttl_ms, out);
            } else {
                out.say(stage::REMOVE, json!({"id": sign(i)}));
            }
        }
        if let Some(outcome) = outcome {
            let language = self.language(self.by.as_deref());
            let won = label(language, &outcome.won, &self.votes.weathers);
            let text = match language {
                Language::English => format!("The votes are in. Chat chose {won}!"),
                Language::Spanish => format!("Se cerró la votación. ¡El chat eligió {won}!"),
            };
            self.offer("result", text, out);
            out.say(vote::RESULT, json!(outcome));
            if let Choice::Weather(effect) = outcome.won {
                out.say(world::ASK, json!(Ask { effect, by: By::Vote }));
            }
        }
    }
}

impl Node for VoteNode {
    const WHO: &str = "vote";
    const MAY: Grant = Grant {
        say: &[
            vote::SOON,
            vote::OPEN,
            vote::RESULT,
            world::ASK,
            world::PERCH,
            persona::OFFER_REPLY,
            stage::PUT,
            stage::REMOVE,
        ],
        hear: &[twitch::CHAT, host::CMD],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(TICK)
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if sig.topic == twitch::CHAT {
            let text = |key: &str| sig.body[key].as_str().unwrap_or("");
            let now = steady_ms();
            if let Some(answer) = self.votes.hear(text("user_id"), text("text"), now)
                && self.perched_at.is_none_or(|at| now.saturating_sub(at) >= PERCH_GAP_MS)
            {
                self.perched_at = Some(now);
                out.say(world::PERCH, json!(Perch { on: sign(answer) }));
            }
        } else if sig.body["cmd"] == "vote" {
            let args = sig.body["args"].as_str().unwrap_or("").to_lowercase();
            // Nothing after it means the next subject in turn.
            let subject = (!args.is_empty()).then(|| serde_json::from_value::<Subject>(json!(args))).transpose();
            match subject {
                Ok(subject) if self.votes.open(subject, steady_ms()) => {
                    self.announce(sig.body["to"].as_str().map(String::from), out)
                }
                _ => {
                    tracing::warn!(target: PRIVATE, "no vote started: one is open, or {args:?} is not in `about` under [vote]")
                }
            }
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if let Some((ballot, outcome)) = self.votes.close(now) {
            self.finish(&ballot, outcome, now, out);
        } else if self.votes.due(now) {
            self.announce(None, out);
        } else if let Some(soon) = self.votes.coming(now) {
            out.say(vote::SOON, json!(soon));
        }
        if let Some(ballot) = &self.votes.open {
            let signs = ballot.signs(self.language(None), &self.votes.weathers, now);
            for (i, props) in signs.iter().enumerate().filter(|(i, props)| self.shown.get(*i) != Some(*props)) {
                let id = i.checked_sub(1).map_or_else(|| SIGN.into(), sign);
                // It outlives the vote a little, so that a crash leaves nothing stuck.
                Self::show(&id, props, ballot.until.saturating_sub(now) + 2_000, out);
            }
            self.shown = signs;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_core::cast::{Persona, Shared};
    use serde_json::Value;

    const MINUTE: u64 = 60_000;

    /// Three weathers, whatever the real list has.
    fn weathers() -> Vec<Effect> {
        let effect = |name: &str, spanish: &str| {
            let words = |called: &str| json!({"called": called, "say": []});
            json!({"name": name, "english": words(name), "spanish": words(spanish), "seconds": 60, "rest_seconds": 0, "by": ["vote"]})
        };
        serde_json::from_value(json!([effect("rain", "lluvia"), effect("wind", "viento"), effect("snow", "nieve")]))
            .unwrap()
    }

    fn new_votes(config: Vote, seed: u64) -> Votes {
        Votes::new(config, weathers(), seed)
    }

    fn new_node(config: Vote, cast: Option<Cast>, seed: u64) -> VoteNode {
        VoteNode::new(config, weathers(), cast, seed)
    }

    /// A vote on the weather that is open from 0 to 60 seconds and needs three voters.
    fn open() -> Votes {
        let mut votes = new_votes(Vote::default(), 1);
        assert!(votes.open(Some(Subject::Weather), 0));
        votes
    }

    fn result(votes: &mut Votes) -> Option<Outcome> {
        votes.close(MINUTE).expect("its time is up").1
    }

    fn weather(won: &str, votes: u32, voters: u32) -> Option<Outcome> {
        Some(Outcome { won: Choice::Weather(won.into()), votes, voters })
    }

    #[test]
    fn each_viewer_counts_once_with_their_last_vote() {
        let mut votes = open();
        for (who, text) in [("a", "!1"), ("a", "!1"), ("a", "!1"), ("a", "!3"), ("b", "!2"), ("c", " !2 \u{e0000}")] {
            votes.hear(who, text, 1);
        }
        assert_eq!(result(&mut votes), weather("wind", 2, 3));
    }

    #[test]
    fn only_what_changes_the_count_sends_a_bird() {
        let mut votes = open();
        let mut hear = |who: &str, text: &str| votes.hear(who, text, 1);
        assert_eq!((hear("a", "!1"), hear("a", "!1"), hear("a", "hi")), (Some(0), None, None));
        assert_eq!((hear("a", "!3"), hear("b", "!3")), (Some(2), Some(2)), "a new mind, and another viewer");
        assert_eq!((hear("", "!1"), hear("c", "!9")), (None, None));
    }

    #[test]
    fn ordinary_chat_is_never_a_vote() {
        let mut votes = open();
        let chat =
            ["1", "2", "!", "!0", "!4", "!12", "!1!", "!2 please", "1 more game", "! 1", "!+1", "!wind", "I say !1"];
        for (i, text) in chat.iter().enumerate() {
            votes.hear(&format!("viewer-{i}"), text, 1);
        }
        votes.hear("", "!1", 1);
        assert_eq!(result(&mut votes), None);
    }

    #[test]
    fn nobody_wins_with_too_few_voters_or_after_the_end() {
        let mut votes = open();
        votes.hear("a", "!2", 1);
        votes.hear("b", "!2", MINUTE - 1);
        votes.hear("c", "!2", MINUTE);
        assert!(votes.close(MINUTE - 1).is_none(), "still open");
        assert_eq!(result(&mut votes), None);
        let mut enough = open();
        ["a", "b", "c"].iter().for_each(|who| {
            enough.hear(who, "!2", 1);
        });
        assert_eq!(result(&mut enough), weather("wind", 3, 3));
    }

    #[test]
    fn a_tie_goes_to_one_of_the_tied() {
        let mut wins = [0, 0];
        for seed in 0..40 {
            let mut votes = new_votes(Vote::default(), seed);
            votes.open(Some(Subject::Weather), 0);
            [("a", "!1"), ("b", "!1"), ("c", "!3"), ("d", "!3")].iter().for_each(|(who, text)| {
                votes.hear(who, text, 1);
            });
            match result(&mut votes).unwrap().won {
                Choice::Weather(name) if name == "rain" => wins[0] += 1,
                Choice::Weather(name) if name == "snow" => wins[1] += 1,
                other => panic!("{other:?} had no votes"),
            }
        }
        assert!(wins[0] > 5 && wins[1] > 5, "{wins:?}");
    }

    /// Whether a vote opens by itself, with this many viewers writing at `wrote`.
    fn opens(votes: &mut Votes, viewers: usize, wrote: u64, now: u64) -> bool {
        (0..viewers).for_each(|i| {
            votes.hear(&i.to_string(), "hi", wrote);
        });
        votes.due(now)
    }

    #[test]
    fn it_asks_by_itself_only_when_chat_is_active_and_takes_turns() {
        let mut votes = new_votes(Vote::default(), 1);
        assert!(!opens(&mut votes, 9, 0, 0), "not at the start");
        assert!(!opens(&mut votes, 9, 14 * MINUTE, 15 * MINUTE - 1), "too early");
        let mut quiet = new_votes(Vote::default(), 1);
        assert!(!quiet.due(0) && !opens(&mut quiet, 2, 14 * MINUTE, 15 * MINUTE), "two people are not a crowd");
        assert!(!opens(&mut quiet, 9, 15 * MINUTE, 21 * MINUTE), "they left");
        assert!(opens(&mut quiet, 3, 22 * MINUTE, 22 * MINUTE), "as soon as chat wakes up");

        assert!(opens(&mut votes, 3, 15 * MINUTE, 15 * MINUTE));
        assert_eq!(votes.close(16 * MINUTE).unwrap().0.subject, Subject::Weather);
        assert!(!opens(&mut votes, 3, 30 * MINUTE, 31 * MINUTE - 1), "the wait starts at the end");
        assert!(opens(&mut votes, 3, 31 * MINUTE, 31 * MINUTE));
        assert_eq!(votes.close(32 * MINUTE).unwrap().0.subject, Subject::Theme);

        let mut by_hand = new_votes(Vote { every_minutes: 0, ..Vote::default() }, 1);
        assert!(!by_hand.due(0) && !opens(&mut by_hand, 9, 99 * MINUTE, 99 * MINUTE));
    }

    #[test]
    fn a_vote_is_announced_once_and_only_if_it_will_open() {
        let soon = |votes: &mut Votes, viewers: usize, wrote: u64, now: u64| {
            assert!(!opens(votes, viewers, wrote, now));
            votes.coming(now)
        };
        let mut votes = new_votes(Vote::default(), 1);
        assert_eq!(soon(&mut votes, 9, 0, 0), None);
        assert_eq!(soon(&mut votes, 3, 12 * MINUTE, 13 * MINUTE - 1), None, "too early");
        let first = Some(Soon { about: Subject::Weather, in_ms: 2 * MINUTE });
        assert_eq!(soon(&mut votes, 0, 0, 13 * MINUTE), first);
        assert_eq!(soon(&mut votes, 3, 13 * MINUTE, 13 * MINUTE + 1), None, "once");
        assert!(votes.due(15 * MINUTE), "nobody else wrote, and it opens as announced");
        votes.close(16 * MINUTE);
        assert_eq!(votes.coming(29 * MINUTE), None, "nobody is there");
        let second = Some(Soon { about: Subject::Theme, in_ms: MINUTE });
        assert_eq!(soon(&mut votes, 3, 30 * MINUTE, 30 * MINUTE), second, "chat woke up in time");

        let mut leaving = new_votes(Vote::default(), 1);
        leaving.due(0);
        assert_eq!(soon(&mut leaving, 9, 10 * MINUTE, 13 * MINUTE), None, "they will count as gone at 15");
        assert_eq!(soon(&mut leaving, 9, 14 * MINUTE + 1, 14 * MINUTE + 1), None, "too late to be of use");
        let mut by_hand = new_votes(Vote { every_minutes: 0, ..Vote::default() }, 1);
        assert_eq!(soon(&mut by_hand, 9, 0, 0), None, "only the host knows");
    }

    #[test]
    fn one_vote_at_a_time_and_only_about_what_is_there() {
        let mut votes = new_votes(Vote { about: vec![Subject::Theme], ..Vote::default() }, 1);
        assert!(!votes.open(Some(Subject::Weather), 0));
        assert!(votes.open(None, 0));
        assert!(!votes.open(None, 1));
        assert_eq!(votes.close(MINUTE).unwrap().0.subject, Subject::Theme);
    }

    fn chat(node: &mut VoteNode, topic: &str, body: Value) -> Vec<(String, Value)> {
        let sig = Signal { n: 1, at: 0, topic: topic.into(), from: "x".into(), re: None, root: 1, depth: 0, body };
        let mut out = Out::new(Some(1));
        node.on_signal(&sig, &mut out);
        out.drain().into_iter().map(|(topic, body, _)| (topic, body)).collect()
    }

    fn tick(node: &mut VoteNode, now: u64) -> Vec<(String, Value)> {
        let mut out = Out::new(None);
        node.on_tick(now, &mut out);
        out.drain().into_iter().map(|(topic, body, _)| (topic, body)).collect()
    }

    #[test]
    fn a_flood_of_votes_changes_the_signs_once_a_tick_and_the_result_is_said_once() {
        let who = vec!["ene".to_string(), "kaz".into()].into();
        let mut node = new_node(Vote { show_seconds: 20, who, ..Vote::default() }, None, 1);
        let offers = chat(&mut node, host::CMD, json!({"cmd": "vote", "args": "Weather"}));
        assert_eq!(offers[0].1["persona"], "ene");
        assert_eq!(
            offers.iter().map(|(topic, _)| topic.as_str()).collect::<Vec<_>>(),
            [persona::OFFER_REPLY, vote::OPEN]
        );
        assert_eq!(offers[1].1, json!({"about": "weather", "for_ms": MINUTE}));
        let now = steady_ms();
        let signs = tick(&mut node, now);
        let ids: Vec<_> = signs.iter().map(|(_, body)| body["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["vote", "vote-1", "vote-2", "vote-3"], "the question and a sign for each answer");
        let mut birds = vec![];
        for i in 0..1_000 {
            birds.extend(chat(&mut node, twitch::CHAT, json!({"user_id": i.to_string(), "text": "!2"})));
        }
        let most = 1 + (steady_ms() - now) as usize / PERCH_GAP_MS as usize;
        assert!((1..=most).contains(&birds.len()), "{} birds", birds.len());
        assert_eq!(birds[0], (world::PERCH.to_string(), json!({"on": "vote-2"})));
        let signs = tick(&mut node, now);
        assert_eq!((signs.len(), signs[0].0.as_str()), (1, stage::PUT), "only the one that changed");
        let shown = &signs[0].1["props"];
        assert_eq!((&shown["title"], &shown["text"], &shown["count"]), (&json!("!2"), &json!("wind"), &json!(1000)));
        assert!(tick(&mut node, now).is_empty(), "nothing changed");

        let end = tick(&mut node, now + 2 * MINUTE);
        assert_eq!(
            end.iter().map(|(topic, _)| topic.as_str()).collect::<Vec<_>>(),
            [stage::PUT, stage::REMOVE, stage::PUT, stage::REMOVE, persona::OFFER_REPLY, vote::RESULT, world::ASK]
        );
        let end = [&end[2..3], &end[4..]].concat();
        assert_eq!(end[1].1["persona"], "ene", "whoever announced it");
        assert_eq!((&end[0].1["id"], &end[0].1["ttl_ms"]), (&json!("vote-2"), &json!(20_000)), "the winner stays");
        assert_eq!(end[2].1, json!({"about": "weather", "pick": "wind", "votes": 1000, "voters": 1000}));
        assert_eq!(end[3].1, json!({"effect": "wind", "by": "vote"}));
        assert!(tick(&mut node, now + 2 * MINUTE).is_empty());
        let next = chat(&mut node, host::CMD, json!({"cmd": "vote", "args": ""}));
        assert_eq!(next[0].1["persona"], "kaz");
    }

    #[test]
    fn the_signs_are_in_the_language_of_main_and_a_line_in_that_of_whoever_says_it() {
        let speaks =
            |id: &str, language: &str| Persona { languages: vec![language.into()], ..Persona::new(id, id, "a tease") };
        let shared = Shared { main: Some("ene".into()), ..Shared::default() };
        let cast = Cast::new(shared, vec![speaks("ene", "Spanish"), speaks("kaz", "English")]).unwrap();
        let config = Vote { min_voters: 1, who: vec!["kaz".to_string(), "ene".into()].into(), ..Vote::default() };
        let mut node = new_node(config, Some(cast), 1);
        let mut vote = |votes: bool| {
            let opens = chat(&mut node, host::CMD, json!({"cmd": "vote", "args": "weather"}));
            let now = steady_ms();
            if votes {
                chat(&mut node, twitch::CHAT, json!({"user_id": "1", "text": "!1"}));
            }
            let mut said = [opens, tick(&mut node, now), tick(&mut node, now + 2 * MINUTE)].concat();
            said.retain(|(topic, body)| *topic == persona::OFFER_REPLY || body["props"].is_object());
            let text = |body: &Value| body["text"].as_str().or(body["props"]["text"].as_str()).unwrap().to_string();
            said.iter().map(|(_, body)| text(body)).collect::<Vec<_>>()
        };
        let signs = ["Escribe de !1 a !3 en el chat", "lluvia", "viento", "nieve"];
        let opens = ["Chat, vote on the weather! The answers are on screen."];
        let kaz = [&opens[..], &signs, &["Gana lluvia con 1 de 1", "lluvia"]].concat();
        assert_eq!(vote(true), [&kaz[..], &["The votes are in. Chat chose rain!"]].concat());
        let ene = [&["¡Chat, a votar por el clima! Las opciones están en pantalla."][..], &signs].concat();
        assert_eq!(vote(false), [&ene[..], &["Faltaron votos. Nada cambia."]].concat());
    }
}
