//! Opens one window with the viewer's question that a persona is working on. It opens because she took
//! the question and closes when her answer ends. The page only draws it and never reports back.

use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::{Language, system};
use pulse_wire::{
    Signal,
    claude::{self, Thinking, Work},
    persona::{self, Speak},
    responder::{self, Asked},
    stage::{self, QuestionProps},
    twitch::{self, Origin, Removed},
};
use serde_json::{Value, json};

/// How long a question may wait until its answer is said.
fn waiting_ms() -> u64 {
    system::get().question_ms()
}

/// The longest a line may be on, with its clip, and some more.
fn speaking_ms() -> u64 {
    system::get().longest_clip_ms() + 15_000
}

struct Open {
    /// Of the prop. New for each question, so that one can close while the next one opens.
    id: String,
    line_id: String,
    from: Origin,
    /// The chat message, which is also the cause of a failure.
    re: Option<u64>,
    /// Whether what Claude thinks about is still this question.
    thinking: bool,
    /// When the hub takes the window down, whatever was missed here.
    until: u64,
}

impl Open {
    fn put(&self, props: Value, ttl_ms: u64) -> (&'static str, Value) {
        (stage::PUT, json!({"id": self.id, "kind": "question", "props": props, "ttl_ms": ttl_ms}))
    }
}

