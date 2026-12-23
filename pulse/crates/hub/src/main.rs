mod check;
#[cfg(test)]
mod demo_tests;
mod keep_log;

use pulse_agents::{
    Codes, DemoNode, DigestNode, HuddleNode, Known, Past, ResponderNode, SessionRunner, TaskRunner, budget::Budget,
};
use pulse_core::{
    Language,
    cast::{Cast, Voice},
    config::Config,
    effects, viewers,
};
use pulse_hub::{
    Hub, Passes, gate,
    host::{host, keep_program, keep_up},
    minds::{backstage::Backstage, chat_wall::ChatWall},
    unheard,
};
use pulse_persona::{
    ChatAskerNode, ChatReaderNode, DeskNode, HostCaption, HostGate, IdleNode, MouthNode, NowNode, Presenter,
    ThanksNode, ViewerGate, VoiceNode,
    host_gate::Names,
    host_mic::HostMic,
    phrasebook::Phrasebook,
    presenter::Pictures,
    program::keep,
    voice::{self, Synth},
};
use pulse_twitch::follows;
use pulse_wire::{vote::Subject, world::By};
use pulse_world::{Herald, HintsNode, ThemeNode, VoteNode, WorldKeeper};
use std::{
    collections::HashMap,
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    path::{Path, PathBuf},
    process::exit,
    sync::Arc,
    time::Duration,
};

const USAGE: &str = "usage: pulse [--config FILE] [--bind ADDR] [--dev-open | --check | --demo]

  --config FILE   what to run, instead of pulse.toml
  --bind ADDR     the address of the overlay, instead of `bind` in the config
  --check         looks whether everything that the config names is there, and ends
  --demo          shows the overlay with made-up viewers, votes, a raid, a job and Claude, round after round, to place it
                  in OBS. It needs no pulse.toml. If there is one, only its look and its address count. It connects to
                  nothing, costs nothing and keeps nothing
  --dev-open      any program on this PC may say anything, for development";

struct Setup {
    bind: SocketAddr,
    passes: Passes,
    config: Config,
    /// Where paths in the config are resolved from.
    home: PathBuf,
    /// Anyone on this machine may say anything.
    open: bool,
    /// Only look whether everything is there.
    check: bool,
    /// The config is that of [`Config::demo`].
    demo: bool,
}

fn setup(mut args: impl Iterator<Item = String>) -> Result<Setup, String> {
    let (mut path, mut bind, mut open, mut check, mut demo) = (None, None, false, false, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => path = Some(args.next().ok_or(USAGE)?),
            "--bind" => bind = Some(args.next().ok_or(USAGE)?),
            "--dev-open" => open = true,
            "--check" => check = true,
            "--demo" => demo = true,
            _ => return Err(USAGE.into()),
        }
    }
    if demo && (open || check) {
        return Err(USAGE.into());
    }
    let named = path.is_some();
    let path = path.unwrap_or_else(|| "pulse.toml".into());
    let read = || {
        let text = std::fs::read_to_string(&path).map_err(|e| {
            format!("cannot read {path}: {e}\nwrite a config, or pass --dev-open for local development")
        })?;
        Config::parse(&text).map_err(|e| format!("{path}: {e}"))
    };
    let (config, passes) = if open {
        (Config::open(), Passes::open())
    } else if demo {
        // It works without a file, but not without the one that was asked for.
        let owners = if named || Path::new(&path).exists() { read()? } else { Config::open() };
        (Config::demo(owners), Passes::default())
    } else {
        let config = read()?;
        let passes = config.passes();
        (config, passes)
    };
    let bind: SocketAddr =
        bind.unwrap_or_else(|| config.bind.clone()).parse().map_err(|e| format!("bad bind address: {e}"))?;
    if open && !bind.ip().is_loopback() {
        return Err("--dev-open only binds a loopback address".into());
    }
    let home = Path::new(&path).parent().map(Path::to_path_buf).unwrap_or_default();
    Ok(Setup { bind, passes, config, home, open, check, demo })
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

/// Reads the host's lines from `file`. A demo has only the built-in ones.
fn phrasebook(setup: &Setup, file: &str, cast: &Cast, seed: u64) -> Result<Phrasebook, String> {
    if setup.demo {
        return Phrasebook::parse("", cast, seed);
    }
    let path = setup.home.join(file);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    Phrasebook::parse(&text, cast, seed).map_err(|e| format!("{}: {e}", path.display()))
}

