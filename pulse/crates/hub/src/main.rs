use pulse_agents::{DigestNode, ErrandNode, ResponderNode};
use pulse_core::{Limits, config::Config, rate::Rate};
use pulse_hub::{
    Hub, Passes, gate, host,
    minds::{chat_wall::ChatWall, recorder::Recorder},
    replay::replay,
};
use pulse_persona::{
    ChatReaderNode, HostGate, IdleNode, MouthNode, Presenter, VoiceNode, host_mic::HostMic, phrasebook::Phrasebook,
    voice::Synth,
};
use pulse_world::{AmbianceNode, LensNode};
use std::{
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    path::{Path, PathBuf},
    process::exit,
    sync::Arc,
    time::Duration,
};

/// There is one persona; its id travels in the body until there is a second.
const PERSONA: &str = "main";
const USAGE: &str = "usage: pulse [--config FILE] [--bind ADDR] [--dev-open | --replay RECORDING]";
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
}

fn setup(mut args: impl Iterator<Item = String>) -> Result<Setup, String> {
    let (mut path, mut bind, mut open, mut recording) = (None, None, false, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => path = Some(args.next().ok_or(USAGE)?),
            "--bind" => bind = Some(args.next().ok_or(USAGE)?),
            "--dev-open" => open = true,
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
        let nodes: &[&str] = if recording.is_some() { &[] } else { &["chat-wall", "host-gate", "mouth", "presenter"] };
        (Config::open(nodes), Passes::open())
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
    Ok(Setup { bind, passes, config, home, open, recording })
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

fn phrasebook(setup: &Setup) -> Result<Phrasebook, String> {
    let file = setup.config.persona.phrasebook.as_ref().ok_or("the idle node needs `phrasebook` under [persona]")?;
    let path = setup.home.join(file);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let seed = pulse_hub::hub::now().unix_ms;
    tracing::info!(seed, "phrasebook picks are seeded");
    Phrasebook::parse(&text, seed).map_err(|e| format!("{}: {e}", path.display()))
}

/// The model account, if a key was given.
fn claude(setup: &Setup) -> Result<Option<anthropic::Client>, anthropic::ConfigError> {
    let Some(key) = setup.config.claude.api_key.as_deref().filter(|key| !key.is_empty()) else {
        tracing::info!("model features are off: no api_key under [claude]");
        return Ok(None);
    };
    // No retries, so that one request is never billed twice.
    let client = anthropic::Client::builder().api_key(key).max_retries(0).timeout(Duration::from_secs(60)).build()?;
    Ok(Some(client))
}

async fn start(node: &str, hub: &Arc<Hub>, setup: &Setup) -> Result<(), pulse_link::Error> {
    let persona = &setup.config.persona;
    let host_id = setup.config.host.user_id.clone();
    let hub = hub.clone();
    match node {
        "chat-wall" => host(hub, ChatWall::default()).await?,
        "host-gate" => host(hub, HostGate::new(host_id)).await?,
        "mouth" => host(hub, MouthNode::new(PERSONA, &persona.deny)).await?,
        "presenter" => host(hub, Presenter::new(persona.avatar.clone())).await?,
        "chat-reader" => host(hub, ChatReaderNode::new(persona.read_every, &persona.deny, host_id)).await?,
        "idle" => host(hub, IdleNode::new(persona.idle_seconds.saturating_mul(1_000), phrasebook(setup)?)).await?,
        "recorder" => {
            let recorder = Recorder::create(&setup.home.join("recordings"), pulse_hub::hub::now().unix_ms)?;
            host(hub, recorder).await?
        }
        "voice" => {
            let voice = setup.config.voice.as_ref().ok_or("the voice node needs `command` under [voice]")?;
            // Absolute, because the program runs in the config's folder.
            let here = if setup.home.as_os_str().is_empty() { Path::new(".") } else { &setup.home };
            let home = std::path::absolute(here)?;
            let cache = home.join("cache").join("voice");
            hub.serve_cues(cache.clone());
            host(hub, VoiceNode::new(Synth { command: voice.command.clone(), home, cache })).await?
        }
        "host-mic" => {
            let mic =
                setup.config.mic.as_ref().ok_or("the host-mic node needs `record` and `transcribe` under [mic]")?;
            host(hub, HostMic::start(&mic.record, &mic.transcribe, &setup.home)?).await?
        }
        "ambiance" => {
            let seed = pulse_hub::hub::now().unix_ms;
            tracing::info!(seed, "the ambient world is seeded");
            host(hub, AmbianceNode::new(seed)).await?
        }
        "lens" => host(hub, LensNode::default()).await?,
        "chat-digest" => {
            let client = claude(setup)?;
            host(hub, DigestNode::new(setup.config.digest.clone(), &persona.deny, client)).await?
        }
        "errand-runner" => {
            let config = setup.config.errand.clone().ok_or("the errand-runner node needs [errand]")?;
            let file = setup.home.join("cache").join("errand.json");
            host(hub, ErrandNode::new(config, claude(setup)?, file)).await?
        }
        "responder" => {
            let client = claude(setup)?;
            let config = setup.config.responder.clone();
            host(hub, ResponderNode::new(config, &persona.deny, client)).await?
        }
        "twitch" => {
            let (channel, key) = setup
                .config
                .twitch
                .as_ref()
                .zip(setup.config.key("twitch"))
                .ok_or("the twitch node needs a config file with [twitch] and its pass")?;
            tokio::spawn(pulse_twitch::run(pulse_twitch::Config {
                hub_url: local_ws(setup.bind),
                hub_key: Some(key.into()),
                channel: channel.channel.clone(),
                irc_url: pulse_twitch::IRC_URL.into(),
                timing: Default::default(),
            }))
        }
        other => return Err(format!("unknown node {other:?} in `nodes`").into()),
    };
    Ok(())
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let mut setup = setup(std::env::args().skip(1)).unwrap_or_else(|e| {
        eprintln!("pulse: {e}");
        exit(2)
    });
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
    if let Some(dir) = &setup.config.persona.media {
        hub.serve_media(setup.home.join(dir));
    }
    // Twitch joins over the socket, so it starts once the port is known to be ours.
    let listener = tokio::net::TcpListener::bind(setup.bind).await.unwrap_or_else(|e| {
        eprintln!("pulse: cannot bind {}: {e}", setup.bind);
        exit(1)
    });
    for node in &setup.config.nodes {
        if let Err(e) = start(node, &hub, &setup).await {
            eprintln!("pulse: {e}");
            exit(2)
        }
    }
    if let Some(recording) = setup.recording.take() {
        let hub = hub.clone();
        tokio::spawn(async move {
            tracing::info!("open the overlay now; the replay starts in {} s", REPLAY_LEAD.as_secs());
            tokio::time::sleep(REPLAY_LEAD).await;
            match replay(&hub, &recording, true).await {
                Ok(n) => tracing::info!(signals = n, "replay finished"),
                Err(e) => tracing::error!("replay stopped: {e}"),
            }
        });
    }
    tracing::info!("hub up on http://{}", setup.bind);
    axum::serve(listener, gate::router(hub)).await.expect("serve");
}
