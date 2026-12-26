//! Lets viewers follow a model call: that it runs, what it is thinking about, what it used.
//! The call reports to a [`Teller`] from its own task, and the node passes that on.

use pulse_link::Out;
use pulse_settings::text::clean;
use pulse_wire::claude::{self, Done, Start, Thinking, Work};
use serde_json::json;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

/// A title is a status line. A longer one is left out.
const TITLE_CHARS: usize = 100;

enum News {
    Title(String),
    Used(Done),
}

/// The call's end. Without a sender nobody follows it.
pub struct Teller {
    pub work: Work,
    titles: bool,
    to: Option<Sender<News>>,
}

impl Teller {
    /// For a call that nobody follows.
    pub fn nobody(work: Work) -> Self {
        Self { work, titles: false, to: None }
    }

    /// Whether to ask the model for titles, which takes a streamed request.
    pub fn wants_titles(&self) -> bool {
        self.titles && self.to.is_some()
    }

    pub fn title(&self, title: &str) {
        self.tell(News::Title(title.into()));
    }

    pub fn used(&self, model: &str, [input_tokens, output_tokens, thinking_tokens]: [u64; 3], cost: u64) {
        let (work, model, usd) = (self.work, model.into(), cost as f64 / 1e9);
        self.tell(News::Used(Done { work, model, input_tokens, output_tokens, thinking_tokens, usd }));
    }

    fn tell(&self, news: News) {
        if let Some(to) = &self.to {
            // The node may be gone by now, and then nobody wants it.
            let _ = to.send(news);
        }
    }
}

/// The node's end. It follows one call at a time, and none until it is turned on.
pub struct Watch {
    work: Work,
    deny: Vec<String>,
    /// Whether viewers may see titles. Without them only what was used is said.
    titles: bool,
    pub on: bool,
    /// No more titles of this call.
    hushed: bool,
    from: Option<Receiver<News>>,
}

impl Watch {
    pub fn new(work: Work, deny: &[String], titles: bool) -> Self {
        Self { work, deny: deny.to_vec(), titles, on: false, hushed: false, from: None }
    }

    pub fn work(&self) -> Work {
        self.work
    }

    /// Announces a call. The teller goes with it into its task.
    pub fn start(&mut self, out: &mut Out) -> Teller {
        let (work, titles) = (self.work, self.titles);
        if !self.on {
            return Teller::nobody(work);
        }
        // The last call has replied, but its news may still wait here.
        self.pass_on(out);
        if titles {
            out.say(claude::START, json!(Start { work }));
        }
        let (to, from) = channel();
        self.from = Some(from);
        self.hushed = false;
        Teller { work, titles, to: Some(to) }
    }

    /// A moderator took away what this call is about, so its titles leave the screen.
    pub fn hush(&mut self, out: &mut Out) {
        if self.titles && self.from.is_some() && !self.hushed {
            self.hushed = true;
            out.say(claude::THINKING, json!(Thinking { work: self.work, title: "thinking".into() }));
        }
    }

    /// Says what is new since the last time: only the newest title, and the end once.
    pub fn pass_on(&mut self, out: &mut Out) {
        let Some(from) = &self.from else { return };
        let (work, mut newest) = (self.work, None);
        let done = loop {
            match from.try_recv() {
                Ok(News::Title(title)) => newest = clean(&title, &self.deny, TITLE_CHARS).or(newest),
                Ok(News::Used(done)) => break Some(done),
                Err(TryRecvError::Empty) => break None,
                // The task died without a word. Its end is said all the same.
                Err(TryRecvError::Disconnected) => {
                    let model = String::new();
                    break Some(Done { work, model, input_tokens: 0, output_tokens: 0, thinking_tokens: 0, usd: 0.0 });
                }
            }
        };
        match (done, newest) {
            (Some(done), _) => {
                self.from = None;
                out.say(claude::DONE, json!(done));
            }
            (None, Some(title)) if !self.hushed => out.say(claude::THINKING, json!(Thinking { work, title })),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(watch: &mut Watch) -> Vec<(String, serde_json::Value)> {
        let mut out = Out::new(None);
        watch.pass_on(&mut out);
        out.drain().into_iter().map(|(topic, body, _)| (topic, body)).collect()
    }

    #[test]
    fn only_the_newest_fit_title_is_shown_and_a_lost_call_ends() {
        let mut watch = Watch::new(Work::Reply, &["secret".into()], true);
        watch.on = true;
        let teller = watch.start(&mut Out::new(None));
        for title in ["First\n", "Second\n", "\n", "A secret\n"] {
            teller.title(title);
        }
        teller.title(&"long ".repeat(50));
        assert_eq!(said(&mut watch), [(claude::THINKING.into(), json!({"work": "reply", "title": "Second"}))]);
        assert!(said(&mut watch).is_empty());
        let mut out = Out::new(None);
        watch.hush(&mut out);
        assert_eq!(out.drain()[0].1["title"], "thinking", "it takes the place of the last title");
        teller.title("Third\n");
        assert!(said(&mut watch).is_empty(), "what it is about was removed");
        drop(teller);
        assert_eq!(said(&mut watch)[0].0, claude::DONE);
        assert!(said(&mut watch).is_empty(), "the end is said once");
    }
}