/// The model account, if a key was given.
fn claude(setup: &Setup) -> Result<Option<anthropic::Client>, anthropic::ConfigError> {
    let Some(key) = setup.config.claude.api_key.reveal() else { return Ok(None) };
    // No retries, so that one request is never billed twice.
    let client = anthropic::Client::builder().api_key(key).max_retries(0).timeout(Duration::from_secs(60)).build()?;
    Ok(Some(client))
}

/// The owner's login on Twitch.
fn twitch_login(setup: &Setup) -> PathBuf {
    setup.home.join("cache").join("twitch-login.json")
}

/// A server on this PC in place of the real one, for tests. Only a debug build looks for it.
fn fake(name: &str) -> Option<SocketAddr> {
    let at = std::env::var(name).ok().filter(|_| cfg!(debug_assertions))?;
    at.parse().ok().filter(|at: &SocketAddr| at.ip().is_loopback())
}

/// Asked instead of GitHub, and of claude.ai for a task.
fn fake_github() -> Option<String> {
    fake("PULSE_FAKE_GITHUB").map(|at| format!("http://{at}"))
}

/// Starts every feature that has a table. Listeners come before those who speak to them.
/// Each is given as a way to make its node, so that the hub can make another one.
async fn start(hub: &Arc<Hub>, setup: &'static Setup) -> Result<(), pulse_link::Error> {
    let config = &setup.config;
    let hub = || hub.clone();
    // Every demo picks the same lines, so that two of them can be compared.
    let seed = if setup.demo { 0 } else { pulse_hub::hub::now().unix_ms };
    // Kept as long as the hub, like the config that it is made from.
    let cast: Option<&'static Cast> = config.cast()?.map(|cast| &*Box::leak(Box::new(cast)));
    if let Some(chat) = &config.chat {
        host(hub(), || Ok(ChatWall::new(chat))).await?;
    }
    host(hub(), || Ok(ThemeNode::new(config.theme))).await?;
    if let Some(told) = config.off_but_seen() {
        tracing::info!("{told}");
    }
    if let Some(world) = &config.world {
        host(hub(), || Ok(WorldKeeper::new(config.effects()).viewers_rest(world.viewers_rest_seconds))).await?;
        host(hub(), || Ok(Herald::new(config.effects()))).await?;
        let open = effects::open_to(&config.effects(), By::Viewer);
        if !open.is_empty() {
            host(hub(), move || Ok(ViewerGate::new(config.host.user_id.clone(), open.clone()))).await?;
        }
    }
    // Of what is shown and names nobody.
    let language = cast.map_or(Language::default(), |cast| cast.main().language());
    if let Some(hints) = &config.hints {
        host(hub(), move || Ok(HintsNode::new(hints.every_minutes, &viewers::can(config), language))).await?;
    }
    if let Some(vote) = &config.vote {
        let mut vote = vote.clone();
        let weathers = config.weathers();
        vote.about.retain(|subject| *subject != Subject::Weather || !weathers.is_empty());
        tracing::info!(seed, "ties in a vote are seeded");
        host(hub(), move || Ok(VoteNode::new(vote.clone(), weathers.clone(), cast.cloned(), seed))).await?;
    }
    let (watched, desk) = (config.backstage.is_some(), config.desk.is_some());
    if watched {
        host(hub(), move || Ok(Backstage::new(language).beside_desk(desk))).await?;
    }
    if let Some(desk) = &config.desk {
        host(hub(), move || Ok(DeskNode::new(desk.cooldown_seconds.saturating_mul(1_000), language))).await?;
    }
    // Everything here speaks through a persona, so `Config` refuses it without one.
    if let Some(cast) = cast {
        let deny = &cast.deny;
        if let Some(dir) = &cast.media {
            hub().serve_media(setup.home.join(dir));
        }
        let pictures: Pictures = cast.personas().iter().map(|p| (p.id.clone(), p.avatar.clone())).collect();
        host(hub(), move || Ok(Presenter::new(pictures.clone()))).await?;
        if cast.personas().iter().any(|persona| persona.voice.is_some()) {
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
                answers: Arc::default(),
                home: home.clone(),
                cache: cache.clone(),
            };
            let voices = cast.personas().iter().filter_map(|p| Some((p.id.clone(), synth(p.voice.as_ref()?))));
            let voices: HashMap<String, Synth> = voices.collect();
            for voice in voices.values().filter(|v| !v.server.is_empty()) {
                let (server, home) = (voice.server.clone(), voice.home.clone());
                keep_program(hub(), "voice server", voice.answers.clone(), move || keep(&server, &home))?;
            }
            host(hub(), move || Ok(VoiceNode::new(&cast.main().id, voices.clone()))).await?;
            unheard::watch(hub());
        }
        let bus = hub();
        host(hub(), move || Ok(MouthNode::new(&cast.main().id, deny).after(bus.bus().recent()))).await?;
        if let Some(reader) = &config.reader {
            let (gap, viewer_gap) = (reader.gap_seconds, reader.viewer_gap_seconds);
            host(hub(), move || {
                let (gap_ms, viewer_gap_ms) = (gap.saturating_mul(1_000), viewer_gap.saturating_mul(1_000));
                let node = ChatReaderNode::new(reader.every, gap_ms, viewer_gap_ms, cast, config.host.user_id.clone());
                Ok(node.by(reader.who.clone()))
            })
            .await?;
        }
        if let Some(idle) = &config.idle {
            tracing::info!(seed, "phrasebook picks are seeded");
            let book = phrasebook(setup, &idle.phrasebook, cast, seed)?;
            let gap_ms = idle.seconds.saturating_mul(1_000);
            host(hub(), move || Ok(IdleNode::new(gap_ms, book.clone()).by(idle.who.clone()))).await?;
        }
        if let Some(events) = &config.events {
            tracing::info!(seed, "lines for events are seeded");
            let book = phrasebook(setup, &events.phrasebook, cast, seed)?;
            host(hub(), move || Ok(ThanksNode::new(events.clone(), book.clone(), deny))).await?;
        }
        let past = config.digest.as_ref().filter(|d| d.remember).map(|_| Past::open(&setup.home, deny));
        let known = Known::new(past.clone());
        if let Some(digest) = &config.digest {
            if digest.ask {
                let gap_ms = digest.ask_every_minutes.saturating_mul(60_000);
                let host_id = &config.host.user_id;
                host(hub(), move || Ok(ChatAskerNode::new(gap_ms, cast, host_id.clone()).by(digest.who.clone())))
                    .await?;
            }
            let (client, budget) = (claude(setup)?, Budget::open(digest.max_usd, &setup.home, "digest"));
            let (past, public) = (past.clone(), config.mic.as_ref().is_none_or(|mic| mic.captions));
            host(hub(), move || {
                let node = DigestNode::new(digest.clone(), cast, client.clone(), budget.clone());
                Ok(node.watched(watched).remembering(past.clone(), public))
            })
            .await?;
        }
        if let Some(responder) = &config.responder {
            let (client, budget) = (claude(setup)?, Budget::open(responder.max_usd, &setup.home, "responder"));
            let known = known.clone();
            host(hub(), move || {
                let node = ResponderNode::new(responder.clone(), cast, client.clone(), budget.clone());
                Ok(node.watched(watched).at_desk(desk).knowing(known.clone()))
            })
            .await?;
        }
        if let Some(huddle) = &config.huddle {
            let (client, budget) = (claude(setup)?, Budget::open(huddle.max_usd, &setup.home, "huddle"));
            let known = known.clone();
            let agents: Vec<_> = config.session.iter().flat_map(|session| session.agents.keys().cloned()).collect();
            host(hub(), move || {
                let node = HuddleNode::new(huddle.clone(), cast, client.clone(), budget.clone());
                let node = node.watched(watched).knowing(known.clone()).handing_to(agents.clone());
                let login = config.twitch.as_ref().is_some_and(|twitch| twitch.client_id().is_some());
                Ok(node.counting(config.twitch.is_some(), login && twitch_login(setup).exists()))
            })
            .await?;
        }
        if let Some(github) = &config.github {
            let codes = Codes::default();
            if let (Some(session), Some(client)) = (&config.session, claude(setup)?) {
                let (known, codes) = (known.clone(), codes.clone());
                host(hub(), move || {
                    let node = SessionRunner::new(session.clone(), github.clone(), cast, client.clone(), &setup.home)?;
                    let node = fake_github().iter().fold(node, |node, url| node.served_by(url));
                    Ok(node.watched(watched).sharing(codes.clone()).knowing(known.clone()))
                })
                .await?;
            }
            if let Some(task) = &config.task {
                host(hub(), move || {
                    let node = TaskRunner::new(task, github, cast, &setup.home)?;
                    let node = fake_github().iter().fold(node, |node, url| node.served_by(url));
                    Ok(node.sharing(codes.clone()).knowing(known.clone()))
                })
                .await?;
            }
        }
        host(hub(), || Ok(NowNode::new(cast))).await?;
        let needs_name = config.mic.as_ref().is_none_or(|mic| mic.needs_name);
        let agents = config.session.iter().flat_map(|session| session.agents.keys().cloned());
        let names = Names {
            effects: effects::open_to(&config.effects(), By::Host),
            agents: agents.collect(),
            huddle: config.huddle.is_some(),
        };
        host(hub(), move || {
            Ok(HostGate::new(config.host.user_id.clone(), cast.clone(), needs_name).knowing(names.clone()))
        })
        .await?;
        if let Some(mic) = &config.mic {
            if mic.captions {
                host(hub(), || Ok(HostCaption::new(deny))).await?;
            }
            if !mic.server.is_empty() {
                keep_program(hub(), "mic server", Arc::default(), || keep(&mic.server, &setup.home))?;
            }
            host(hub(), || Ok(HostMic::start(&mic.record, &mic.transcribe, &setup.home)?)).await?;
        }
        // Last, so that everybody hears it.
        if setup.demo {
            host(hub(), || Ok(DemoNode::new(cast, &config.effects()))).await?;
        }
    }
    if let Some(twitch) = &config.twitch {
        let fake = fake("PULSE_FAKE_TWITCH");
        // It joins over the socket, so it gets a key made for this run.
        let key = pulse_hub::hub::random_hex();
        hub().bus().admit(pulse_twitch::pass(&key))?;
        keep_up(hub(), pulse_twitch::WHO, move || {
            pulse_twitch::run(pulse_twitch::Config {
                hub_url: local_ws(setup.bind),
                hub_key: Some(key.clone()),
                channel: twitch.channel.clone(),
                irc_url: fake.map_or(pulse_twitch::IRC_URL.into(), |at| format!("ws://{at}/irc")),
                follows: twitch.client_id().map(|client_id| follows::Config {
                    client_id: client_id.into(),
                    login: twitch_login(setup),
                    urls: fake.map_or_else(Default::default, |at| follows::Urls {
                        id: format!("http://{at}/oauth2"),
                        api: format!("http://{at}/helix"),
                        events: format!("ws://{at}/ws"),
                    }),
                }),
                timing: Default::default(),
            })
        });
    }
    Ok(())
}

