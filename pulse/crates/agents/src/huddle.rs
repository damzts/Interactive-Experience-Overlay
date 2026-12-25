//! The personas put their heads together about something that happened, aloud, and it ends in an idea
//! or a question for the host, or in a bet, which Pulse checks later. One call writes the whole huddle, which is said line by line while
//! nobody else talks. No timer starts one.

use crate::{
    bet::{self, About, BET, Stake},
    budget::Budget,
    caller::Caller,
    floor::Floor,
    huddle_script::{Basis, Can, Cause, Huddle, Line, Stays},
    known::Known,
    watch::Watch,
};
use anthropic::Client;
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::{Language, cast::Cast, config, system};
use pulse_wire::{
    Signal,
    claude::{self, Work},
    digest::{self, Ready},
    host::{self, Cmd, Command, Now},
    job::{self, Job},
    persona::{self, Done, Mood, Offer, Speak},
    twitch::{self, Event, Happening, Origin, Removed},
    vote::{self, Open},
};
use serde_json::json;
use std::{collections::VecDeque, time::Duration};

/// Others write their notes about it meanwhile.
const SETTLE_MS: u64 = 1_000;

/// The host's command, if there was one, and whom it named.
#[derive(Debug, Clone, Default)]
struct Asked {
    re: Option<u64>,
    by: Option<String>,
}

struct Calling {
    basis: Basis,
    asked: Asked,
    /// The host does not want it any more, or a moderator took away what it is about.
    unwanted: bool,
}

/// A line of a huddle, and what stays if it is the last one.
type Spoken = (Line, Option<Stays>);

pub struct HuddleNode {
    config: config::Huddle,
    cast: Cast,
    /// `None` without an API key: nothing is ever sent.
    client: Option<Client>,
    known: Known,
    /// Whom an idea can be handed to.
    agents: Vec<String>,
    /// What the host says is on.
    now: String,
    /// What happened, and when to begin.
    wanted: Option<(Cause, u64)>,
    /// When the last one was written.
    last: Option<u64>,
    caller: Caller<Result<Huddle, String>, Calling>,
    floor: Floor<Spoken>,
    /// Whether chat, raids and followers can be counted.
    counts: (bool, bool),
    /// When each of the last messages came.
    messages: VecDeque<u64>,
    /// What the bet is about that is still to be said.
    staked: Option<Stake>,
    /// The bet that was said. There is one at a time, and a restart forgets it.
    bet: Option<bet::Open>,
    /// What the last one was about, so that the next is about something else.
    last_bet: Option<About>,
    /// How a bet ended, until it can be said.
    result: Option<Line>,
    /// Whose messages the model saw for the huddle that is being said.
    behind: Option<Basis>,
}

impl HuddleNode {
    pub fn new(config: config::Huddle, cast: &Cast, client: Option<Client>, budget: Budget) -> Self {
        Self {
            config,
            cast: cast.clone(),
            client,
            known: Known::default(),
            agents: vec![],
            now: String::new(),
            wanted: None,
            last: None,
            // It is a surprise, so its titles are not shown.
            caller: Caller::new(Watch::new(Work::Huddle, &cast.deny, false), &budget),
            floor: Floor::default(),
            counts: (false, false),
            messages: VecDeque::new(),
            staked: None,
            bet: None,
            last_bet: None,
            result: None,
            behind: None,
        }
    }

    /// Whether viewers may see what the calls used.
    pub fn watched(mut self, on: bool) -> Self {
        self.caller.watch.on = on;
        self
    }

    pub fn knowing(mut self, known: Known) -> Self {
        self.known = known;
        self
    }

    /// An idea can be handed to one of these.
    pub fn handing_to(mut self, agents: Vec<String>) -> Self {
        self.agents = agents;
        self
    }

    /// Whether `[twitch]` tells of chat and raids, and whether it also tells of followers. Only what is seen
    /// can be bet on.
    pub fn counting(mut self, twitch: bool, followers: bool) -> Self {
        self.counts = (twitch, twitch && followers);
        self
    }

