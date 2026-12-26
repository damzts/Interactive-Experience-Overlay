//! `pulse --demo`: stands in for all that is outside, so that the overlay can be seen without a stream. It says what `twitch`,
//! `responder`, `chat-digest` and `session-runner` would say, by the clock alone, and the other nodes do the rest. It hears
//! nothing and asks nobody.

use crate::{
    demo_script::{Act, Errand, JOB_MAX_USD, JobStage, ROUND_MS, SCRIPT, STREAMER, Viewer},
    job::{Finished, Manner, News, SESSION, Shown, Subject},
    job_words::Note,
    known::Told,
};
use pulse_core::Secret;
use pulse_link::{Grant, Node, Out};
use pulse_settings::{
    Language,
    cast::{Cast, Who},
    effects::{Effect, open_to},
    jobs::GitHub,
};
use pulse_wire::{
    claude::{self, Done, Start, Thinking, Work},
    job,
    persona::{self, Mood, Offer},
    responder::{self, Asked},
    stage,
    twitch::{self, Chat, Event, Origin, User},
    world::By,
};
use serde_json::json;
use std::{collections::BTreeMap, time::Duration};

const ROOM: &str = "demo";

struct Question {
    line_id: String,
    viewer: &'static str,
    about: Origin,
    persona_id: String,
}

pub struct DemoNode {
    cast: Cast,
    answers: Who,
    /// Apart from `answers`, so that two personas both answer in each round.
    sums_up: Who,
    unvoted_weathers: Vec<String>,
    news: News,
    /// Those under way, by their agent.
    jobs: BTreeMap<&'static str, Shown>,
    asked: Option<Question>,
    round_began: Option<u64>,
    next_act: usize,
    ids: u64,
}

impl DemoNode {
    pub fn new(cast: &Cast, effects: &[Effect]) -> Self {
        let who = Who::from(cast.personas().iter().map(|persona| persona.id.clone()).collect::<Vec<_>>());
        // In the script most vote for the first answer.
        let voted = open_to(effects, By::Vote).into_iter().next();
        let long =
            open_to(effects, By::Host).into_iter().filter(|effect| effect.is_long() && Some(effect) != voted.as_ref());
        // Without a repository and a token there is nobody to ask, so this can only show a job.
        let nowhere = GitHub { github_token: Secret::default(), repo: String::new(), base: String::new() };
        let manner = Manner { who: who.clone(), on_stream: true, full_report: true, show_seconds: 12 };
        Self {
            cast: cast.clone(),
            answers: who.clone(),
            sums_up: who,
            unvoted_weathers: long.map(|effect| effect.name).collect(),
            news: News::new(SESSION, manner, &nowhere, &[], cast),
            jobs: BTreeMap::new(),
            asked: None,
            round_began: None,
            next_act: 0,
            ids: 0,
        }
    }

    fn language(&self) -> Language {
        self.cast.main().language()
    }

    fn id(&mut self) -> String {
        self.ids += 1;
        format!("demo-{}", self.ids)
    }

    fn chat(&mut self, viewer: Viewer, text: &str, badges: &[&str], out: &mut Out) -> Origin {
        let User { user_id, login, display } = user(viewer);
        let chat = Chat {
            id: self.id(),
            room: ROOM.into(),
            login,
            user_id,
            display,
            text: text.into(),
            color: viewer.color.map(String::from),
            badges: badges.iter().map(|badge| badge.to_string()).collect(),
            ..Chat::default()
        };
        out.say(twitch::CHAT, json!(chat));
        chat.origin()
    }

