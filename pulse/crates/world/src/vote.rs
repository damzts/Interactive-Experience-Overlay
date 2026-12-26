//! Chat decides something small together. Viewers only choose from a list: a message counts
//! when all of it is `!` and the number of an answer, and nothing else in it is read. Only the
//! counted result acts.

use crate::crowd::Crowd;
use pulse_link::{Grant, Node, Out, PRIVATE, rng::Rng, steady_ms};
use pulse_settings::{Language, cast::Cast, config::Vote, effects::Effect, system, themes};
use pulse_wire::{
    Signal,
    host::{self, Cmd, Command},
    persona::{self, Mood, Offer},
    stage::{self, Answer, VoteProps, VoteState},
    twitch,
    vote::{self, Choice, Open, Outcome, Soon, Subject},
    world::{self, Ask, By},
};
use serde_json::json;
use std::{collections::HashMap, time::Duration};

/// The counts change at most this often, however fast chat is.
const TICK: Duration = Duration::from_millis(500);

fn choices(subject: Subject, weathers: &[Effect]) -> Vec<Choice> {
    match subject {
        Subject::Weather => weathers.iter().map(|effect| Choice::Weather(effect.name.clone())).collect(),
        Subject::Theme => themes::all().iter().cloned().map(Choice::Theme).collect(),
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

    fn shown(&self, language: Language, weathers: &[Effect], now: u64) -> VoteProps {
        let step = system::get().votes.countdown_seconds;
        let seconds_left = self.until.saturating_sub(now).div_ceil(step * 1_000) * step;
        let of = self.choices.len();
        let (text, note) = match language {
            Language::English => (format!("Type !1 to !{of} in chat"), format!("{seconds_left} s left")),
            Language::Spanish => (format!("Escribe de !1 a !{of} en el chat"), format!("Quedan {seconds_left} s")),
        };
        let answers = self.choices.iter().zip(self.counts()).enumerate().map(|(i, (choice, count))| Answer {
            call: format!("!{}", i + 1),
            text: label(language, choice, weathers),
            count,
            won: false,
        });
        let question = title(language, self.subject).into();
        VoteProps { question, text, note, seconds_left, state: VoteState::Open, answers: answers.collect() }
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

    /// Counts the answer in a message, if it is one.
    pub fn hear(&mut self, user_id: &str, text: &str, now: u64) {
        if user_id.is_empty() {
            return;
        }
        if self.config.every_minutes > 0 {
            self.crowd.hear(user_id, now);
        }
        if let Some(ballot) = self.open.as_mut().filter(|b| now < b.until)
            && let Some(choice) = pick(text).filter(|i| *i < ballot.choices.len())
        {
            ballot.votes.insert(user_id.into(), choice);
        }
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
        // Up to half of it later, in case not enough people were there at first.
        let notice_ms = system::get().votes.notice_seconds * 1_000;
        let in_ms = next.checked_sub(now).filter(|ms| (notice_ms / 2..=notice_ms).contains(ms))?;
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
    /// Nobody can be on stream, and then the vote is only on screen.
    cast: Option<Cast>,
    /// Who announced the last vote, and so its result.
    by: Option<String>,
    /// What is on screen while a vote is open, so that only a change is sent.
    shown: Option<VoteProps>,
}

impl VoteNode {
    pub fn new(config: Vote, weathers: Vec<Effect>, cast: Option<Cast>, seed: u64) -> Self {
        Self { votes: Votes::new(config, weathers, seed), cast, by: None, shown: None }
    }

    /// The language of the persona with this id. What is on screen has that of the main one.
    fn language(&self, id: Option<&str>) -> Language {
        self.cast.as_ref().map(|cast| cast.get(id).language()).unwrap_or_default()
    }

    fn show(props: &VoteProps, ttl_ms: u64, out: &mut Out) {
        out.say(stage::PUT, json!({"id": "vote", "kind": "vote", "props": props, "ttl_ms": ttl_ms}));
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

    fn finish(&mut self, ballot: &Ballot, outcome: Option<Outcome>, now: u64, out: &mut Out) {
        self.shown = None;
        let language = self.language(None);
        let weathers = &self.votes.weathers;
        let (text, state) = match (language, &outcome) {
            (Language::English, Some(Outcome { won, votes, voters })) => {
                (format!("{} wins with {votes} of {voters}", label(language, won, weathers)), VoteState::Done)
            }
            (Language::Spanish, Some(Outcome { won, votes, voters })) => {
                (format!("Gana {} con {votes} de {voters}", label(language, won, weathers)), VoteState::Done)
            }
            (Language::English, None) => ("Not enough votes. Nothing changes.".into(), VoteState::Failed),
            (Language::Spanish, None) => ("Faltaron votos. Nada cambia.".into(), VoteState::Failed),
        };
        let ttl_ms = self.votes.config.show_seconds.saturating_mul(1_000);
        let mut props = VoteProps { text, note: String::new(), state, ..ballot.shown(language, weathers, now) };
        for (answer, choice) in props.answers.iter_mut().zip(&ballot.choices) {
            answer.won = outcome.as_ref().is_some_and(|outcome| outcome.won == *choice);
        }
        Self::show(&props, ttl_ms, out);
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
                out.say(world::ASK, json!(Ask { effect, by: By::Vote, size: None }));
            }
        }
    }
}

impl Node for VoteNode {
    const WHO: &str = "vote";
    const MAY: Grant = Grant {
        say: &[vote::SOON, vote::OPEN, vote::RESULT, world::ASK, persona::OFFER_REPLY, stage::PUT],
        hear: &[twitch::CHAT, host::CMD],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(TICK)
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if sig.topic == twitch::CHAT {
            let text = |key: &str| sig.body[key].as_str().unwrap_or("");
            self.votes.hear(text("user_id"), text("text"), steady_ms());
        } else if let Some(cmd) = sig.read::<Cmd>().filter(|cmd| cmd.cmd == Command::Vote) {
            let args = cmd.args.to_lowercase();
            // Nothing after it means the next subject in turn.
            let subject = (!args.is_empty()).then(|| serde_json::from_value::<Subject>(json!(args))).transpose();
            match subject {
                Ok(subject) if self.votes.open(subject, steady_ms()) => self.announce(cmd.to, out),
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
            let props = ballot.shown(self.language(None), &self.votes.weathers, now);
            if self.shown.as_ref() != Some(&props) {
                // It outlives the vote a little, so that a crash leaves nothing stuck.
                Self::show(&props, ballot.until.saturating_sub(now) + 2_000, out);
            }
            self.shown = Some(props);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_settings::cast::{Persona, Shared};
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
    fn a_flood_of_votes_is_told_once_a_tick_and_the_result_is_said_once() {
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
        let vote = |mut said: Vec<(String, Value)>| {
            let (topic, body) = said.remove(0);
            assert_eq!((topic.as_str(), &body["id"], &body["kind"]), (stage::PUT, &json!("vote"), &json!("vote")));
            serde_json::from_value::<VoteProps>(body["props"].clone()).unwrap()
        };
        let counts = |vote: &VoteProps| vote.answers.iter().map(|answer| answer.count).collect::<Vec<_>>();
        let open = vote(tick(&mut node, now));
        assert_eq!((open.state, counts(&open)), (VoteState::Open, vec![0, 0, 0]));
        for i in 0..1_000 {
            let said = chat(&mut node, twitch::CHAT, json!({"user_id": i.to_string(), "text": "!2"}));
            assert!(said.is_empty());
        }
        let shown = vote(tick(&mut node, now));
        assert_eq!(counts(&shown), [0, 1_000, 0]);
        assert_eq!((shown.answers[1].call.as_str(), shown.answers[1].text.as_str()), ("!2", "wind"));
        assert!(tick(&mut node, now).is_empty(), "nothing changed");

        let end = tick(&mut node, now + 2 * MINUTE);
        assert_eq!(
            end.iter().map(|(topic, _)| topic.as_str()).collect::<Vec<_>>(),
            [stage::PUT, persona::OFFER_REPLY, vote::RESULT, world::ASK]
        );
        assert_eq!(end[1].1["persona"], "ene", "whoever announced it");
        assert_eq!(end[0].1["ttl_ms"], 20_000);
        let over = vote(end[..1].to_vec());
        assert_eq!(
            (over.state, over.answers.iter().map(|answer| answer.won).collect::<Vec<_>>()),
            (VoteState::Done, vec![false, true, false])
        );
        assert_eq!(end[2].1, json!({"about": "weather", "pick": "wind", "votes": 1000, "voters": 1000}));
        assert_eq!(end[3].1, json!({"effect": "wind", "by": "vote"}));
        assert!(tick(&mut node, now + 2 * MINUTE).is_empty());
        let next = chat(&mut node, host::CMD, json!({"cmd": "vote", "args": ""}));
        assert_eq!(next[0].1["persona"], "kaz");
    }

    #[test]
    fn a_vote_is_in_the_language_of_main_and_a_line_in_that_of_whoever_says_it() {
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
            let texts = |body: &Value| {
                let answers = body["props"]["answers"].as_array().cloned().unwrap_or_default();
                let all = [body, &body["props"]].into_iter().chain(&answers).filter_map(|one| one["text"].as_str());
                all.map(String::from).collect::<Vec<_>>()
            };
            said.iter().flat_map(|(_, body)| texts(body)).collect::<Vec<_>>()
        };
        let signs = ["Escribe de !1 a !3 en el chat", "lluvia", "viento", "nieve"];
        let opens = ["Chat, vote on the weather! The answers are on screen."];
        let kaz = [&opens[..], &signs, &["Gana lluvia con 1 de 1"], &signs[1..]].concat();
        assert_eq!(vote(true), [&kaz[..], &["The votes are in. Chat chose rain!"]].concat());
        let ene = [&["¡Chat, a votar por el clima! Las opciones están en pantalla."][..], &signs].concat();
        assert_eq!(vote(false), [&ene[..], &["Faltaron votos. Nada cambia."], &signs[1..]].concat());
    }
}
