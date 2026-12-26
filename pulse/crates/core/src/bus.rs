//! The bus: who is connected, what each of them is still owed, and the log they share.
//! Frames go in as text and come out as text, so every rule is testable without a socket.

use crate::{
    clock::Now,
    log::HUB,
    log::Log,
    parts::{Part, Parts},
    pass::{Pass, Passes, Role},
    rate::{Bucket, Rate},
    refusal::Refusal,
    session::{Session, View},
    stage::{By, Vet},
};
use pulse_wire::{Code, Down, PROTOCOL, Signal, Up, cue, part, stage, topic};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    sync::{Arc, LazyLock},
};

const MAX_WORLD_KEYS: usize = 32;

pub type Frame = Arc<str>;
pub type SessionId = u64;
/// Called when a session has something new to send.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// How a connection proved who it is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    /// Over the network: the join must carry the key of a pass.
    Key,
    /// Started by the hub itself: the pass is looked up by name.
    InProcess,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    /// Live frames a node may fall behind by.
    pub queue: usize,
    /// Publish rate for a pass that names none.
    pub rate: Rate,
    /// Largest frame a node may send.
    pub frame: usize,
    /// How long a connection may take to say `join`.
    pub join_ms: u64,
    /// How often a socket is pinged.
    pub ping_ms: u64,
    /// A socket silent for this long is gone.
    pub idle_ms: u64,
    /// A write that takes this long fails.
    pub write_ms: u64,
    /// How long a fetched world pass stays usable.
    pub world_key_ms: u64,
    /// The wait before a built-in node that stopped is started again. It doubles up to `restart_max_ms`.
    pub restart_ms: u64,
    /// Also how long a node must run before its next stop counts as a first one.
    pub restart_max_ms: u64,
    /// How long a program may be away before what it put on stage goes.
    pub rejoin_ms: u64,
    /// Signals that are kept for whoever joins again.
    pub log: usize,
    /// Of how many signals the cause is known. Far more than bodies, because a model may take minutes to answer.
    pub causes: usize,
    /// Longest `re` chain allowed before the hub calls it a loop.
    pub chain_length: u8,
    /// Most descendants that one first cause may have within ten seconds.
    pub chain_width: usize,
}

/// `[hub]` of `system.toml`.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Tuning {
    pub signals_per_second: u32,
    pub queue: usize,
    pub log: usize,
    pub chain_length: u8,
    pub chain_width: usize,
    pub restart_seconds: u64,
    pub restart_most_seconds: u64,
    pub rejoin_seconds: u64,
}

/// As in the file that Pulse was built with.
impl Default for Limits {
    fn default() -> Self {
        #[derive(serde::Deserialize)]
        struct File {
            hub: Tuning,
        }
        static SHIPPED: LazyLock<Tuning> = LazyLock::new(|| {
            let file: File = toml::from_str(include_str!("../../../system.toml")).expect("a test reads it");
            file.hub
        });
        Self::tuned(&SHIPPED)
    }
}

impl Limits {
    /// What the owner may set. The rest is part of how the hub and a page talk.
    pub fn tuned(hub: &Tuning) -> Self {
        Self {
            queue: hub.queue,
            rate: Rate(hub.signals_per_second),
            frame: 64 * 1024,
            join_ms: 5_000,
            ping_ms: 10_000,
            idle_ms: 25_000,
            write_ms: 5_000,
            world_key_ms: 60_000,
            restart_ms: hub.restart_seconds * 1_000,
            restart_max_ms: hub.restart_most_seconds * 1_000,
            rejoin_ms: hub.rejoin_seconds * 1_000,
            log: hub.log,
            causes: 128 * 1024,
            chain_length: hub.chain_length,
            chain_width: hub.chain_width,
        }
    }
}

/// What `/healthz` reports.
#[derive(Debug, serde::Serialize)]
pub struct Health {
    pub epoch: String,
    pub n: u64,
    pub nodes: Vec<NodeHealth>,
    /// Those that stopped are here too.
    pub parts: Vec<Part>,
}

#[derive(Debug, serde::Serialize)]
pub struct NodeHealth {
    pub who: String,
    /// Frames waiting to be written.
    pub queued: usize,
}

#[derive(Debug, PartialEq)]
pub enum Next {
    Send(Frame),
    Wait,
    Close,
}

struct Peer {
    session: Session,
    queue: VecDeque<Frame>,
    /// Join catch-up still queued; it does not count against the live limit.
    backlog: usize,
    closing: bool,
    trust: Trust,
    wake: Wake,
}