type Said = Vec<(&'static str, Value)>;

/// Which question has the window. It reads no clock.
#[derive(Default)]
pub struct Desk {
    open: Option<Open>,
    language: Language,
    /// From the end of one window to the next.
    cooldown_ms: u64,
    /// When the last window that closed has rested.
    rested_at: u64,
}

impl Desk {
    fn new(cooldown_ms: u64, language: Language) -> Self {
        Self { cooldown_ms, language, ..Self::default() }
    }

    /// A question that comes while a window is open or rests gets none. It never waits for one.
    fn asked(&mut self, asked: Asked, n: u64, re: Option<u64>, now: u64) -> Said {
        // The hub took down a window whose end was missed, and it rests from then.
        let free_at = self.open.as_ref().map_or(self.rested_at, |open| open.until.saturating_add(self.cooldown_ms));
        if now < free_at {
            return vec![];
        }
        let (title, note) = match self.language {
            Language::English => (format!("{} asked", asked.viewer), "thinking"),
            Language::Spanish => (format!("{} pregunta", asked.viewer), "pensando"),
        };
        let props =
            QuestionProps { title, text: asked.text, note: Some(note.into()), about: Some(asked.about.id.clone()) };
        let (id, until) = (format!("question-{n}"), now + waiting_ms());
        let open = Open { id, line_id: asked.line_id, from: asked.about, re, thinking: true, until };
        let said = vec![open.put(json!(props), waiting_ms())];
        self.open = Some(open);
        said
    }

    fn thought(&self, title: &str, now: u64) -> Said {
        let open = self.open.iter().filter(|open| open.thinking && now < open.until);
        open.map(|open| open.put(json!({"note": title}), open.until - now)).collect()
    }

    /// The call ended. A later one is about something else.
    fn thought_out(&mut self) {
        if let Some(open) = &mut self.open {
            open.thinking = false;
        }
    }

    /// The answer is in the caption, so the window keeps only the question.
    fn speaking(&mut self, line_id: &str, now: u64) -> Said {
        let Some(open) = self.open.as_mut().filter(|open| open.line_id == line_id && now < open.until) else {
            return vec![];
        };
        open.thinking = false;
        open.until = now + speaking_ms();
        vec![open.put(json!({"note": null}), speaking_ms())]
    }

    fn close(&mut self, now: u64, which: impl FnOnce(&Open) -> bool) -> Said {
        let open = self.open.take_if(|open| which(open));
        if let Some(open) = &open {
            self.rested_at = now.min(open.until).saturating_add(self.cooldown_ms);
        }
        open.map(|open| (stage::REMOVE, json!({"id": open.id}))).into_iter().collect()
    }

    /// What a moderator removed must not be read while the window closes.
    fn forget(&mut self, removed: &Removed, now: u64) -> Said {
        let covered = self.open.iter().filter(|open| removed.covers(&open.from));
        let mut said: Said =
            covered.map(|open| open.put(json!({"title": "", "text": "", "note": null}), 1_000)).collect();
        said.extend(self.close(now, |open| removed.covers(&open.from)));
        said
    }
}

#[derive(Default)]
pub struct DeskNode {
    desk: Desk,
}

impl DeskNode {
    /// `language` is that of the main persona.
    pub fn new(cooldown_ms: u64, language: Language) -> Self {
        Self { desk: Desk::new(cooldown_ms, language) }
    }
}

impl Node for DeskNode {
    const WHO: &str = "desk";
    const MAY: Grant = Grant {
        say: &[stage::PUT, stage::REMOVE],
        hear: &[
            responder::ASKED,
            responder::UNAVAILABLE,
            claude::THINKING,
            claude::DONE,
            persona::SPEAK,
            persona::DONE,
            twitch::REMOVED,
        ],
        ..Grant::NONE
    };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let (desk, now) = (&mut self.desk, steady_ms());
        let said = match sig.topic.as_str() {
            responder::ASKED => sig.read().map(|asked| desk.asked(asked, sig.n, sig.re, now)),
            responder::UNAVAILABLE => sig.re.map(|re| desk.close(now, |open| open.re == Some(re))),
            claude::THINKING => {
                sig.read::<Thinking>().filter(|t| t.work == Work::Reply).map(|t| desk.thought(&t.title, now))
            }
            claude::DONE => {
                if sig.read::<claude::Done>().is_some_and(|done| done.work == Work::Reply) {
                    desk.thought_out();
                }
                None
            }
            persona::SPEAK => sig.read::<Speak>().map(|speak| desk.speaking(&speak.line_id, now)),
            persona::DONE => {
                sig.read::<persona::Done>().map(|done| desk.close(now, |open| open.line_id == done.line_id))
            }
            _ => sig.read().map(|removed| desk.forget(&removed, now)),
        };
        for (topic, body) in said.into_iter().flatten() {
            out.say(topic, body);
        }
    }

    /// The end of a line may be among what was missed.
    fn on_reset(&mut self, out: &mut Out) {
        for (topic, body) in self.desk.close(steady_ms(), |_| true) {
            out.say(topic, body);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(n: u64) -> Asked {
        Asked {
            line_id: format!("reply-{n}"),
            viewer: "Vee".into(),
            text: "do ducks dream?".into(),
            about: Origin { id: format!("m{n}"), user_id: "7".into() },
        }
    }

    /// A desk with the window of message 1 open since 0, as `question-2`.
    fn open() -> Desk {
        let mut desk = Desk::default();
        assert_eq!(desk.asked(asked(1), 2, Some(1), 0).len(), 1);
        desk
    }

    fn gone(id: &str) -> Said {
        vec![(stage::REMOVE, json!({"id": id}))]
    }

    #[test]
    fn a_question_has_a_window_from_the_thinking_to_the_end_of_the_answer() {
        let mut desk = Desk::default();
        let (topic, put) = desk.asked(asked(1), 2, Some(1), 0).remove(0);
        assert_eq!((topic, &put["id"], &put["kind"]), (stage::PUT, &json!("question-2"), &json!("question")));
        assert_eq!(
            put["props"],
            json!({"title": "Vee asked", "text": "do ducks dream?", "note": "thinking", "about": "m1"})
        );
        let (_, put) = desk.thought("Counting ducks", 1_000).remove(0);
        assert_eq!((&put["props"], &put["ttl_ms"]), (&json!({"note": "Counting ducks"}), &json!(waiting_ms() - 1_000)));
        assert!(desk.speaking("idle-1", 2_000).is_empty(), "another line");
        assert_eq!(desk.speaking("reply-1", 2_000)[0].1["props"], json!({"note": null}), "the caption has the answer");
        assert!(desk.close(1_000, |open| open.line_id == "idle-1").is_empty());
        assert_eq!(desk.close(1_000, |open| open.line_id == "reply-1"), gone("question-2"));
    }

    #[test]
    fn there_is_one_window_and_nobody_waits_for_it() {
        let mut desk = open();
        assert!(desk.asked(asked(3), 4, Some(3), 1_000).is_empty());
        assert_eq!(desk.close(1_000, |open| open.re == Some(1)), gone("question-2"));
        assert_eq!(desk.asked(asked(5), 6, Some(5), 2_000)[0].1["id"], "question-6");
    }

    #[test]
    fn an_end_that_was_missed_does_not_keep_the_desk_busy() {
        let mut desk = open();
        assert!(
            desk.thought("late", waiting_ms()).is_empty(),
            "the hub has taken it down, so a put would bring back half"
        );
        assert!(desk.speaking("reply-1", waiting_ms()).is_empty());
        assert_eq!(desk.asked(asked(3), 4, Some(3), waiting_ms()).len(), 1);
    }

    #[test]
    fn a_desk_rests_from_the_end_of_a_window_even_one_that_was_missed() {
        let mut desk = Desk::new(90_000, Language::Spanish);
        let first = desk.asked(asked(1), 2, Some(1), 0);
        assert_eq!(first.len(), 1, "the first one has nothing to rest from");
        let props = &first[0].1["props"];
        assert_eq!((&props["title"], &props["note"]), (&json!("Vee pregunta"), &json!("pensando")));
        assert_eq!(desk.close(5_000, |_| true), gone("question-2"));
        assert!(desk.asked(asked(3), 4, Some(3), 94_999).is_empty());
        assert_eq!(desk.asked(asked(5), 6, Some(5), 95_000).len(), 1);
        let taken_down = 95_000 + waiting_ms();
        assert!(desk.asked(asked(7), 8, Some(7), taken_down + 89_999).is_empty());
        assert_eq!(desk.asked(asked(9), 10, Some(9), taken_down + 90_000).len(), 1);
    }

    #[test]
    fn thoughts_about_the_next_question_stay_out_of_this_window() {
        let mut desk = open();
        desk.thought_out();
        assert!(desk.thought("Something else", 1_000).is_empty());
    }

    #[test]
    fn a_removed_question_is_blank_before_the_window_closes() {
        let mut desk = open();
        assert!(desk.forget(&Removed::Message { id: "m9".into() }, 0).is_empty());
        let said = desk.forget(&Removed::Viewer { user_id: "7".into() }, 0);
        assert_eq!(said[0].1["props"], json!({"title": "", "text": "", "note": null}));
        assert_eq!(said[1..], gone("question-2"));
        assert!(desk.speaking("reply-1", 0).is_empty(), "the answer may still be said, without a window");
    }
}