    /// What two of them could bet on now. Of several sessions nobody could say which one is meant.
    fn bets(&self) -> Vec<Stake> {
        let (twitch, followers) = self.counts;
        let can = |about: &About| match about {
            About::Raid | About::Messages => twitch,
            About::Followers => followers,
            About::Session | About::Task => true,
        };
        if self.bet.is_some() || self.result.is_some() {
            return vec![];
        }
        let all = [About::Raid, About::Followers, About::Messages, About::Session, About::Task];
        let new = all.into_iter().filter(|about| can(about) && self.last_bet != Some(*about));
        new.filter_map(|about| match about.job() {
            Some(kind) => Some(Stake { about, job: Some(self.known.only(kind)?) }),
            None => Some(Stake { about, job: None }),
        })
        .collect()
    }

    fn saw(&mut self, about: About, n: u32) {
        if let Some(bet) = &mut self.bet {
            bet.saw(about, n);
        }
    }

    /// A job ended, and with it a bet about it.
    fn job_ended(&mut self, id: &str, well: bool) {
        let is_it = |on: &Stake| on.job.as_deref() == Some(id);
        if self.staked.as_ref().is_some_and(is_it) {
            // It would be about something that everybody knows by now.
            self.floor.end();
            self.staked = None;
        }
        if self.bet.as_ref().is_some_and(|open| is_it(&open.bet.on)) {
            if self.known.may_run(id) {
                tracing::info!("the bet is off: nobody knows how the job ends");
                self.bet = None;
            } else {
                self.settle(well);
            }
        }
    }

    /// Pulse counted who won, and the winner tells the loser.
    fn settle(&mut self, has_happened: bool) {
        let Some(open) = self.bet.take() else { return };
        let bet::Over { winner, text, note } = open.over(has_happened, &self.cast);
        self.known.remember(BET, &note);
        self.result = Some(Line { who: winner, text, mood: Mood::Happy });
    }

    /// Something happened. If it is too soon for another huddle there is none about it, but its note
    /// stays for the next.
    fn happened(&mut self, cause: Cause, now: u64) {
        let gap = self.config.gap_minutes.saturating_mul(60_000);
        let soon = self.last.is_some_and(|at| now.saturating_sub(at) < gap);
        if self.client.is_some() && !soon && !self.caller.is_busy() && !self.floor.busy() {
            self.wanted = Some((cause, now + SETTLE_MS));
        }
    }

    fn begin(&mut self, cause: &Cause, asked: Asked, now: u64, out: &mut Out) {
        if self.caller.is_busy() || self.floor.busy() {
            return tracing::info!("no huddle: there is one already");
        }
        if let Err(why) = self.write(cause, asked.clone(), now, out) {
            self.nothing(why, &asked, out);
        }
    }

