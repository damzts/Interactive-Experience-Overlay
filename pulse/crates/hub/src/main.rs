mod check;
mod keep_log;

use pulse_agents::{BanterNode, DigestNode, ErrandNode, ResponderNode, budget::Budget};
use pulse_core::{
    Limits,
    cast::Member,
    config::{Config, Mic, Voice},
    rate::Rate,
};
use pulse_hub::{
    Hub, Passes, gate,
    host::{host, keep_program, keep_up},
    minds::{backstage::Backstage, chat_wall::ChatWall, recorder::Recorder},
    replay::replay,
    unheard,
};
use pulse_persona::{
    ChatAskerNode, ChatReaderNode, HostCaption, HostGate, IdleNode, MouthNode, Names, NowNode, Presenter, ThanksNode,
    VoiceNode,
    host_mic::HostMic,
    phrasebook::{self, Phrasebook},
    presenter::Pictures,
    program::keep,
    voice::{self, Synth},
};
use pulse_wire::{persona::LEAD, vote::Subject};
use pulse_world::{AmbianceNode, LensNode, ThemeNode, VoteNode};
use std::{
    collections::HashMap,
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    path::{Path, PathBuf},
    process::exit,
    sync::Arc,
    time::Duration,
};

const USAGE: &str = "usage: pulse [--config FILE] [--bind ADDR] [--dev-open | --replay RECORDING | --check]";
/// Time to open the overlay before a replay starts.
const REPLAY_LEAD: Duration = Duration::from_secs(5);

struct Setup {
    bind: SocketAddr,
    passes: Passes,
    config: Config,
    /// Where paths in the config are resolved from.
    home: PathBuf,
    /// Anyone on this machine may say anything.
    open: bool,
    /// The text of a recording to play instead of running any node.
    recording: Option<String>,
    /// Only look whether everything is there.
    check: bool,
}

fn setup(mut args: impl Iterator<Item = String>) -> Result<Setup, String> {
    let (mut path, mut bind, mut open, mut recording, mut check) = (None, None, false, None, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => path = Some(args.next().ok_or(USAGE)?),
            "--bind" => bind = Some(args.next().ok_or(USAGE)?),
            "--dev-open" => open = true,
            "--check" => check = true,
            "--replay" => {
                let file = args.next().ok_or(USAGE)?;
                recording = Some(std::fs::read_to_string(&file).map_err(|e| format!("cannot read {file}: {e}"))?);
                open = true;
            }
            _ => return Err(USAGE.into()),
        }
    }
    let path = path.unwrap_or_else(|| "pulse.toml".into());
    let (config, passes) = if open {
        (if recording.is_some() { Config::closed() } else { Config::open() }, Passes::open())
    } else {
        let text = std::fs::read_to_string(&path).map_err(|e| {
            format!("cannot read {path}: {e}\nwrite a config, or pass --dev-open for local development")
        })?;
        let config = Config::parse(&text).map_err(|e| format!("{path}: {e}"))?;
        let passes = config.passes();
        (config, passes)
    };
    let bind: SocketAddr =
        bind.unwrap_or_else(|| config.bind.clone()).parse().map_err(|e| format!("bad bind address: {e}"))?;
    if open && !bind.ip().is_loopback() {
        return Err("--dev-open and --replay only bind a loopback address".into());
    }
    let home = Path::new(&path).parent().map(Path::to_path_buf).unwrap_or_default();
    Ok(Setup { bind, passes, config, home, open, recording, check })
}

/// Where a node in this process reaches the hub. A wildcard bind is reached on loopback.
fn local_ws(mut bind: SocketAddr) -> String {
    if bind.ip().is_unspecified() {
        bind.set_ip(match bind {
            SocketAddr::V4(_) => Ipv4Addr::LOCALHOST.into(),
            SocketAddr::V6(_) => Ipv6Addr::LOCALHOST.into(),
        });
    }
    format!("ws://{bind}/ws")
}

