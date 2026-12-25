//! Tells viewers what they can do, one card at a time. It costs nothing: every text is here.

use crate::{crowd::Crowd, vote::about};
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::{Language, system, viewers::Can};
use pulse_wire::{
    Signal, digest, responder,
    stage::{self, NoticeProps},
    twitch,
    vote::{self, Soon},
};
use serde_json::json;
use std::time::Duration;

fn show_ms() -> u64 {
    system::get().hints.show_seconds * 1_000
}

/// What to type for the first of these effects. More would not fit on the card.
fn typed(names: &[String], or: &str) -> String {
    let all: Vec<String> = names.iter().take(3).map(|name| format!("!effect {name}")).collect();
    match all.as_slice() {
        [first @ .., last] if !first.is_empty() => format!("{} {or} {last}", first.join(", ")),
        _ => all.concat(),
    }
}

fn hint(language: Language, can: &Can) -> NoticeProps {
    let (title, text): (String, String) = match (language, can) {
        (Language::English, Can::Call(name)) => (
            format!("Talk to {name}"),
            format!("Write the name in chat, like “{name}, how are you?”, and you may get an answer."),
        ),
        (Language::Spanish, Can::Call(name)) => (
            format!("Habla con {name}"),
            format!("Escribe su nombre en el chat, como “{name}, ¿cómo estás?”, y puede que te conteste."),
        ),
        (Language::English, Can::BeRead) => {
            ("Be heard".into(), "Write something in chat. It may be read out loud.".into())
        }
        (Language::Spanish, Can::BeRead) => {
            ("Hazte oír".into(), "Escribe algo en el chat. Puede que se lea en voz alta.".into())
        }
        (Language::English, Can::Ask) => (
            "Ask the streamer".into(),
            "Leave a question in chat. If it goes unanswered, it may be asked again out loud.".into(),
        ),
        (Language::Spanish, Can::Ask) => (
            "Pregúntale al streamer".into(),
            "Deja tu pregunta en el chat. Si nadie la contesta, puede que se la repitan.".into(),
        ),
        (Language::English, Can::Stir) => ("Join in".into(), "Write in chat, and the world on screen moves.".into()),
        (Language::Spanish, Can::Stir) => {
            ("Participa".into(), "Escribe en el chat y el mundo de la pantalla se mueve.".into())
        }
        (Language::English, Can::Effect(names)) => {
            ("Change the world".into(), format!("Type {} in chat. It works once in a while.", typed(names, "or")))
        }
        (Language::Spanish, Can::Effect(names)) => {
            ("Cambia el mundo".into(), format!("Escribe {} en el chat. Funciona de vez en cuando.", typed(names, "o")))
        }
    };
    NoticeProps { title, text, soon: false }
}

fn coming(language: Language, soon: Soon) -> NoticeProps {
    let what = about(language, soon.about);
    let minutes = (soon.in_ms + 30_000) / 60_000;
    let (title, text) = match language {
        Language::English => {
            let time = if minutes > 1 { format!("{minutes} minutes") } else { "a minute".into() };
            (
                format!("Vote in {time}"),
                format!("Chat decides on {what}. When the answers are here, type !1, !2 or another number."),
            )
        }
        Language::Spanish => {
            let time = if minutes > 1 { format!("{minutes} minutos") } else { "un minuto".into() };
            (
                format!("Votación en {time}"),
                format!("El chat decide {what}. Cuando salgan las opciones, escribe !1, !2 u otro número."),
            )
        }
    };
    NoticeProps { title, text, soon: true }
}

/// Which hint to show, and when.
pub struct Hints {
    every_ms: u64,
    language: Language,
    /// Each with the time until which it is not advertised.
    cans: Vec<(Can, u64)>,
    crowd: Crowd,
    /// Unset until the first tick.
    next_at: Option<u64>,
    /// When the card on screen leaves.
    until: u64,
    /// Where in `cans` to go on.
    turn: usize,
}

impl Hints {
    pub fn new(every_ms: u64, cans: &[Can], language: Language) -> Self {
        let cans = cans.iter().map(|can| (can.clone(), 0)).collect();
        Self { every_ms, language, cans, crowd: Crowd::default(), next_at: None, until: 0, turn: 0 }
    }

    /// Somebody wrote in chat.
    pub fn hear(&mut self, user_id: &str, now: u64) {
        self.crowd.hear(user_id, now);
    }

    /// The hint to show now, if it is time, chat is active, and there is one that works.
    pub fn due(&mut self, now: u64) -> Option<NoticeProps> {
        let next = *self.next_at.get_or_insert(now.saturating_add(self.every_ms));
        if now < next.max(self.until) || self.crowd.there(now) < system::get().hints.active_viewers {
            return None;
        }
        let count = self.cans.len();
        let i = (self.turn..self.turn + count).map(|i| i % count).find(|i| self.cans[*i].1 <= now)?;
        self.turn = i + 1;
        self.next_at = Some(now.saturating_add(self.every_ms));
        self.until = now + show_ms();
        Some(hint(self.language, &self.cans[i].0))
    }

    /// The vote will not wait, so its card takes the place of a hint and leaves the turn alone.
    pub fn vote_soon(&mut self, soon: Soon, now: u64) -> NoticeProps {
        self.until = now + show_ms();
        coming(self.language, soon)
    }

    fn failed(&mut self, what: impl Fn(&Can) -> bool, now: u64) {
        let until = now + system::get().hints.rest_minutes * 60_000;
        self.cans.iter_mut().filter(|(can, _)| what(can)).for_each(|(_, rests)| *rests = until);
    }
}