    fn write(&mut self, cause: &Cause, asked: Asked, now: u64, out: &mut Out) -> Result<(), &'static str> {
        let client = self.client.clone().ok_or("no API key under [claude]")?;
        self.messages.retain(|at| now.saturating_sub(*at) < system::get().huddle.pace_minutes * 60_000);
        let can = Can { agents: self.agents.clone(), bets: self.bets(), pace: self.messages.len() };
        let basis = Basis::of(cause, &self.known, &self.now, &self.cast, can)?;
        let (model, cast) = (self.config.model, self.cast.clone());
        let set_aside = self.caller.reserve(basis.worst_case(model, &cast))?;
        self.last = Some(now);
        let asks = basis.clone();
        self.caller.start(set_aside, Calling { basis, asked, unwanted: false }, out, |teller| async move {
            asks.huddle(&client, model, &cast, &teller).await
        });
        Ok(())
    }

    /// Only the host is told that nothing came of it, and only when the host asked.
    fn nothing(&self, why: &str, asked: &Asked, out: &mut Out) {
        tracing::warn!(%why, "no huddle");
        let Some(re) = asked.re else { return };
        let me = self.cast.get(asked.by.as_deref());
        let text = match me.language() {
            Language::English => "Nothing comes to mind right now that is worth your time.",
            Language::Spanish => "Ahora no se nos ocurre nada que valga la pena.",
        };
        let line_id = format!("huddle-none-{re}");
        let offer =
            Offer { line_id, text: text.into(), persona: Some(me.id.clone()), mood: Mood::Neutral, about: None };
        out.answer(re, persona::OFFER_HUDDLE, json!(offer));
    }

    fn receive(&mut self, now: u64, out: &mut Out) {
        // How a bet ended is said first.
        if self.floor.busy() {
            return self.caller.watch.pass_on(out);
        }
        let Some((huddle, Calling { basis, asked, unwanted })) = self.caller.came(out) else { return };
        match huddle.unwrap_or_else(|why| Err(why.into())) {
            _ if unwanted => tracing::info!("no huddle: it was not wanted any more"),
            Err(why) => self.nothing(&why, &asked, out),
            Ok(Huddle { stays: Stays::Bet(bet), .. })
                if bet.on.job.as_ref().is_some_and(|id| !self.known.is_running(id)) =>
            {
                self.nothing("the job that they bet on is over", &asked, out);
            }
            Ok(Huddle { talk, end, stays, .. }) => {
                self.staked = match &stays {
                    Stays::Bet(bet) => Some(bet.on.clone()),
                    Stays::Note(_) => None,
                };
                let talk = talk.into_iter().map(|line| (line, None));
                self.floor.begin(talk.chain([(end, Some(stays))]), now);
                self.behind = Some(basis);
            }
        }
    }

    /// Drops the huddle that is being made or said.
    fn drop(&mut self) {
        self.wanted = None;
        self.staked = None;
        self.result = None;
        self.floor.end();
        if let Some(calling) = self.caller.about_mut() {
            calling.unwanted = true;
        }
    }

    fn removed(&mut self, removed: &Removed) {
        let is_gone = |from: &Origin| removed.covers(from);
        let basis = self.caller.about().map(|calling| &calling.basis);
        let said = self.behind.as_ref().filter(|_| self.floor.busy());
        // Nobody can tell what in it came from the message.
        if [basis, said].into_iter().flatten().any(|basis| basis.has(is_gone)) {
            self.drop();
        }
    }

    fn ordered(&mut self, cmd: Cmd, re: u64, now: u64, out: &mut Out) {
        self.floor.host_spoke(now);
        match cmd.cmd {
            Command::Shush => self.drop(),
            Command::Forget if self.known.forgets_now(&cmd.args) => {
                self.drop();
                self.bet = None;
            }
            Command::Huddle => {
                self.begin(&Cause::Host(cmd.args.trim().into()), Asked { re: Some(re), by: cmd.to }, now, out)
            }
            _ => {}
        }
    }
}

