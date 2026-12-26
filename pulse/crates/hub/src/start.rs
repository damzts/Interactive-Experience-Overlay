//! Starts every feature that is on, one function for each crate or side. Listeners come before those who speak to them.
//! Each node is given as a way to make it, so that the hub can make another one.

use super::{Setup, check::rules, claude, fake_github, phrasebook, twitch_login};
use pulse_agents::{
    Codes, DemoNode, DigestNode, HuddleNode, Known, Past, ResponderNode, SessionRunner, TaskRunner, budget::Day,
};
use pulse_hub::{
    Hub,
    host::{host, host_with, keep_program},
    unheard,
};
use pulse_link::{
    Error,
    program::{Answers, keep},
};
use pulse_persona::{
    ChatAskerNode, ChatReaderNode, HostCaption, HostGate, IdleNode, MouthNode, NowNode, Presenter, ThanksNode,
    ViewerGate, VoiceNode,
    host_gate::Names,
    host_mic::HostMic,
    presenter::Pictures,
    voice::{self, Synth},
};
use pulse_settings::{
    Language,
    cast::{Cast, Voice},
    config::Config,
    effects, system, themes, viewers,
};
use pulse_twitch::{Ignored, Reader, TwitchNode, follows};
use pulse_wire::{vote::Subject, world::By};
use pulse_world::{
    Backstage, ChatWall, DeskNode, EveningNode, FlowNode, Herald, HintsNode, RulesNode, ThemeNode, VoteNode,
    WorldKeeper, evening::Counts,
};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

/// What each function starts its nodes with.
#[derive(Clone, Copy)]
struct Start<'a> {
    hub: &'a Arc<Hub>,
    setup: &'static Setup,
    config: &'static Config,
    /// Of every random choice.
    seed: u64,
    /// The speech servers that run, by their lines. The mic and voices with the same one share it.
    servers: &'a Mutex<HashMap<Vec<String>, Arc<Answers>>>,
}

pub async fn start(hub: &Arc<Hub>, setup: &'static Setup) -> Result<(), Error> {
    let config = &setup.config;
    // Every demo picks the same lines, so that two of them can be compared.
    let seed = if setup.demo { 0 } else { pulse_hub::hub::now().unix_ms };
    // Kept as long as the hub, like the config that it is made from.
    let cast: Option<&'static Cast> = config.cast()?.map(|cast| &*Box::leak(Box::new(cast)));
    let servers = Mutex::default();
    hub.bus().vet("theme", themes::vet);
    let start = Start { hub, setup, config, seed, servers: &servers };
    start.world(cast).await?;
    // Everything here speaks through a persona, so `Config` refuses it without one.
    if let Some(cast) = cast {
        start.on_stage(cast).await?;
        start.personas(cast).await?;
        // Before anybody can spend something.
        let day = Day::open(config.claude.max_usd_per_day, &setup.home);
        let known = start.agents(cast, &day).await?;
        start.jobs(cast, known, day).await?;
        start.host_side(cast).await?;
        // Last, so that everybody hears it.
        if setup.demo {
            host(hub.clone(), || Ok(DemoNode::new(cast, &config.effects()))).await?;
        }
    }
    start.twitch().await
}

