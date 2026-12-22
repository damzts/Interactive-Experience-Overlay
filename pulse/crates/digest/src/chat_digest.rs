use crate::{
    budget::{self, Budget},
    summarize::{MAX_TOKENS, Reply, SYSTEM, summarize},
    window::Window,
};
use anthropic::Client;
use pulse_core::config::Digest;
use pulse_link::{Node, Out, now_ms};
use pulse_wire::{
    Signal,
    digest::{self, Ready, Unavailable},
    host,
    persona::{self, Offer},
    twitch::{self, Chat},
};
use serde_json::{Value, json};
use std::{
    sync::mpsc::{Receiver, TryRecvError, channel},
    time::Duration,
};

/// `!digest` is answered no more often than this.
const MIN_GAP_MS: u64 = 60_000;

struct Calling {
    reply: Receiver<Reply>,
    covers: u32,
    /// The `!digest` that asked, if one did.
    re: Option<u64>,
}

pub struct DigestNode {
    config: Digest,
    deny: Vec<String>,
    /// `None` without an API key: nothing is ever sent.
    client: Option<Client>,
    budget: Budget,
    window: Window,
    calling: Option<Calling>,
    started: Option<u64>,
    last_try: Option<u64>,
    made: u64,
}

impl DigestNode {
    pub fn new(config: Digest, deny: &[String], client: Option<Client>) -> Self {
        let budget = Budget::new(config.max_usd);
        Self {
            config,
            deny: deny.to_vec(),
            client,
            budget,
            window: Window::default(),
            calling: None,
            started: None,
            last_try: None,
            made: 0,
        }
    }

    fn unavailable(why: impl Into<String>, re: Option<u64>, out: &mut Out) {
        let why = why.into();
        tracing::warn!(%why, "no digest");
        let body = json!(Unavailable { why });
        match re {
            Some(n) => out.answer(n, digest::UNAVAILABLE, body),
            None => out.say(digest::UNAVAILABLE, body),
        }
    }

    /// Starts a digest of what is in the window, or says why not.
    fn start(&mut self, now: u64, re: Option<u64>, out: &mut Out) {
        self.last_try = Some(now);
        if self.calling.is_some() {
            return;
        }
        let Some(client) = self.client.clone() else {
            return Self::unavailable("no API key under [digest]", re, out);
        };
        if self.window.fresh() == 0 {
            return Self::unavailable("chat has said nothing new", re, out);
        }
        let (block, covers) = self.window.take();
        let bytes = (SYSTEM.len() + block.len()) as u64;
        if !self.budget.affords(budget::worst_case(self.config.model, bytes, MAX_TOKENS)) {
            return Self::unavailable("the spend cap is reached", re, out);
        }
        let (send, reply) = channel();
        let (model, deny) = (self.config.model, self.deny.clone());
        tokio::spawn(async move {
            // The node may be gone by now, and then nobody wants the answer.
            let _ = send.send(summarize(&client, model, &block, &deny).await);
        });
        self.calling = Some(Calling { reply, covers, re });
    }

    fn finish(&mut self, out: &mut Out) {
        let Some(calling) = &self.calling else { return };
        let reply = match calling.reply.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.calling = None;
                return;
            }
            Ok(reply) => reply,
        };
        let Some(Calling { covers, re, .. }) = self.calling.take() else { return };
        self.budget.charge(reply.cost);
        tracing::info!(spent_usd = self.budget.spent_usd(), cap_usd = self.config.max_usd, "digest spend");
        let summary = match reply.summary {
            Ok(summary) => summary,
            Err(why) => return Self::unavailable(why, re, out),
        };
        self.made += 1;
        let ready = json!(Ready { summary: summary.summary.clone(), questions: summary.questions, covers });
        let line = json!(Offer {
            line_id: format!("digest-{}", self.made),
            text: format!("Chat recap: {}", summary.summary),
            mood: Default::default(),
        });
        match re {
            Some(n) => {
                out.answer(n, digest::READY, ready);
                out.answer(n, persona::OFFER_DIGEST, line);
            }
            None => {
                out.say(digest::READY, ready);
                out.say(persona::OFFER_DIGEST, line);
            }
        }
    }
}

impl Node for DigestNode {
    fn who(&self) -> &'static str {
        "chat-digest"
    }

    fn hears(&self) -> &'static [&'static str] {
        &[twitch::CHAT, host::CMD]
    }

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(200))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if sig.topic == twitch::CHAT {
            if let Ok(chat) = serde_json::from_value::<Chat>(Value::clone(&sig.body)) {
                self.window.hear(&chat, &self.deny);
            }
        } else if sig.body["cmd"] == "digest" {
            let now = now_ms();
            if self.last_try.is_some_and(|at| now.saturating_sub(at) < MIN_GAP_MS) {
                return Self::unavailable("asked again too soon", Some(sig.n), out);
            }
            self.start(now, Some(sig.n), out);
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        self.finish(out);
        let every = self.config.every_minutes.saturating_mul(60_000);
        let started = *self.started.get_or_insert(now);
        let waited = now.saturating_sub(self.last_try.unwrap_or(started)) >= every;
        // Without a key the timer stays quiet. Only `!digest` says why there is none.
        if every > 0 && waited && self.client.is_some() && self.window.fresh() >= self.config.min_messages {
            self.start(now, None, out);
        }
    }
}
