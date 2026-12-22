use pulse_core::config::{Config, DEFAULT_BIND};
use pulse_hub::{Hub, Passes, gate, host, minds::chat_wall::ChatWall};
use pulse_persona::{HostGate, MouthNode, Presenter};
use std::{
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    path::Path,
    process::exit,
};

/// There is one persona; its id travels in the body until there is a second.
const PERSONA: &str = "main";
const USAGE: &str = "usage: pulse [--config FILE] [--bind ADDR] [--dev-open]";

struct Setup {
    bind: SocketAddr,
    passes: Passes,
    nodes: Vec<String>,
    origins: Vec<String>,
    /// Channel and hub password for the `twitch` node, when it is listed.
    twitch: Option<(String, String)>,
    host_id: Option<String>,
    persona: pulse_core::config::Persona,
}

fn setup(mut args: impl Iterator<Item = String>) -> Result<Setup, String> {
    let (mut path, mut bind, mut open) = (None, None, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => path = Some(args.next().ok_or(USAGE)?),
            "--bind" => bind = Some(args.next().ok_or(USAGE)?),
            "--dev-open" => open = true,
            _ => return Err(USAGE.into()),
        }
    }
    let (configured_bind, passes, nodes, origins, twitch, host_id, persona) = if open {
        let nodes = ["chat-wall", "host-gate", "mouth", "presenter"].map(String::from).into();
        (DEFAULT_BIND.to_string(), Passes::open(), nodes, vec![], None, None, Default::default())
    } else {
        let path = path.unwrap_or_else(|| "pulse.toml".into());
        let text = std::fs::read_to_string(&path).map_err(|e| {
            format!("cannot read {path}: {e}\nwrite a config, or pass --dev-open for local development")
        })?;
        let config = Config::parse(&text).map_err(|e| format!("{path}: {e}"))?;
        let twitch = config.twitch.as_ref().zip(config.key("twitch")).map(|(t, key)| (t.channel.clone(), key.into()));
        let (bind, passes) = (config.bind.clone(), config.passes());
        (bind, passes, config.nodes, config.origins, twitch, config.host.user_id, {
            let mut persona = config.persona;
            // Relative to the config file, so the folder is found from anywhere.
            persona.media =
                persona.media.map(|dir| Path::new(&path).with_file_name(dir).to_string_lossy().into_owned());
            persona
        })
    };
    let bind: SocketAddr = bind.unwrap_or(configured_bind).parse().map_err(|e| format!("bad bind address: {e}"))?;
    if open && !bind.ip().is_loopback() {
        return Err("--dev-open only binds a loopback address".into());
    }
    Ok(Setup { bind, passes, nodes, origins, twitch, host_id, persona })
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

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let open = std::env::args().any(|a| a == "--dev-open");
    let setup = setup(std::env::args().skip(1)).unwrap_or_else(|e| {
        eprintln!("pulse: {e}");
        exit(2)
    });
    if open {
        eprintln!("\n  *** OPEN DEV MODE: any local program can read and write the bus ***\n");
    }
    let hub = Hub::new(setup.passes);
    hub.allow_origins(setup.origins);
    if let Some(dir) = &setup.persona.media {
        hub.serve_media(dir.into());
    }
    // Twitch joins over the socket, so it starts once the port is known to be ours.
    let listener = tokio::net::TcpListener::bind(setup.bind).await.unwrap_or_else(|e| {
        eprintln!("pulse: cannot bind {}: {e}", setup.bind);
        exit(1)
    });
    for node in &setup.nodes {
        let started = match node.as_str() {
            "chat-wall" => host(hub.clone(), ChatWall::default()).await,
            "host-gate" => host(hub.clone(), HostGate::new(setup.host_id.clone())).await,
            "mouth" => host(hub.clone(), MouthNode::new(PERSONA, &setup.persona.deny)).await,
            "presenter" => host(hub.clone(), Presenter::new(setup.persona.avatar.clone())).await,
            "twitch" => match setup.twitch.clone() {
                Some((channel, key)) => Ok(tokio::spawn(pulse_twitch::run(pulse_twitch::Config {
                    hub_url: local_ws(setup.bind),
                    hub_key: Some(key),
                    channel,
                    irc_url: pulse_twitch::IRC_URL.into(),
                    timing: Default::default(),
                }))),
                None => Err("the twitch node needs a config file".into()),
            },
            other => Err(format!("unknown node {other:?} in `nodes`").into()),
        };
        if let Err(e) = started {
            eprintln!("pulse: {e}");
            exit(2)
        }
    }
    tracing::info!("hub up on http://{}", setup.bind);
    axum::serve(listener, gate::router(hub)).await.expect("serve");
}