/// Lets Ctrl+C stop the hub, and the programs it starts. A terminal or a tool that ignores Ctrl+C
/// hands that on to every program it starts.
#[cfg(windows)]
fn heed_ctrl_c() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<unsafe extern "system" fn(u32) -> i32>, add: i32) -> i32;
    }
    // SAFETY: the signature is that of Windows. Without a handler it only clears a flag of this process.
    unsafe { SetConsoleCtrlHandler(None, 0) };
}

#[tokio::main]
async fn main() {
    #[cfg(windows)]
    heed_ctrl_c();
    let mut setup = setup(std::env::args().skip(1)).unwrap_or_else(|e| {
        eprintln!("pulse: {e}");
        exit(2)
    });
    if setup.check {
        exit(if check::print(&check::check(&setup).await) { 0 } else { 1 })
    }
    if setup.open {
        eprintln!("\n  *** OPEN DEV MODE: any local program can read and write the bus ***\n");
    }
    if setup.demo {
        eprintln!("\n  DEMO: the viewers, the job and Claude are made up. It connects to nothing and costs nothing.\n");
    }
    let hub = Hub::new(std::mem::take(&mut setup.passes));
    hub.allow_origins(setup.config.origins.clone());
    // Twitch joins over the socket, so it starts once the port is known to be ours.
    let listener = tokio::net::TcpListener::bind(setup.bind).await.unwrap_or_else(|e| {
        eprintln!("pulse: cannot bind {}: {e}", setup.bind);
        exit(1)
    });
    // After the bind, so that a second hub that cannot start leaves the log of the first alone.
    let logs = setup.home.join("cache");
    keep_log::start((!setup.open && !setup.demo).then_some(logs.as_path()));
    // Read once and kept for as long as the hub runs, so every node can be made from it again.
    let setup: &'static Setup = Box::leak(Box::new(setup));
    if let Err(e) = start(&hub, setup).await {
        eprintln!("pulse: {e}");
        exit(2)
    }
    tracing::info!("hub up on http://{}", setup.bind);
    axum::serve(listener, gate::router(hub)).await.expect("serve");
}
