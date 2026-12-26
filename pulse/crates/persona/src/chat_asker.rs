//! Passes on the questions that chat left open. She asks the host one of them when nobody is
//! talking, and once the host has answered she says whose it was. No model is called.

use crate::host_gate::is_host;
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::{
    Language,
    cast::{Cast, Who},
    rest::Rests,
    system,
    text::clean,
};
use pulse_wire::{
    Signal,
    digest::{self, Question, Ready},
    host::{self, Cmd, Command},
    persona::{self, Done, Offer, Outcome, Speak},
    twitch::{self, Chat, Origin, Removed},
};
use serde_json::json;
use std::{collections::VecDeque, time::Duration};

fn stale_ms() -> u64 {
    system::get().asker.waits_minutes * 60_000
}

/// An offer that nobody takes up is given back.
const OFFER_MS: u64 = 2_000;
const MAX_ASKED: usize = 30;
const CREDIT_CHARS: usize = 100;

struct Waiting {
    question: Question,
    since: u64,
}

/// Where the question of the moment stands.
#[derive(Default)]
enum Turn {
    #[default]
    Free,
    /// The mouth may still drop it.
    Offered { line_id: String, what: Waiting, at: u64 },
    /// She is saying it.
    Asking { line_id: String, question: Question },
    /// The host may answer until `until`, and last did at `answered`.
    Listening { viewer: String, about: Option<Origin>, until: u64, answered: Option<u64> },
}

pub struct Asker {
    cast: Cast,
    who: Who,
    rests: Rests,
    /// Who asked the question of the moment, and so credits its viewer.
    by: Option<String>,
    /// Between two questions.
    gap_ms: u64,
    waiting: VecDeque<Waiting>,
    /// Never asked again.
    asked: VecDeque<String>,
    turn: Turn,
    last_asked: Option<u64>,
    host_spoke: Option<u64>,
    saying: Option<String>,
    she_spoke: Option<u64>,
    made: u64,
}

impl Asker {
    pub fn new(gap_ms: u64, cast: &Cast) -> Self {
        Self {
            cast: cast.clone(),
            who: Who::default(),
            rests: Rests::new(cast),
            by: None,
            gap_ms,
            waiting: VecDeque::new(),
            asked: VecDeque::new(),
            turn: Turn::Free,
            last_asked: None,
            host_spoke: None,
            saying: None,
            she_spoke: None,
            made: 0,
        }
    }

    /// Of whoever asks the question of the moment.
    fn language(&self) -> Language {
        self.cast.get(self.by.as_deref()).language()
    }

    pub fn recap(&mut self, questions: Vec<Question>, now: u64) {
        for question in questions {
            let text = question.text.to_lowercase();
            if !self.asked.contains(&text) && !self.waiting.iter().any(|w| w.question.text.to_lowercase() == text) {
                self.waiting.push_back(Waiting { question, since: now });
            }
        }
        while self.waiting.len() > system::get().asker.waiting {
            self.waiting.pop_front();
        }
    }

    pub fn speaking(&mut self, line_id: &str, now: u64) {
        self.saying = Some(line_id.into());
        self.turn = match std::mem::take(&mut self.turn) {
            Turn::Offered { line_id: ours, what, .. } if ours == line_id => {
                self.asked.push_back(what.question.text.to_lowercase());
                if self.asked.len() > MAX_ASKED {
                    self.asked.pop_front();
                }
                self.last_asked = Some(now);
                Turn::Asking { line_id: ours, question: what.question }
            }
            other => other,
        };
    }

    pub fn finished(&mut self, line_id: &str, outcome: Outcome, now: u64) {
        if self.saying.as_deref() == Some(line_id) {
            self.saying = None;
            self.she_spoke = Some(now);
        }
        self.turn = match std::mem::take(&mut self.turn) {
            Turn::Asking { line_id: ours, question } if ours == line_id => match (outcome, question.viewer) {
                (Outcome::Spoken, Some(viewer)) => Turn::Listening {
                    viewer,
                    about: question.about,
                    until: now + system::get().asker.answer_seconds * 1_000,
                    answered: None,
                },
                _ => Turn::Free,
            },
            Turn::Offered { line_id: ours, what, .. } if ours == line_id => self.give_back(what, now),
            other => other,
        };
    }

