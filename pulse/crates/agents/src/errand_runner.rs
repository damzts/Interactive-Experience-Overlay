//! Hands a job to a cloud agent when the host asks, and tells them when it needs them.
//! Nothing starts until the host repeats a code that is printed only in this program's log.
//! One errand at a time, so there is never a queue of requests for the host's attention.

use crate::cloud::{self, Made, Progress};
use anthropic::Client;
use pulse_core::config::Errand;
use pulse_link::{Grant, Node, Out, now_ms};
use pulse_wire::{
    Signal,
    errand::{self as topic, Errand as Body},
    host::{self, Cmd},
    persona::{self, Offer},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    hash::{BuildHasher, RandomState},
    path::PathBuf,
    sync::mpsc::{Receiver, TryRecvError, channel},
    time::Duration,
};

const CONFIRM_MS: u64 = 5 * 60_000;
const TRIES: u8 = 3;
const POLL_MS: u64 = 10_000;
const GOAL_CHARS: usize = 1_000;

/// An errand that was confirmed.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Job {
    id: String,
    /// `None` until the cloud session exists.
    session: Option<String>,
    /// The calls waiting for the host's answer.
    #[serde(skip)]
    open: Vec<String>,
    #[serde(skip)]
    answered: HashSet<String>,
    #[serde(skip)]
    stopping: bool,
}

enum State {
    Free,
    Confirming { goal: String, code: String, tries: u8, until: u64 },
    Busy(Job),
}

/// What is kept between runs of the hub.
#[derive(Default, Serialize, Deserialize)]
struct Kept {
    made: Option<Made>,
    job: Option<Job>,
}

enum Reply {
    Started(Made, Result<String, String>),
    Seen(Result<Progress, String>),
    Answered(Vec<String>, Result<(), String>),
    Stopped(Result<(), String>),
}

pub struct ErrandNode {
    config: Errand,
    /// `None` without an API key: nothing is ever sent.
    client: Option<Client>,
    file: PathBuf,
    state: State,
    made: Option<Made>,
    calling: Option<Receiver<Reply>>,
    next_poll: u64,
    said: u64,
    new_code: fn() -> String,
}

/// Four digits from the system's randomness.
fn code() -> String {
    format!("{:04}", RandomState::new().hash_one(now_ms()) % 10_000)
}

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

impl ErrandNode {
    pub fn new(config: Errand, client: Option<Client>, file: PathBuf) -> Self {
        let kept: Kept = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // A job with no session was cut off while starting: there is nothing to follow.
        let state = match kept.job.filter(|j| j.session.is_some()) {
            Some(job) => {
                tracing::info!(errand = %job.id, "following an errand from before the restart");
                State::Busy(job)
            }
            None => State::Free,
        };
        Self { config, client, file, state, made: kept.made, calling: None, next_poll: 0, said: 0, new_code: code }
    }

    /// Replaces the source of confirmation codes, so a test can know them.
    pub fn coded(mut self, new_code: fn() -> String) -> Self {
        self.new_code = new_code;
        self
    }