impl Start<'_> {
    fn hub(self) -> Arc<Hub> {
        self.hub.clone()
    }

    /// Starts a server for speech, unless it runs already. An empty line is none.
    fn serve(self, who: &'static str, server: &[String], home: &Path) -> std::io::Result<Arc<Answers>> {
        if server.is_empty() {
            return Ok(Arc::default());
        }
        let mut servers = self.servers.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(answers) = servers.get(server) {
            return Ok(answers.clone());
        }
        let answers = Arc::<Answers>::default();
        let (line, home) = (server.to_vec(), home.to_path_buf());
        keep_program(self.hub(), who, answers.clone(), move || keep(&line, &home))?;
        servers.insert(server.to_vec(), answers.clone());
        Ok(answers)
    }

    async fn world(self, cast: Option<&'static Cast>) -> Result<(), Error> {
        let Self { config, seed, .. } = self;
        // First, so that it knows everybody.
        if self.setup.demo || config.world.shows("flow") {
            host(self.hub(), || Ok(FlowNode::default())).await?;
        }
        if self.setup.demo || config.world.shows("evening") {
            let counts = Counts::default();
            host(self.hub(), move || Ok(EveningNode::new(counts.clone()))).await?;
        }
        if !config.when.is_empty() {
            host_with(self.hub(), rules(config), || Ok(RulesNode::new(&config.when))).await?;
        }
        if let Some(chat) = &config.chat {
            host(self.hub(), || Ok(ChatWall::new(chat))).await?;
        }
        host(self.hub(), || Ok(ThemeNode::new(config.world.theme.clone()))).await?;
        // In a demo every feature is made up, so none is missing.
        let waiting = if self.setup.demo { vec![] } else { config.waiting() };
        for told in waiting.into_iter().chain(config.off_but_seen()) {
            tracing::info!("{told}");
        }
        let keeper = || Ok(WorldKeeper::new(config.effects()).viewers_rest(config.world.viewers_rest_seconds));
        host(self.hub(), keeper).await?;
        host(self.hub(), || Ok(Herald::new(config.effects()))).await?;
        let open = effects::open_to(&config.effects(), By::Viewer);
        if !open.is_empty() {
            host(self.hub(), move || Ok(ViewerGate::new(config.host.user_id.clone(), open.clone()))).await?;
        }
        // Of what is shown and names nobody.
        let language = cast.map_or(Language::default(), |cast| cast.main().language());
        if let Some(hints) = &config.hints {
            let node = move || Ok(HintsNode::new(hints.every_minutes, &viewers::can(config), language));
            host(self.hub(), node).await?;
        }
        if let Some(vote) = &config.vote {
            let mut vote = vote.clone();
            let weathers = config.weathers();
            vote.about.retain(|subject| *subject != Subject::Weather || !weathers.is_empty());
            tracing::info!(seed, "ties in a vote are seeded");
            let node = move || Ok(VoteNode::new(vote.clone(), weathers.clone(), cast.cloned(), seed));
            host(self.hub(), node).await?;
        }
        if config.backstage.is_some() {
            let desk = config.desk.is_some();
            host(self.hub(), move || Ok(Backstage::new(language).beside_desk(desk))).await?;
        }
        if let Some(desk) = &config.desk {
            let node = move || Ok(DeskNode::new(desk.cooldown_seconds.saturating_mul(1_000), language));
            host(self.hub(), node).await?;
        }
        Ok(())
    }

    /// Their pictures, their voices and the mouth, which says what the others ask for.
    async fn on_stage(self, cast: &'static Cast) -> Result<(), Error> {
        if let Some(dir) = &cast.media {
            self.hub.serve_media(self.setup.home.join(dir));
        }
        let pictures: Pictures = cast.personas().iter().map(|p| (p.id.clone(), p.avatar.clone())).collect();
        host(self.hub(), move || Ok(Presenter::new(pictures.clone()))).await?;
        if cast.personas().iter().any(|persona| persona.voice.is_some()) {
            self.voices(cast).await?;
        }
        let bus = self.hub();
        let mouth = move || Ok(MouthNode::new(&cast.main().id, &cast.deny).after(bus.bus().recent()));
        host(self.hub(), mouth).await
    }

    async fn voices(self, cast: &'static Cast) -> Result<(), Error> {
        let home = &self.setup.home;
        // Absolute, because the program runs in the config's folder.
        let home = std::path::absolute(if home.as_os_str().is_empty() { Path::new(".") } else { home })?;
        let cache = home.join("cache").join("voice");
        let deleted = voice::prune(&cache, system::get().voice.kept_megabytes * 1_000_000);
        if deleted > 0 {
            tracing::info!(deleted, "old clips made room in {}", cache.display());
        }
        self.hub.serve_cues(cache.clone());
        let synth = |voice: &Voice| -> std::io::Result<Synth> {
            Ok(Synth {
                command: voice.command.clone(),
                server: voice.server.clone(),
                volume: voice.volume,
                answers: self.serve("voice server", &voice.server, &home)?,
                home: home.clone(),
                cache: cache.clone(),
            })
        };
        let voices = cast.personas().iter().filter_map(|p| Some((p.id.clone(), p.voice.as_ref()?)));
        let voices = voices.map(|(id, voice)| Ok((id, synth(voice)?)));
        let voices = voices.collect::<std::io::Result<HashMap<String, Synth>>>()?;
        host(self.hub(), move || Ok(VoiceNode::new(&cast.main().id, voices.clone()))).await?;
        unheard::watch(self.hub());
        Ok(())
    }

    /// What they say without a model.
    async fn personas(self, cast: &'static Cast) -> Result<(), Error> {
        let Self { setup, config, seed, .. } = self;
        if let Some(reader) = &config.reader {
            let (gap, viewer_gap) = (reader.gap_seconds, reader.viewer_gap_seconds);
            let (gap_ms, viewer_gap_ms) = (gap.saturating_mul(1_000), viewer_gap.saturating_mul(1_000));
            let host_id = &config.host.user_id;
            host(self.hub(), move || {
                let node = ChatReaderNode::new(reader.every, gap_ms, viewer_gap_ms, cast, host_id.clone());
                Ok(node.by(reader.who.clone()))
            })
            .await?;
        }
        if let Some(idle) = &config.idle {
            tracing::info!(seed, "phrasebook picks are seeded");
            let book = phrasebook(setup, &idle.phrasebook, cast, seed)?;
            let gap_ms = idle.seconds.saturating_mul(1_000);
            host(self.hub(), move || Ok(IdleNode::new(gap_ms, book.clone()).by(idle.who.clone()))).await?;
        }
        if let Some(events) = &config.events {
            tracing::info!(seed, "lines for events are seeded");
            let book = phrasebook(setup, &events.phrasebook, cast, seed)?;
            host(self.hub(), move || Ok(ThanksNode::new(events.clone(), book.clone(), &cast.deny))).await?;
        }
        Ok(())
    }

    /// Gives what they know of the stream, for the jobs.
    async fn agents(self, cast: &'static Cast, day: &Day) -> Result<Known, Error> {
        let Self { setup, config, .. } = self;
        let watched = config.backstage.is_some();
        let remembers = config.digest.as_ref().filter(|digest| digest.remember);
        let past = remembers.map(|digest| Past::open(&setup.home, &cast.deny).ending_at(digest.day_ends));
        let known = Known::new(past.clone());
        if let Some(digest) = &config.digest {
            if digest.ask {
                let gap_ms = digest.ask_every_minutes.saturating_mul(60_000);
                let host_id = &config.host.user_id;
                let asker = move || Ok(ChatAskerNode::new(gap_ms, cast, host_id.clone()).by(digest.who.clone()));
                host(self.hub(), asker).await?;
            }
            let (client, budget) = (claude(setup)?, day.budget(digest.max_usd, &setup.home, "digest"));
            let public = config.mic.as_ref().is_none_or(|mic| mic.captions);
            host(self.hub(), move || {
                let node = DigestNode::new(digest.clone(), cast, client.clone(), budget.clone());
                Ok(node.watched(watched).remembering(past.clone(), public))
            })
            .await?;
        }
        if let Some(responder) = &config.responder {
            let (client, budget) = (claude(setup)?, day.budget(responder.max_usd, &setup.home, "responder"));
            let (known, desk) = (known.clone(), config.desk.is_some());
            host(self.hub(), move || {
                let node = ResponderNode::new(responder.clone(), cast, client.clone(), budget.clone());
                Ok(node.watched(watched).at_desk(desk).knowing(known.clone()))
            })
            .await?;
        }
        if let Some(huddle) = &config.huddle {
            let (client, budget) = (claude(setup)?, day.budget(huddle.max_usd, &setup.home, "huddle"));
            let (known, agents) = (known.clone(), self.session_agents());
            host(self.hub(), move || {
                let node = HuddleNode::new(huddle.clone(), cast, client.clone(), budget.clone());
                let node = node.watched(watched).knowing(known.clone()).handing_to(agents.clone());
                let login = config.twitch.as_ref().is_some_and(|twitch| twitch.client_id().is_some());
                Ok(node.counting(config.twitch.is_some(), login && twitch_login(setup).exists()))
            })
            .await?;
        }
        Ok(known)
    }

    /// The names of those that a session can be given to.
    fn session_agents(self) -> Vec<String> {
        self.config.session.iter().flat_map(|session| session.agents.keys().cloned()).collect()
    }

    async fn jobs(self, cast: &'static Cast, known: Known, day: Day) -> Result<(), Error> {
        let Self { setup, config, .. } = self;
        let Some(github) = &config.github else { return Ok(()) };
        let codes = Codes::default();
        if let (Some(session), Some(client)) = (&config.session, claude(setup)?) {
            let (watched, known, codes) = (config.backstage.is_some(), known.clone(), codes.clone());
            host(self.hub(), move || {
                let node = SessionRunner::new(session.clone(), github.clone(), cast, client.clone(), &setup.home)?;
                let node = fake_github().iter().fold(node, |node, url| node.served_by(url));
                Ok(node.watched(watched).within(day.clone()).sharing(codes.clone()).knowing(known.clone()))
            })
            .await?;
        }
        if let Some(task) = &config.task {
            host(self.hub(), move || {
                let node = TaskRunner::new(task, github, cast, &setup.home)?;
                let node = fake_github().iter().fold(node, |node, url| node.served_by(url));
                Ok(node.sharing(codes.clone()).knowing(known.clone()))
            })
            .await?;
        }
        Ok(())
    }

    /// What the host says, types and is told.
    async fn host_side(self, cast: &'static Cast) -> Result<(), Error> {
        let Self { setup, config, .. } = self;
        host(self.hub(), || Ok(NowNode::new(cast))).await?;
        let needs_name = config.mic.as_ref().is_none_or(|mic| mic.needs_name);
        let names = Names {
            effects: effects::open_to(&config.effects(), By::Host),
            agents: self.session_agents().into_iter().collect(),
            huddle: config.huddle.is_some(),
        };
        host(self.hub(), move || {
            Ok(HostGate::new(config.host.user_id.clone(), cast.clone(), needs_name).knowing(names.clone()))
        })
        .await?;
        if let Some(mic) = &config.mic {
            if mic.captions {
                host(self.hub(), || Ok(HostCaption::new(&cast.deny))).await?;
            }
            let answers = self.serve("mic server", &mic.server, &setup.home)?;
            host(self.hub(), move || {
                let answers = answers.clone();
                Ok(match mic.listen.is_empty() {
                    true => HostMic::start(&mic.record, &mic.transcribe, &setup.home, answers)?,
                    false => HostMic::listen(&mic.listen, &setup.home, answers)?,
                })
            })
            .await?;
        }
        Ok(())
    }

    async fn twitch(self) -> Result<(), Error> {
        let Some(twitch) = &self.config.twitch else { return Ok(()) };
        let fake = self.setup.fake_twitch;
        let reader = Reader::new(pulse_twitch::Config {
            channel: twitch.channel.clone(),
            irc_url: fake.map_or(pulse_twitch::IRC_URL.into(), |at| format!("ws://{at}/irc")),
            ignored: Ignored { logins: twitch.ignore.clone(), host_id: self.config.host.user_id.clone() },
            follows: twitch.client_id().map(|client_id| follows::Config {
                client_id: client_id.into(),
                login: twitch_login(self.setup),
                urls: fake.map_or_else(Default::default, |at| follows::Urls {
                    id: format!("http://{at}/oauth2"),
                    api: format!("http://{at}/helix"),
                    events: format!("ws://{at}/ws"),
                }),
            }),
            timing: Default::default(),
        });
        host(self.hub(), move || Ok(TwitchNode::start(reader.clone()))).await
    }
}