    /// Neither asks nor credits what a moderator took away. The mouth drops the line if it waits.
    pub fn forget(&mut self, removed: &Removed) {
        let gone = |about: &Option<Origin>| about.as_ref().is_some_and(|from| removed.covers(from));
        self.waiting.retain(|w| !gone(&w.question.about));
        let about = match &self.turn {
            Turn::Free => return,
            Turn::Offered { what: Waiting { question, .. }, .. } | Turn::Asking { question, .. } => &question.about,
            Turn::Listening { about, .. } => about,
        };
        if gone(about) {
            self.turn = Turn::Free;
        }
    }

    /// It was not said, so it is tried again after another pause.
    fn give_back(&mut self, what: Waiting, now: u64) -> Turn {
        self.waiting.push_front(what);
        self.she_spoke = Some(now);
        Turn::Free
    }

    /// The host said or typed something. It does not matter what.
    pub fn host_spoke(&mut self, now: u64) {
        self.host_spoke = Some(now);
        if let Turn::Listening { answered, .. } = &mut self.turn {
            *answered = Some(now);
        }
    }

    /// An order to her is not an answer, and `shush` ends the matter.
    pub fn ordered(&mut self, cmd: &Command) {
        match &mut self.turn {
            Turn::Listening { .. } if *cmd == Command::Shush => self.turn = Turn::Free,
            Turn::Listening { answered, .. } if *cmd != Command::Talk => *answered = None,
            _ => {}
        }
    }

    /// What to say now, and the topic to offer it on.
    pub fn due(&mut self, now: u64) -> Option<(&'static str, Offer)> {
        let waited = |since: Option<u64>, ms: u64| since.is_none_or(|at| now.saturating_sub(at) >= ms);
        match std::mem::take(&mut self.turn) {
            Turn::Listening { viewer, about, answered: Some(at), .. }
                if waited(Some(at), system::get().asker.pause_seconds * 1_000) =>
            {
                let credit = match self.language() {
                    Language::English => format!("That one was for {viewer}."),
                    Language::Spanish => format!("Esa respuesta era para {viewer}."),
                };
                let text = clean(&credit, &self.cast.deny, CREDIT_CHARS)?;
                return Some((persona::OFFER_ATTENTION, self.line(text, about)));
            }
            Turn::Listening { until, answered: None, .. } if now >= until => {}
            Turn::Offered { what, at, .. } if waited(Some(at), OFFER_MS) => self.turn = self.give_back(what, now),
            Turn::Free => {}
            other => {
                self.turn = other;
                return None;
            }
        }
        self.waiting.retain(|w| now.saturating_sub(w.since) < stale_ms());
        let quiet = self.saying.is_none()
            && waited(self.she_spoke, system::get().asker.own_quiet_seconds * 1_000)
            && waited(self.host_spoke, system::get().asker.host_quiet_seconds * 1_000)
            && waited(self.last_asked, self.gap_ms)
            && self.who.any(|id| self.rests.over(id, now));
        let what = if quiet { self.waiting.pop_front()? } else { return None };
        self.by = self.who.turn_with(|id| self.rests.over(id, now).then_some(())).and_then(|(id, ())| id);
        let text = match self.language() {
            Language::English => format!("Chat wants to know: {}", what.question.text),
            Language::Spanish => format!("El chat pregunta: {}", what.question.text),
        };
        let line = self.line(text, what.question.about.clone());
        self.turn = Turn::Offered { line_id: line.line_id.clone(), what, at: now };
        Some((persona::OFFER_THOUGHT, line))
    }

    fn line(&mut self, text: String, about: Option<Origin>) -> Offer {
        self.made += 1;
        let persona = self.by.clone();
        Offer { line_id: format!("ask-{}", self.made), text, mood: Default::default(), about, persona }
    }
}

pub struct ChatAskerNode {
    asker: Asker,
    host_id: Option<String>,
}

impl ChatAskerNode {
    pub fn new(gap_ms: u64, cast: &Cast, host_id: Option<String>) -> Self {
        Self { asker: Asker::new(gap_ms, cast), host_id }
    }

    pub fn by(mut self, who: Who) -> Self {
        self.asker.who = who;
        self
    }
}