    fn act(&mut self, act: &Act, out: &mut Out) {
        let language = self.language();
        match act {
            Act::Chat(viewer, text) => _ = self.chat(*viewer, text.of(language), &[], out),
            Act::StreamerTypes(text) => self.types(text.of(language), out),
            Act::Votes(viewer, answer) => _ = self.chat(*viewer, &format!("!{answer}"), &[], out),
            Act::StreamerBringsWeather => {
                if let Some(effect) = self.unvoted_weathers.first().cloned() {
                    self.types(&format!("!effect {effect}"), out);
                    self.unvoted_weathers.rotate_left(1);
                }
            }
            Act::Happens(viewer, what) => {
                let event = Event { id: self.id(), room: ROOM.into(), at: 0, what: what(user(*viewer)) };
                out.say(twitch::EVENT, json!(event));
            }
            Act::Asks(viewer, text) => {
                let she = self.cast.get(self.answers.turn().as_deref()).clone();
                let (text, persona) = (text.of(she.language()).replace("{name}", &she.name), she.id);
                let about = self.chat(*viewer, &text, &[], out);
                let (line_id, viewer) = (self.id(), viewer.name);
                out.say(
                    responder::THINKING,
                    json!(responder::Thinking { line_id: line_id.clone(), persona: persona.clone() }),
                );
                let asked = Asked { line_id: line_id.clone(), viewer: viewer.into(), text, about: about.clone() };
                out.say(responder::ASKED, json!(asked));
                out.say(claude::START, json!(Start { work: Work::Reply }));
                self.asked = Some(Question { line_id, viewer, about, persona_id: persona.clone() });
            }
            Act::Answers(mood, text) => {
                let Some(Question { line_id, viewer, about, persona_id }) = self.asked.take() else { return };
                used(Work::Reply, [1_900, 140, 60], 0.003, out);
                let text = format!("{viewer}, {}", text.of(self.cast.get(Some(&persona_id)).language()));
                let offer = Offer { line_id, text, persona: Some(persona_id), mood: *mood, about: Some(about) };
                out.say(persona::OFFER_REPLY, json!(offer));
            }
            Act::RecapBegins => out.say(claude::START, json!(Start { work: Work::Digest })),
            Act::Recap(text) => {
                used(Work::Digest, [4_200, 320, 90], 0.006, out);
                let she = self.cast.get(self.sums_up.turn().as_deref()).clone();
                let (line_id, text) = (self.id(), text.of(she.language()).into());
                let offer = Offer { line_id, text, persona: Some(she.id), mood: Mood::Neutral, about: None };
                out.say(persona::OFFER_DIGEST, json!(offer));
            }
            Act::Thinks(work, title) => {
                out.say(claude::THINKING, json!(Thinking { work: *work, title: title.of(language).into() }));
            }
            Act::Job(errand, stage) => self.job(errand, stage, out),
        }
    }

    fn types(&mut self, text: &str, out: &mut Out) {
        self.chat(STREAMER, text, &["broadcaster"], out);
    }

    /// Says the card of a session on the stage itself, because the runner that says it would start a real job.
    fn job(&mut self, errand: &Errand, stage: &JobStage, out: &mut Out) {
        let language = self.language();
        if let JobStage::Starts = stage {
            let goal = errand.goal.of(language).into();
            let by = self.news.next_teller();
            let of = Subject { id: format!("demo-{}", errand.agent), agent: Some(errand.agent.into()), goal };
            self.jobs.insert(errand.agent, self.news.show(by, of));
        }
        let Some(mut job) = self.jobs.remove(errand.agent) else { return };
        let note = match stage {
            JobStage::Starts => Note::Starting,
            JobStage::Leaves => Note::Working,
            JobStage::Is { on, used_usd } => Note::At(*on, Some((*used_usd, JOB_MAX_USD))),
            JobStage::Ends => {
                let (report, on_stream) = (errand.report.of(language).into(), errand.result.of(language).into());
                let end = self.news.finished(Some(errand.agent.into()), &Finished { report, on_stream, pull: None });
                self.news.end(job, end, Told::default(), None, out);
                return used(Work::Session, [182_000, 6_400, 0], errand.used_usd, out);
            }
        };
        self.news.working(&mut job, note, Told::default(), out);
        if let JobStage::Leaves = stage {
            self.news.started(&job, None, None, out);
        }
        self.jobs.insert(errand.agent, job);
    }
}

fn user(viewer: Viewer) -> User {
    let login = viewer.name.to_lowercase();
    User { user_id: login.clone(), login, display: viewer.name.into() }
}

fn used(work: Work, [input_tokens, output_tokens, thinking_tokens]: [u64; 3], usd: f64, out: &mut Out) {
    // Nothing made it.
    let model = String::new();
    out.say(claude::DONE, json!(Done { work, model, input_tokens, output_tokens, thinking_tokens, usd }));
}

impl Node for DemoNode {
    const WHO: &str = "demo";
    const MAY: Grant = Grant {
        say: &[
            twitch::CHAT,
            twitch::EVENT,
            responder::THINKING,
            responder::ASKED,
            persona::OFFER_REPLY,
            persona::OFFER_DIGEST,
            persona::OFFER_ATTENTION,
            claude::START,
            claude::THINKING,
            claude::DONE,
            job::SESSION_START,
            job::SESSION_DONE,
            job::SESSION_FAILED,
            stage::PUT,
        ],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }

    /// One act at a time, so that a PC that slept does not say the rest of a round at once.
    fn on_tick(&mut self, now: u64, out: &mut Out) {
        let past = now.saturating_sub(*self.round_began.get_or_insert(now));
        match SCRIPT.get(self.next_act) {
            Some((at, act)) if past >= *at => {
                self.next_act += 1;
                self.act(act, out);
            }
            None if past >= ROUND_MS => (self.round_began, self.next_act) = (Some(now), 0),
            _ => {}
        }
        self.news.tick(now, out);
    }
}