impl Node for HuddleNode {
    const WHO: &str = "huddle";
    const MAY: Grant = Grant {
        say: &[persona::OFFER_HUDDLE, claude::DONE],
        hear: &[
            digest::READY,
            vote::OPEN,
            vote::RESULT,
            job::SESSION_DONE,
            job::SESSION_FAILED,
            job::TASK_DONE,
            job::TASK_FAILED,
            twitch::EVENT,
            twitch::REMOVED,
            host::CMD,
            host::NOW,
            persona::SPEAK,
            persona::DONE,
        ],
        // That the host talks or chat writes is enough. What it was is for others.
        peek: &[host::HEARD, host::HEARING, twitch::CHAT],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let now = steady_ms();
        match sig.topic.as_str() {
            host::HEARD | host::HEARING => self.floor.host_spoke(now),
            host::CMD => {
                if let Some(cmd) = sig.read::<Cmd>() {
                    self.ordered(cmd, sig.n, now, out);
                }
            }
            host::NOW => {
                if let Some(on) = sig.read::<Now>() {
                    self.now = on.text;
                }
            }
            digest::READY => {
                if let Some(ready) = sig.read::<Ready>().filter(|ready| ready.noted || !ready.questions.is_empty()) {
                    self.happened(Cause::Recap(ready.questions), now);
                }
            }
            vote::OPEN => {
                if let Some(open) = sig.read::<Open>() {
                    self.floor.vote_opened(now, open.for_ms);
                }
            }
            vote::RESULT => self.happened(Cause::Vote, now),
            twitch::CHAT => {
                self.messages.push_back(now);
                while self
                    .messages
                    .front()
                    .is_some_and(|at| now.saturating_sub(*at) >= system::get().huddle.pace_minutes * 60_000)
                {
                    self.messages.pop_front();
                }
                self.saw(About::Messages, 1);
            }
            twitch::EVENT => match sig.read::<Event>().map(|event| event.what) {
                Some(Happening::Raid { .. }) => self.saw(About::Raid, 1),
                Some(Happening::Follow { .. }) => self.saw(About::Followers, 1),
                Some(Happening::Follows { count }) => self.saw(About::Followers, count),
                _ => {}
            },
            twitch::REMOVED => {
                if let Some(removed) = sig.read::<Removed>() {
                    self.removed(&removed);
                }
            }
            persona::SPEAK => {
                if let Some(speak) = sig.read::<Speak>()
                    && let Some((_, Some(stays))) = self.floor.speaking(&speak.line_id, now)
                {
                    // Only what viewers and the host heard is remembered, and holds.
                    match (stays, self.known.past()) {
                        (Stays::Note(leaves), Some(past)) => past.add_from(leaves.from, &leaves.note, leaves.who),
                        (Stays::Note(_), None) => {}
                        (Stays::Bet(bet), _) => {
                            (self.staked, self.last_bet) = (None, Some(bet.on.about));
                            self.bet = Some(bet::Open::new(bet, now));
                        }
                    }
                }
            }
            persona::DONE => {
                if let Some(done) = sig.read::<Done>() {
                    self.floor.finished(&done.line_id, done.outcome, now);
                }
            }
            topic => {
                if let Some(Job { id }) = sig.read() {
                    self.job_ended(&id, [job::SESSION_DONE, job::TASK_DONE].contains(&topic));
                }
                self.happened(Cause::Job, now);
            }
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if let Some(has_happened) = self.bet.as_ref().and_then(|bet| bet.is_over(now)) {
            self.settle(has_happened);
        }
        if let Some(line) = self.result.take_if(|_| !self.floor.busy()) {
            self.floor.begin([(line, None)], now);
        }
        self.receive(now, out);
        if let Some((cause, _)) = self.wanted.take_if(|(_, at)| now >= *at && !self.floor.busy()) {
            self.begin(&cause, Asked::default(), now, out);
        }
        if let Some((line_id, (Line { who, text, mood }, _))) = self.floor.next(now) {
            out.say(persona::OFFER_HUDDLE, json!(Offer { line_id, text, persona: Some(who), mood, about: None }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::Told;
    use pulse_settings::cast::{Persona, Shared};

    /// A bet of Ene against Kaz on the session under way, which ends like this.
    fn ends(well: bool, may_run: bool) -> Option<String> {
        let shared = Shared { main: Some("ene".into()), ..Shared::default() };
        let cast = vec![Persona::new("ene", "Ene", "a tease"), Persona::new("kaz", "Kaz", "a robot")];
        let cast = Cast::new(shared, cast).unwrap();
        let budget = Budget::open(0.0, &std::env::temp_dir().join("pulse-no-such-folder"), "huddle");
        let known = Known::default();
        let mut node = HuddleNode::new(config::Huddle::default(), &cast, None, budget).knowing(known.clone());
        assert!(node.bets().is_empty(), "nothing is under way");
        known.set("session", "1", Told::default());
        assert_eq!(node.bets(), [Stake { about: About::Session, job: Some("1".into()) }]);
        let wish = json!({"about": "session", "yes": "Ene", "no": "Kaz"});
        let bet = serde_json::from_value::<bet::Wish>(wish).unwrap().fit(&node.bets(), &cast).unwrap();
        node.bet = Some(bet::Open::new(bet, 0));
        assert_eq!(node.bet.as_ref().unwrap().is_over(u64::MAX), None, "a job takes as long as it takes");
        known.set("session", "2", Told::default());
        assert!(node.known.only("session").is_none());
        node.job_ended("2", true);
        assert!(node.bet.is_some(), "that was the other one");
        known.set("session", "1", Told { ended: Some(1), may_run, ..Told::default() });
        node.job_ended("1", well);
        assert!(node.bet.is_none());
        node.result.map(|line| line.text)
    }

    #[test]
    fn a_bet_on_a_job_ends_with_it() {
        let lost = |who: &str, how: &str| Some(format!("{who}, you lost our bet. Pulse counted: the session {how}."));
        assert_eq!(ends(true, false), lost("Kaz", "ended well"));
        assert_eq!(ends(false, false), lost("Ene", "did not end well"));
        assert_eq!(ends(false, true), None, "nobody knows, so nobody wins");
    }
}