impl Node for ChatAskerNode {
    const WHO: &str = "chat-asker";
    const MAY: Grant = Grant {
        say: &[persona::OFFER_THOUGHT, persona::OFFER_ATTENTION],
        hear: &[digest::READY, twitch::CHAT, twitch::REMOVED, host::CMD, persona::SPEAK, persona::DONE],
        // That the host is speaking is enough. What was said is for others.
        peek: &[host::HEARD, host::HEARING],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(200))
    }

    fn on_signal(&mut self, sig: &Signal, _out: &mut Out) {
        let now = steady_ms();
        match sig.topic.as_str() {
            host::HEARD | host::HEARING => self.asker.host_spoke(now),
            digest::READY => {
                if let Some(ready) = sig.read::<Ready>() {
                    self.asker.recap(ready.questions, now);
                }
            }
            twitch::CHAT => {
                let typed = sig.read::<Chat>().filter(|c| is_host(c, self.host_id.as_deref()));
                if typed.is_some_and(|c| !c.text.starts_with('!')) {
                    self.asker.host_spoke(now);
                }
            }
            twitch::REMOVED => {
                if let Some(removed) = sig.read() {
                    self.asker.forget(&removed);
                }
            }
            host::CMD => {
                if let Some(cmd) = sig.read::<Cmd>() {
                    self.asker.ordered(&cmd.cmd);
                }
            }
            persona::SPEAK => {
                if let Some(speak) = sig.read::<Speak>() {
                    self.asker.rests.spoke(&speak, now);
                    self.asker.speaking(&speak.line_id, now);
                }
            }
            _ => {
                if let Some(done) = sig.read::<Done>() {
                    self.asker.finished(&done.line_id, done.outcome, now);
                }
            }
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if let Some((topic, line)) = self.asker.due(now) {
            out.say(topic, json!(line));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrasebook::tests::cast;
    use pulse_wire::persona::Kind;

    const GAP_MS: u64 = 4 * 60_000;

    /// Kaz speaks English and is the main one. Ene speaks Spanish.
    fn asker(gap_ms: u64) -> Asker {
        Asker::new(gap_ms, &cast(&[("kaz", &[]), ("ene", &["Spanish"])]))
    }

    fn question(text: &str, viewer: Option<&str>) -> Question {
        Question {
            text: text.into(),
            viewer: viewer.map(Into::into),
            about: viewer.map(|id| Origin { id: text.into(), user_id: id.into() }),
        }
    }

    /// What is offered at `now`, as its text. The mouth says it for a second.
    fn says(asker: &mut Asker, now: u64) -> Option<String> {
        let (_, line) = asker.due(now)?;
        asker.speaking(&line.line_id, now);
        asker.finished(&line.line_id, Outcome::Spoken, now + 1_000);
        Some(line.text)
    }

    fn asked_at_zero(viewer: Option<&str>) -> Asker {
        let mut asker = asker(GAP_MS);
        asker.recap(vec![question("When is the boss?", viewer)], 0);
        assert_eq!(says(&mut asker, 0).as_deref(), Some("Chat wants to know: When is the boss?"));
        asker
    }

    #[test]
    fn a_question_waits_until_nobody_is_talking() {
        let mut asker = asker(GAP_MS);
        asker.speaking("recap", 0);
        asker.recap(vec![question("Why?", None)], 0);
        assert!(asker.due(20_000).is_none(), "she is talking");
        asker.finished("recap", Outcome::Spoken, 20_000);
        assert!(asker.due(23_999).is_none());
        asker.host_spoke(22_000);
        assert!(asker.due(29_999).is_none(), "the host just spoke");
        assert_eq!(asker.due(30_000).unwrap().0, persona::OFFER_THOUGHT);
    }

    #[test]
    fn each_question_is_asked_once_with_room_between_them_and_old_ones_are_dropped() {
        let mut asker = asked_at_zero(None);
        let again = || vec![question("when is the BOSS?", None), question("Which car?", None), question("Old?", None)];
        asker.recap(again(), 1_000);
        assert_eq!(says(&mut asker, GAP_MS - 1), None);
        assert_eq!(says(&mut asker, GAP_MS).as_deref(), Some("Chat wants to know: Which car?"));
        assert_eq!(says(&mut asker, stale_ms() + 1_000), None, "the last one went stale");
        asker.recap(again(), stale_ms() + 1_000);
        assert_eq!(says(&mut asker, stale_ms() + 1_000).as_deref(), Some("Chat wants to know: Old?"));
        assert_eq!(says(&mut asker, 2 * stale_ms()), None);
    }

    #[test]
    fn a_question_that_the_mouth_dropped_is_tried_again() {
        let mut asker = asker(GAP_MS);
        asker.recap(vec![question("Why?", None)], 0);
        let (_, line) = asker.due(0).unwrap();
        asker.finished(&line.line_id, Outcome::Dropped, 100);
        assert_eq!(says(&mut asker, 4_099), None);
        asker.due(4_100).unwrap();
        assert_eq!(says(&mut asker, 6_100), None, "nobody took it up");
        assert_eq!(says(&mut asker, 10_100).as_deref(), Some("Chat wants to know: Why?"));
    }

    #[test]
    fn the_viewer_is_credited_once_the_host_has_answered() {
        let mut asker = asked_at_zero(Some("Vee"));
        asker.host_spoke(5_000);
        asker.host_spoke(7_000);
        asker.ordered(&Command::Talk);
        assert!(asker.due(9_999).is_none(), "still answering");
        let (topic, line) = asker.due(10_000).unwrap();
        assert_eq!((topic, line.text.as_str()), (persona::OFFER_ATTENTION, "That one was for Vee."));
        asker.host_spoke(11_000);
        assert!(asker.due(20_000).is_none(), "only once");
    }

    #[test]
    fn whoever_asked_a_question_also_credits_its_viewer() {
        let mut asker = asker(0);
        asker.who = vec!["ene".to_string(), "kaz".into()].into();
        for (now, who) in [(0, "ene"), (100_000, "kaz"), (200_000, "ene")] {
            asker.recap(vec![question(&format!("Why {now}?"), Some("Vee"))], now);
            let (_, asks) = asker.due(now).unwrap();
            asker.speaking(&asks.line_id, now);
            asker.finished(&asks.line_id, Outcome::Spoken, now + 1_000);
            asker.host_spoke(now + 5_000);
            let (_, credits) = asker.due(now + 9_000).unwrap();
            assert_eq!([asks.persona.as_deref(), credits.persona.as_deref()], [Some(who); 2]);
            let said = match who {
                "ene" => [format!("El chat pregunta: Why {now}?"), "Esa respuesta era para Vee.".into()],
                _ => [format!("Chat wants to know: Why {now}?"), "That one was for Vee.".into()],
            };
            assert_eq!([asks.text, credits.text], said, "each in its own language");
        }
    }

    #[test]
    fn a_question_of_a_banned_viewer_is_neither_asked_nor_credited() {
        let ban = Removed::Viewer { user_id: "Vee".into() };
        let mut waiting = asker(GAP_MS);
        waiting.recap(vec![question("Slur?", Some("Vee")), question("Why?", Some("Bo"))], 0);
        waiting.forget(&ban);
        assert_eq!(says(&mut waiting, 0).as_deref(), Some("Chat wants to know: Why?"));

        let mut offered = asker(GAP_MS);
        offered.recap(vec![question("Slur?", Some("Vee"))], 0);
        let (_, line) = offered.due(0).unwrap();
        assert!(ban.covers(line.about.as_ref().unwrap()), "so the mouth drops it");
        offered.forget(&ban);
        offered.finished(&line.line_id, Outcome::Dropped, 100);
        assert!(offered.due(60_000).is_none(), "it is not tried again");

        let mut asked = asked_at_zero(Some("Vee"));
        asked.forget(&ban);
        asked.host_spoke(5_000);
        assert!(asked.due(9_000).is_none());
    }

    #[test]
    fn nobody_is_credited_without_an_answer_or_a_known_viewer() {
        let mut silent = asked_at_zero(Some("Vee"));
        assert!(silent.due(1_000 + system::get().asker.answer_seconds * 1_000).is_none());
        silent.host_spoke(50_000);
        assert!(silent.due(60_000).is_none(), "too late to be the answer");

        for order in [Command::Clear, Command::Shush] {
            let mut ordered = asked_at_zero(Some("Vee"));
            ordered.host_spoke(5_000);
            ordered.ordered(&order);
            assert!(ordered.due(9_000).is_none(), "{order:?} is not an answer");
        }

        let mut unknown = asked_at_zero(None);
        unknown.host_spoke(5_000);
        assert!(unknown.due(9_000).is_none());

        let mut denied = asked_at_zero(Some("BadName"));
        denied.cast.deny = vec!["badname".into()];
        denied.host_spoke(5_000);
        assert!(denied.due(9_000).is_none());
    }

    #[test]
    fn a_question_waits_while_whoever_would_ask_it_rests() {
        let mut personas = cast(&[("kaz", &[])]).personas().to_vec();
        personas[0].rest_seconds = 60;
        let mut asker = Asker::new(0, &Cast::new(Default::default(), personas).unwrap());
        let (persona, line_id, text) = ("kaz".into(), "x".into(), "x".into());
        let line = Speak { persona, line_id, text, kind: Kind::Reply, mood: Default::default(), est_ms: 1_000 };
        asker.rests.spoke(&line, 0);
        asker.recap(vec![question("Why?", None)], 0);
        assert!(asker.due(60_999).is_none());
        assert_eq!(says(&mut asker, 61_000).as_deref(), Some("Chat wants to know: Why?"));
    }
}