pub struct Bus {
    log: Log,
    epoch: String,
    passes: Passes,
    limits: Limits,
    peers: BTreeMap<SessionId, Peer>,
    next_id: SessionId,
    /// By node name, not by connection, so rejoining does not refill.
    budgets: HashMap<String, Bucket>,
    /// Unused world keys and when each lapses, oldest first.
    world_keys: VecDeque<(String, u64)>,
    parts: Parts,
    /// Programs that left, and when what they put on stage goes.
    away: HashMap<String, u64>,
}

fn frame(down: &Down) -> Frame {
    serde_json::to_string(down).expect("frames are plain data").into()
}

fn signal(sig: &Signal, view: View) -> Frame {
    let mut sig = sig.clone();
    if view == View::Envelope {
        sig.body = Value::Null;
    }
    frame(&Down::Signal(sig))
}

fn plain(name: &str) -> bool {
    (1..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn nope(tag: Option<String>, code: Code, why: impl Into<String>) -> Down {
    Down::Nope { tag, code, why: why.into() }
}

impl Bus {
    /// `epoch` must differ on every boot; the shell supplies the randomness.
    pub fn new(passes: Passes, limits: Limits, epoch: String) -> Self {
        Self {
            log: Log::new(limits),
            epoch,
            passes,
            limits,
            peers: BTreeMap::new(),
            next_id: 0,
            budgets: HashMap::new(),
            world_keys: VecDeque::new(),
            parts: Parts::default(),
            away: HashMap::new(),
        }
    }

    /// Registers a single-use key for one `world#...` join. The shell supplies the randomness.
    pub fn issue_world_key(&mut self, key: String, now: Now) {
        self.world_keys.retain(|(_, until)| *until > now.mono_ms);
        if self.world_keys.len() >= MAX_WORLD_KEYS {
            self.world_keys.pop_front();
        }
        self.world_keys.push_back((key, now.mono_ms + self.limits.world_key_ms));
    }

    fn redeem(&mut self, key: Option<&str>, now: Now) -> bool {
        let live = |(k, until): &(String, u64)| Some(k.as_str()) == key && *until > now.mono_ms;
        let Some(at) = self.world_keys.iter().position(live) else { return false };
        self.world_keys.remove(at);
        true
    }

    /// Lets a built-in node join, with the pass it brings.
    pub fn admit(&mut self, pass: Pass) -> Result<(), String> {
        self.passes.admit(pass)
    }

    /// Has `vet` look at every prop of this kind before it is on stage.
    pub fn vet(&mut self, kind: &'static str, vet: Vet) {
        self.log.vet(kind, vet);
    }

    /// Those of the file and those of the built-in nodes.
    pub fn passes(&self) -> &[Pass] {
        self.passes.all()
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    pub fn n(&self) -> u64 {
        self.log.n()
    }

    /// Handles a first frame. On refusal, returns the frame to send before closing.
    pub fn join(&mut self, text: &str, trust: Trust, wake: Wake, now: Now) -> Result<SessionId, Frame> {
        let Ok(Up::Join { v, who, key, hear, resume, stage }) = serde_json::from_str(text) else {
            return Err(frame(&nope(None, Code::Protocol, "first frame must be join")));
        };
        if v != PROTOCOL {
            return Err(frame(&nope(None, Code::Version, format!("this hub speaks v{PROTOCOL}"))));
        }
        // `world#2` joins with the `world` pass.
        let (name, instance) = who.split_once('#').map_or((who.as_str(), None), |(n, i)| (n, Some(i)));
        if !plain(name) || !instance.is_none_or(plain) || name == HUB {
            return Err(frame(&nope(None, Code::Denied, "a node name is letters, digits, - or _, and not `hub`")));
        }
        let fetched = instance.is_some() && name == "world" && self.redeem(key.as_deref(), now);
        let pass = match trust {
            _ if fetched => Some(Pass::world()),
            Trust::Key => self.passes.check(name, key.as_deref()),
            Trust::InProcess => self.passes.named(name),
        };
        let Some(pass) = pass else {
            return Err(frame(&nope(None, Code::Denied, "unknown node or wrong key")));
        };
        if instance.is_some() && pass.role != Role::World {
            return Err(frame(&nope(None, Code::Denied, "only a page may run several instances")));
        }
        if self.peers.values().any(|p| !p.closing && p.session.who == who) {
            return Err(frame(&nope(None, Code::Denied, format!("{who} is already connected"))));
        }
        let session = Session::new(who, pass, hear);
        // The snapshot is stage content, so asking for it needs the right to hear the stage.
        let sees_stage = session.pass.hear.iter().any(|g| topic::covers(g, "stage.**"));
        if stage && !sees_stage {
            return Err(frame(&nope(None, Code::Denied, "pass does not hear stage.**")));
        }

        let n = self.log.n();
        // `None`: nothing to resume. `Some(None)`: asked to, but the log cannot answer.
        let from = resume
            .map(|r| (r.epoch == self.epoch && r.n <= n && r.n.checked_add(1)? >= self.log.oldest()).then_some(r.n));
        let reset = from == Some(None);
        let snapshot = stage || (reset && sees_stage);
        let mut queue = VecDeque::new();
        queue.push_back(frame(&Down::Ready {
            who: session.who.clone(),
            n,
            epoch: self.epoch.clone(),
            oldest: self.log.oldest(),
            hear: session.hear.clone(),
            denied: session.denied.clone(),
        }));
        if reset {
            queue.push_back(frame(&Down::Reset { n }));
        }
        if snapshot {
            queue.push_back(self.stage_frame(now));
        }
        if let Some(Some(r)) = from {
            let missed = self.log.since(r).filter(|s| {
                // Cues are one-shots: late is the same as never.
                !topic::matches("cue.**", &s.topic)
                    // A snapshot is already current; old stage signals over it would undo removals.
                    && !(snapshot && topic::matches("stage.**", &s.topic))
            });
            queue.extend(missed.filter_map(|s| Some(signal(s, session.view(&s.topic)?))));
        }

        // A page comes and goes under a new name each time.
        if session.pass.role != Role::World {
            self.parts.works(&session.who);
        }
        self.away.remove(&session.who);
        self.next_id += 1;
        let backlog = queue.len();
        self.peers.insert(self.next_id, Peer { session, queue, backlog, closing: false, trust, wake: wake.clone() });
        wake();
        Ok(self.next_id)
    }

    /// Handles any frame after the join.
    pub fn frame(&mut self, id: SessionId, text: &str, now: Now) {
        let Some(peer) = self.peers.get(&id).filter(|p| !p.closing) else { return };
        if text.len() > self.limits.frame {
            let why = format!("frames are limited to {} bytes", self.limits.frame);
            self.enqueue(id, frame(&nope(None, Code::Protocol, why)), now);
            if let Some(peer) = self.peers.get_mut(&id) {
                peer.closing = true;
            }
            return;
        }
        let reply = match serde_json::from_str(text) {
            Ok(Up::Say { topic, body, re, tag }) => {
                let from = peer.session.who.clone();
                let is_part = peer.session.pass.role != Role::World;
                let rate = peer.session.pass.rate.unwrap_or(self.limits.rate);
                let budget = self.budgets.entry(from.clone()).or_insert_with(|| Bucket::full(rate, now.mono_ms));
                let said = match budget.take(rate, now.mono_ms) {
                    false => Err(Refusal::new(Code::Throttled, format!("more than {}/s", rate.0))),
                    true => {
                        let admin = peer.session.pass.stage_admin;
                        let may = peer.session.may_say(&topic);
                        may.and_then(|()| self.publish(By { who: &from, admin }, &topic, body, re, now))
                    }
                };
                match said {
                    Ok(sig) => tag.map(|tag| Down::Ack { tag, n: sig.n }),
                    Err(r) => {
                        if is_part {
                            self.parts.refused(&from);
                        }
                        Some(nope(tag, r.code, r.why))
                    }
                }
            }
            _ => Some(nope(None, Code::Protocol, "expected say")),
        };
        if let Some(reply) = reply {
            self.enqueue(id, frame(&reply), now);
        }
    }

    /// Orders a signal and hands it to everyone who hears its topic.
    pub fn publish(&mut self, by: By, topic: &str, body: Value, re: Option<u64>, now: Now) -> Result<Signal, Refusal> {
        let sig = self.log.push(by, topic, body, re, now)?;
        if sig.topic == part::STATUS
            && let Some(status) = sig.read::<part::Status>()
        {
            match status.down {
                Some(why) => self.parts.stopped(&sig.from, &why),
                None => self.parts.works(&sig.from),
            }
        }
        self.fan_out(&sig, now);
        Ok(sig)
    }

    /// Takes off the stage what a node put there, unless its pass says that it stays. For one that is gone for good, and
    /// whose next start does not know of it.
    pub fn clear_after(&mut self, who: &str, now: Now) {
        self.away.remove(who);
        let keeps = self.passes.named(who).is_some_and(|pass| pass.keeps);
        if !keeps && self.log.stage().has_of(who) {
            let _ = self.publish(By { who, admin: false }, stage::CLEAR, Value::Null, None, now);
        }
    }

    pub fn is_here(&self, who: &str) -> bool {
        self.peers.values().any(|p| p.session.who == who)
    }

    /// Removes props whose time is up, and those of programs that are away for too long. The shell calls this on a timer.
    pub fn expire(&mut self, now: Now) {
        let gone: Vec<String> =
            self.away.iter().filter(|(_, until)| **until <= now.mono_ms).map(|(who, _)| who.clone()).collect();
        for who in gone {
            self.clear_after(&who, now);
        }
        for sig in self.log.expire(now) {
            self.fan_out(&sig, now);
        }
    }

    fn fan_out(&mut self, sig: &Signal, now: Now) {
        let viewing: Vec<(SessionId, View)> = self
            .peers
            .iter()
            .filter(|(_, p)| !p.closing)
            .filter_map(|(id, p)| Some((*id, p.session.view(&sig.topic)?)))
            .collect();
        // Each depth is serialized once, and only if someone gets it.
        let (mut full, mut envelope) = (None, None);
        for (id, view) in viewing {
            let text = match view {
                View::Full => &mut full,
                View::Envelope => &mut envelope,
            };
            let text = text.get_or_insert_with(|| signal(sig, view)).clone();
            self.enqueue(id, text, now);
        }
    }

    pub fn next(&mut self, id: SessionId) -> Next {
        let Some(peer) = self.peers.get_mut(&id) else { return Next::Close };
        match peer.queue.pop_front() {
            Some(f) => {
                peer.backlog = peer.backlog.saturating_sub(1);
                Next::Send(f)
            }
            None if peer.closing => Next::Close,
            None => Next::Wait,
        }
    }

    pub fn health(&self) -> Health {
        let nodes =
            self.peers.values().map(|p| NodeHealth { who: p.session.who.clone(), queued: p.queue.len() }).collect();
        Health { epoch: self.epoch.clone(), n: self.log.n(), nodes, parts: self.parts.list() }
    }

    /// Whether a page is open that plays her voice.
    pub fn is_audible(&self) -> bool {
        let plays = |p: &Peer| p.session.pass.role == Role::World && topic::matches_any(&p.session.hear, cue::AUDIO);
        self.peers.values().any(|p| !p.closing && plays(p))
    }

    /// The signals still in the log, oldest first.
    pub fn recent(&self) -> impl Iterator<Item = &Signal> {
        self.since(0)
    }

    /// Those of them after the one with this number.
    pub fn since(&self, n: u64) -> impl Iterator<Item = &Signal> {
        self.log.since(n)
    }

    /// The verified name of a session.
    pub fn who(&self, id: SessionId) -> Option<&str> {
        self.peers.get(&id).map(|p| p.session.who.as_str())
    }

    pub fn leave(&mut self, id: SessionId, now: Now) {
        if let Some(peer) = self.peers.remove(&id)
            && peer.session.pass.role != Role::World
        {
            self.parts.stopped(&peer.session.who, "it left");
            // The shell sees to a node that it started itself. One may be back before the hub lets go of its old link.
            if peer.trust == Trust::Key && !self.is_here(&peer.session.who) {
                self.away.insert(peer.session.who, now.mono_ms + self.limits.rejoin_ms);
            }
        }
    }

    fn stage_frame(&self, now: Now) -> Frame {
        frame(&Down::Stage { n: self.log.n(), props: self.log.stage().snapshot(now) })
    }

    /// Queues one frame, applying the lag policy of the node's role when it is full.
    fn enqueue(&mut self, id: SessionId, f: Frame, now: Now) {
        let Some(peer) = self.peers.get_mut(&id) else { return };
        if peer.queue.len() < self.limits.queue + peer.backlog {
            peer.queue.push_back(f);
        } else {
            // A page only needs the present, so drop the past and resend it. Any other
            // node must not miss signals: tell it to rejoin with `resume`.
            peer.queue.clear();
            peer.backlog = 0;
            match peer.session.pass.role {
                Role::World if peer.session.view(stage::PUT) == Some(View::Full) => {
                    let n = self.log.n();
                    let snapshot = self.stage_frame(now);
                    let peer = self.peers.get_mut(&id).expect("looked up above");
                    peer.queue.extend([frame(&Down::Reset { n }), snapshot]);
                }
                _ => {
                    peer.queue.push_back(frame(&nope(None, Code::Lagged, "fell behind; rejoin with resume")));
                    peer.closing = true;
                }
            }
        }
        if let Some(peer) = self.peers.get(&id) {
            (peer.wake)();
        }
    }
}