/// Reads the host's lines from `file`.
fn phrasebook<T>(setup: &Setup, file: &str, parse: impl FnOnce(&str) -> Result<T, String>) -> Result<T, String> {
    let path = setup.home.join(file);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The model account, if a key was given.
fn claude(setup: &Setup) -> Result<Option<anthropic::Client>, anthropic::ConfigError> {
    let Some(key) = setup.config.claude.api_key.reveal() else { return Ok(None) };
    // No retries, so that one request is never billed twice.
    let client = anthropic::Client::builder().api_key(key).max_retries(0).timeout(Duration::from_secs(60)).build()?;
    Ok(Some(client))
}

/// Starts every feature that has a table. Listeners come before those who speak to them.
/// Each is given as a way to make its node, so that the hub can make another one.
async fn start(hub: &Arc<Hub>, setup: &'static Setup) -> Result<(), pulse_link::Error> {
    let config = &setup.config;
    let hub = || hub.clone();
    let now = pulse_hub::hub::now().unix_ms;
    if config.recorder.is_some() {
        let first = Recorder::create(&setup.home.join("recordings"), now)?;
        host(hub(), move || Ok(first.another()?)).await?;
    }
    if config.chat.is_some() {
        host(hub(), || Ok(ChatWall::default())).await?;
    }
    // A replay brings the look it was recorded with.
    if setup.recording.is_none() {
        host(hub(), || Ok(ThemeNode::new(config.theme))).await?;
    }
    if config.ambiance.is_some() {
        tracing::info!(seed = now, "the ambient world is seeded");
        host(hub(), move || Ok(AmbianceNode::new(now))).await?;
    }
    if config.lens.is_some() {
        host(hub(), || Ok(LensNode::default())).await?;
    }
    if let Some(vote) = &config.vote {
        let mut vote = vote.clone();
        // Without `[ambiance]` there is no weather to change.
        vote.about.retain(|subject| *subject != Subject::Weather || config.ambiance.is_some());
        tracing::info!(seed = now, "ties in a vote are seeded");
        host(hub(), move || Ok(VoteNode::new(vote.clone(), now))).await?;
    }
    let watched = config.backstage.is_some();
    if watched {
        host(hub(), || Ok(Backstage::default())).await?;
    }
    // Everything here speaks through the persona, so `Config` refuses it without one.
    if let (Some(persona), Some(cast)) = (&config.persona, config.cast()) {
        let deny = &persona.deny;
        if let Some(dir) = &persona.media {
            hub().serve_media(setup.home.join(dir));
        }
        let pictures: Pictures = cast.members().map(|m| (m.id.clone(), m.who.avatar.clone())).collect();
        host(hub(), move || Ok(Presenter::new(pictures.clone()))).await?;
        if let Some(voice) = &config.voice {
            // Absolute, because the program runs in the config's folder.
            let here = if setup.home.as_os_str().is_empty() { Path::new(".") } else { &setup.home };
            let home = std::path::absolute(here)?;
            let cache = home.join("cache").join("voice");
            let deleted = voice::prune(&cache, voice::CACHE_BYTES);
            if deleted > 0 {
                tracing::info!(deleted, "old clips made room in {}", cache.display());
            }
            hub().serve_cues(cache.clone());
            let synth = |voice: &Voice| Synth {
                command: voice.command.clone(),
                server: voice.server.clone(),
                home: home.clone(),
                cache: cache.clone(),
            };
            let own = config.cast.iter().filter_map(|(id, guest)| Some((id.clone(), synth(guest.voice.as_ref()?))));
            let (lead, guests) = (synth(voice), own.collect::<HashMap<_, _>>());
            for voice in std::iter::once(&lead).chain(guests.values()).filter(|v| !v.server.is_empty()) {
                let (server, home) = (voice.server.clone(), voice.home.clone());
                keep_program("voice server", hub().bus().limits(), move || keep(&server, &home))?;
            }
            host(hub(), move || Ok(VoiceNode::new(lead.clone(), guests.clone()))).await?;
            unheard::watch(hub());
        }
        let bus = hub();
        host(hub(), move || Ok(MouthNode::new(LEAD, deny).after(bus.bus().recent()))).await?;
        if let Some(reader) = &config.reader {
            host(hub(), || Ok(ChatReaderNode::new(reader.every, deny, config.host.user_id.clone()))).await?;
        }
        if let Some(idle) = &config.idle {
            tracing::info!(seed = now, "phrasebook picks are seeded");
            let book = phrasebook(setup, &idle.phrasebook, |text| Phrasebook::parse(text, now))?;
            host(hub(), move || Ok(IdleNode::new(idle.seconds.saturating_mul(1_000), book.clone()))).await?;
        }
        if let Some(events) = &config.events {
            tracing::info!(seed = now, "lines for events are seeded");
            let lines = phrasebook(setup, &events.phrasebook, phrasebook::events)?;
            host(hub(), move || Ok(ThanksNode::new(lines.clone(), deny, now))).await?;
        }
        if let Some(digest) = &config.digest {
            if digest.ask {
                host(hub(), || Ok(ChatAskerNode::new(deny, config.host.user_id.clone()))).await?;
            }
            let (client, budget) = (claude(setup)?, Budget::open(digest.max_usd, &setup.home, "digest"));
            host(hub(), move || {
                Ok(DigestNode::new(digest.clone(), persona, client.clone(), budget.clone()).watched(watched))
            })
            .await?;
        }
        if let Some(responder) = &config.responder {
            let (client, budget) = (claude(setup)?, Budget::open(responder.max_usd, &setup.home, "responder"));
            let cast = cast.clone();
            host(hub(), move || {
                Ok(ResponderNode::new(responder.clone(), &cast, client.clone(), budget.clone()).watched(watched))
            })
            .await?;
        }
        if let Some(banter) = &config.banter {
            let (client, budget) = (claude(setup)?, Budget::open(banter.max_usd, &setup.home, "banter"));
            let cast = cast.clone();
            host(hub(), move || {
                Ok(BanterNode::new(banter.clone(), &cast, client.clone(), budget.clone()).watched(watched))
            })
            .await?;
        }
        if let Some(errand) = &config.errand {
            let client = claude(setup)?;
            host(hub(), move || {
                Ok(ErrandNode::new(errand.clone(), deny, client.clone(), &setup.home)?.watched(watched))
            })
            .await?;
        }
        host(hub(), || Ok(NowNode::new(deny))).await?;
        let called = |member: &Member| member.called().map(String::from).collect();
        let names = Names {
            lead: called(cast.get(None)),
            needed: config.mic.as_ref().is_some_and(Mic::needs_a_name),
            guests: cast.guests().iter().map(|guest| (guest.id.clone(), called(guest))).collect(),
        };
        host(hub(), move || Ok(HostGate::new(config.host.user_id.clone(), names.clone()))).await?;
        if let Some(mic) = &config.mic {
            if mic.captions {
                host(hub(), || Ok(HostCaption::new(deny))).await?;
            }
            if let Some(server) = &mic.server {
                keep_program("mic server", hub().bus().limits(), || keep(server, &setup.home))?;
            }
            host(hub(), || Ok(HostMic::start(&mic.record, &mic.transcribe, &setup.home)?)).await?;
        }
    }
    if let Some(twitch) = &config.twitch {
        // It joins over the socket, so it gets a key made for this run.
        let key = pulse_hub::hub::random_hex();
        hub().bus().admit(pulse_twitch::pass(&key))?;
        keep_up(pulse_twitch::WHO, hub().bus().limits(), move || {
            pulse_twitch::run(pulse_twitch::Config {
                hub_url: local_ws(setup.bind),
                hub_key: Some(key.clone()),
                channel: twitch.channel.clone(),
                irc_url: pulse_twitch::IRC_URL.into(),
                timing: Default::default(),
            })
        });
    }
    Ok(())
}

#[tokio::main]
async fn main() {
    let mut setup = setup(std::env::args().skip(1)).unwrap_or_else(|e| {
        eprintln!("pulse: {e}");
        exit(2)
    });
    if setup.check {
        exit(if check::print(&check::check(&setup)) { 0 } else { 1 })
    }
    if setup.open {
        eprintln!("\n  *** OPEN DEV MODE: any local program can read and write the bus ***\n");
    }
    // A replay says what a whole stream said, so it must not be throttled.
    let limits = match setup.recording {
        Some(_) => Limits { rate: Rate(10_000), ..Default::default() },
        None => Limits::default(),
    };
    let hub = Hub::with_limits(std::mem::take(&mut setup.passes), limits);
    hub.allow_origins(setup.config.origins.clone());
    // Twitch joins over the socket, so it starts once the port is known to be ours.
    let listener = tokio::net::TcpListener::bind(setup.bind).await.unwrap_or_else(|e| {
        eprintln!("pulse: cannot bind {}: {e}", setup.bind);
        exit(1)
    });
    // After the bind, so that a second hub that cannot start leaves the log of the first alone.
    let logs = setup.home.join("cache");
    keep_log::start((!setup.open).then_some(logs.as_path()));
    // Read once and kept for as long as the hub runs, so every node can be made from it again.
    let setup: &'static Setup = Box::leak(Box::new(setup));
    if let Err(e) = start(&hub, setup).await {
        eprintln!("pulse: {e}");
        exit(2)
    }
    if let Some(recording) = &setup.recording {
        let hub = hub.clone();
        tokio::spawn(async move {
            tracing::info!("open the overlay now; the replay starts in {} s", REPLAY_LEAD.as_secs());
            tokio::time::sleep(REPLAY_LEAD).await;
            match replay(&hub, recording, true).await {
                Ok(n) => tracing::info!(signals = n, "replay finished"),
                Err(e) => tracing::error!("replay stopped: {e}"),
            }
        });
    }
    tracing::info!("hub up on http://{}", setup.bind);
    axum::serve(listener, gate::router(hub)).await.expect("serve");
}