pub struct HintsNode(Hints);

impl HintsNode {
    pub fn new(every_minutes: u64, cans: &[Can], language: Language) -> Self {
        Self(Hints::new(every_minutes.saturating_mul(60_000), cans, language))
    }
}

fn show(notice: &NoticeProps, out: &mut Out) {
    out.say(stage::PUT, json!({"id": "hint", "kind": "notice", "props": notice, "ttl_ms": show_ms()}));
}

impl Node for HintsNode {
    const WHO: &str = "hints";
    const MAY: Grant = Grant {
        say: &[stage::PUT],
        hear: &[twitch::CHAT, vote::SOON, responder::UNAVAILABLE, digest::UNAVAILABLE],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let now = steady_ms();
        match sig.topic.as_str() {
            twitch::CHAT => self.0.hear(sig.body["user_id"].as_str().unwrap_or(""), now),
            vote::SOON => {
                if let Some(soon) = sig.read() {
                    show(&self.0.vote_soon(soon, now), out);
                }
            }
            responder::UNAVAILABLE => self.0.failed(|can| matches!(can, Can::Call(_)), now),
            digest::UNAVAILABLE => self.0.failed(|can| *can == Can::Ask, now),
            _ => {}
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if let Some(card) = self.0.due(now) {
            show(&card, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_wire::vote::Subject;

    const MINUTE: u64 = 60_000;

    /// Every ten minutes, with this many viewers who have just written, and past the first tick.
    fn hints(cans: &[Can], viewers: usize) -> Hints {
        let mut hints = Hints::new(10 * MINUTE, cans, Language::English);
        assert_eq!(hints.due(0), None, "not at the start");
        write(&mut hints, viewers, 10 * MINUTE);
        hints
    }

    fn write(hints: &mut Hints, viewers: usize, now: u64) {
        (0..viewers).for_each(|i| hints.crowd.hear(&i.to_string(), now));
    }

    fn title(hints: &mut Hints, now: u64) -> Option<String> {
        write(hints, 2, now);
        hints.due(now).map(|card| card.title)
    }

    #[test]
    fn hints_take_turns_at_the_pace_of_the_owner() {
        let mut hints = hints(&[Can::Call("Ene".into()), Can::Stir], 2);
        assert_eq!(title(&mut hints, 10 * MINUTE - 1), None);
        assert_eq!(title(&mut hints, 10 * MINUTE).as_deref(), Some("Talk to Ene"));
        assert_eq!(title(&mut hints, 20 * MINUTE - 1), None);
        assert_eq!(title(&mut hints, 20 * MINUTE).as_deref(), Some("Join in"));
        assert_eq!(title(&mut hints, 30 * MINUTE).as_deref(), Some("Talk to Ene"));
    }

    #[test]
    fn a_chat_of_one_or_a_quiet_one_gets_no_hint_until_it_wakes_up() {
        let mut alone = hints(&[Can::Stir], 1);
        assert_eq!(alone.due(10 * MINUTE), None);
        let mut quiet = hints(&[Can::Stir], 9);
        assert_eq!(quiet.due(15 * MINUTE), None, "they left");
        assert!(title(&mut quiet, 22 * MINUTE).is_some());
    }

    #[test]
    fn what_just_failed_is_not_advertised_for_a_while() {
        let mut hints = hints(&[Can::Call("Ene".into()), Can::Stir], 2);
        hints.failed(|can| matches!(can, Can::Call(_)), 9 * MINUTE);
        assert_eq!(title(&mut hints, 10 * MINUTE).as_deref(), Some("Join in"));
        assert_eq!(title(&mut hints, 20 * MINUTE).as_deref(), Some("Join in"));
        assert_eq!(title(&mut hints, 30 * MINUTE).as_deref(), Some("Talk to Ene"), "it may work again");
        hints.failed(|_| true, 31 * MINUTE);
        assert_eq!(title(&mut hints, 40 * MINUTE), None, "nothing to say is no card");
    }

    #[test]
    fn a_vote_is_announced_at_once_and_a_hint_waits_for_its_card() {
        let mut hints = hints(&[Can::Stir], 2);
        let soon = Soon { about: Subject::Theme, in_ms: 2 * MINUTE };
        assert_eq!(hints.vote_soon(soon, 10 * MINUTE).title, "Vote in 2 minutes");
        assert_eq!(title(&mut hints, 10 * MINUTE + show_ms() - 1), None);
        assert!(title(&mut hints, 10 * MINUTE + show_ms()).is_some());
        let at = |in_ms| coming(hints.language, Soon { in_ms, ..soon }).title;
        assert_eq!(
            [at(119_500), at(89_000), at(61_000)],
            ["Vote in 2 minutes", "Vote in a minute", "Vote in a minute"]
        );
    }

    #[test]
    fn a_stream_without_anything_to_hint_at_still_announces_votes() {
        let mut hints = hints(&[], 9);
        assert_eq!(hints.due(10 * MINUTE), None);
    }

    #[test]
    fn a_hint_has_a_text_in_each_language() {
        assert_eq!(hint(Language::Spanish, &Can::Call("Ene".into())).title, "Habla con Ene");
        let effects = Can::Effect(["rain", "wind", "static", "spark"].map(String::from).to_vec());
        let text = hint(Language::English, &effects).text;
        assert!(text.contains("!effect rain, !effect wind or !effect static in"), "{text}");
    }
}