    fn keep(&mut self) {
        let job = match &self.state {
            State::Busy(job) => Some(Job { id: job.id.clone(), session: job.session.clone(), ..Job::default() }),
            _ => None,
        };
        let kept = Kept { made: self.made.clone(), job };
        let written = self
            .file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&self.file, serde_json::to_vec(&kept).unwrap_or_default()));
        if let Err(e) = written {
            tracing::warn!(%e, "the errand will be forgotten if the hub restarts");
        }
    }

    /// Something for Ene to say. It is public, so it never has details.
    fn announce(&mut self, text: &str, re: Option<u64>, out: &mut Out) {
        self.said += 1;
        let offer = Offer {
            line_id: format!("errand-{}-{}", now_ms(), self.said),
            text: text.into(),
            mood: Default::default(),
        };
        match re {
            Some(re) => out.answer(re, persona::OFFER_ATTENTION, json!(offer)),
            None => out.say(persona::OFFER_ATTENTION, json!(offer)),
        }
    }

    fn command(&mut self, cmd: &Cmd, re: u64, now: u64, out: &mut Out) {
        match cmd.cmd.as_str() {
            "errand" => self.ask(cmd.args.trim(), re, now, out),
            "confirm" => self.confirm(&digits(&cmd.args), re, now, out),
            "answer" => self.answer(cmd.args.trim(), re, out),
            "cancel" => self.cancel(re, out),
            _ => {}
        }
    }

    fn ask(&mut self, goal: &str, re: u64, now: u64, out: &mut Out) {
        if self.client.is_none() || self.config.github_token.reveal().is_none() {
            tracing::warn!("an errand needs `api_key` under [claude] and `github_token` under [errand]");
            return self.announce("I can't run errands yet. Check the console.", Some(re), out);
        }
        if matches!(self.state, State::Busy(_)) {
            return self.announce("I'm still on the last errand.", Some(re), out);
        }
        if goal.is_empty() || goal.chars().count() > GOAL_CHARS {
            return;
        }
        let code = (self.new_code)();
        tracing::info!(
            "errand asked: {goal:?} on {} from {}, up to ${:.2}. To start it: !confirm {code}",
            self.config.repo,
            self.config.base,
            self.config.max_usd
        );
        self.state = State::Confirming { goal: goal.into(), code, tries: TRIES, until: now + CONFIRM_MS };
        self.announce("Errand ready. The code is on your screen.", Some(re), out);
    }

    fn confirm(&mut self, given: &str, re: u64, now: u64, out: &mut Out) {
        let State::Confirming { goal, code, tries, until } = &mut self.state else { return };
        if now > *until || given != code {
            *tries = tries.saturating_sub(1);
            if now > *until || *tries == 0 {
                tracing::warn!("the errand was dropped: the code was wrong or too late");
                self.state = State::Free;
                return self.announce("I dropped that errand.", Some(re), out);
            }
            return self.announce("That code is wrong.", Some(re), out);
        }
        let (Some(client), goal, id) = (self.client.clone(), goal.clone(), code.clone()) else { return };
        let id = format!("{}-{id}", now / 1_000);
        self.state = State::Busy(Job { id: id.clone(), ..Job::default() });
        let (config, have) = (self.config.clone(), self.made.clone());
        self.spawn(async move {
            match cloud::provision(&client, &config, have).await {
                Ok(made) => {
                    let session = cloud::start(&client, &config, &made, &id, &goal).await;
                    Some(Reply::Started(made, session))
                }
                Err(why) => Some(Reply::Seen(Ok(Progress::Failed(why)))),
            }
        });
    }

    fn answer(&mut self, text: &str, re: u64, out: &mut Out) {
        let State::Busy(job) = &self.state else { return };
        let (Some(client), Some(session)) = (self.client.clone(), job.session.clone()) else { return };
        if job.open.is_empty() || text.is_empty() || self.calling.is_some() {
            return self.announce("I can't send that yet.", Some(re), out);
        }
        let (calls, text) = (job.open.clone(), text.to_string());
        self.spawn(async move {
            let sent = cloud::answer(&client, &session, &calls, &text).await;
            Some(Reply::Answered(calls, sent))
        });
    }

    fn cancel(&mut self, re: u64, out: &mut Out) {
        match &mut self.state {
            State::Free => return,
            State::Confirming { .. } => self.state = State::Free,
            // Stopped on a later tick, once the session exists and no call is in flight.
            State::Busy(job) => job.stopping = true,
        }
        self.announce("Cancelling the errand.", Some(re), out);
    }

    fn spawn(&mut self, call: impl Future<Output = Option<Reply>> + Send + 'static) {
        let (send, reply) = channel();
        tokio::spawn(async move {
            if let Some(done) = call.await {
                // The node may be gone by now, and then nobody wants it.
                let _ = send.send(done);
            }
        });
        self.calling = Some(reply);
    }

    /// Ends the job, saying so on the bus and, briefly, out loud.
    fn end(&mut self, id: String, on: &str, line: &str, out: &mut Out) {
        self.state = State::Free;
        out.say(on, json!(Body { id }));
        self.announce(line, None, out);
        self.keep();
    }

    fn take(&mut self, reply: Reply, out: &mut Out) {
        let State::Busy(job) = &mut self.state else { return };
        let id = job.id.clone();
        match reply {
            Reply::Started(made, session) => {
                self.made = Some(made);
                match session {
                    Ok(session) => {
                        tracing::info!(
                            "errand {id} is running: https://platform.claude.com/workspaces/default/agents/sessions/{session}"
                        );
                        job.session = Some(session);
                        out.say(topic::START, json!(Body { id }));
                        self.announce("The errand is running.", None, out);
                        self.keep();
                    }
                    Err(why) => {
                        tracing::warn!(%why, "the errand did not start");
                        self.end(id, topic::FAILED, "The errand did not start. Check the console.", out);
                    }
                }
            }
            Reply::Seen(Ok(Progress::Working)) => job.open.clear(),
            Reply::Seen(Ok(Progress::Asks { calls, question })) => {
                if job.open == calls {
                    return;
                }
                tracing::info!("errand {id} asks: {question}  (reply with !answer ...)");
                job.open = calls;
                out.say(topic::NEED, json!(Body { id }));
                self.announce("The coding agent needs you.", None, out);
            }
            Reply::Seen(Ok(Progress::Finished { report })) => {
                tracing::info!("errand {id} is done:\n{report}");
                self.end(id, topic::DONE, "The errand is done. Check the console.", out);
            }
            Reply::Seen(Ok(Progress::OutOfBudget)) => {
                tracing::warn!("errand {id} reached its spend cap of ${:.2}", self.config.max_usd);
                self.end(id, topic::FAILED, "The errand ran out of budget.", out);
            }
            Reply::Seen(Ok(Progress::Failed(why))) => {
                tracing::warn!(%why, "errand {id} failed");
                self.end(id, topic::FAILED, "The errand failed. Check the console.", out);
            }
            // The next poll tries again: the session carries on without us.
            Reply::Seen(Err(why)) => tracing::warn!(%why, "errand {id}"),
            Reply::Answered(calls, Ok(())) => {
                job.answered.extend(calls);
                job.open.clear();
                self.announce("I passed that on.", None, out);
            }
            Reply::Answered(_, Err(why)) => {
                tracing::warn!(%why, "errand {id}");
                self.announce("That did not go through.", None, out);
            }
            Reply::Stopped(sent) => {
                if let Err(why) = sent {
                    tracing::warn!(%why, "errand {id} may still be running: check the Console");
                }
                self.end(id, topic::FAILED, "The errand is cancelled.", out);
            }
        }
    }
}

impl Node for ErrandNode {
    const WHO: &str = "errand-runner";
    const MAY: Grant = Grant { say: &[persona::OFFER_ATTENTION, "errand.*"], hear: &[host::CMD], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if let Ok(cmd) = serde_json::from_value::<Cmd>(Value::clone(&sig.body)) {
            self.command(&cmd, sig.n, now_ms(), out);
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if let Some(calling) = &self.calling {
            match calling.try_recv() {
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.calling = None,
                Ok(reply) => {
                    self.calling = None;
                    self.take(reply, out);
                }
            }
        }
        let State::Busy(job) = &self.state else { return };
        let (Some(client), Some(session)) = (self.client.clone(), job.session.clone()) else { return };
        if job.stopping {
            self.spawn(async move { Some(Reply::Stopped(cloud::stop(&client, &session).await)) });
        } else if now >= self.next_poll {
            self.next_poll = now + POLL_MS;
            let answered = job.answered.clone();
            self.spawn(async move { Some(Reply::Seen(cloud::progress(&client, &session, &answered).await)) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_four_digits_and_is_read_from_typing_or_speech() {
        assert_eq!(code().len(), 4);
        assert_eq!(digits("1 2, 3-4."), "1234");
    }
}
