use pulse_core::config::{Config, DEFAULT_BIND};
use pulse_hub::{
    Hub, Passes, gate, host,
    minds::{chat_wall::ChatWall, reaper::Reaper},
};
use std::{net::SocketAddr, process::exit, sync::Arc, time::Duration};

const USAGE: &str = "usage: pulse [--config FILE] [--bind ADDR] [--dev-open]";

struct Setup {
    bind: SocketAddr,
    passes: Passes,
    nodes: Vec<String>,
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
    let (configured_bind, passes, nodes) = if open {
        (DEFAULT_BIND.to_string(), Passes::open(), vec!["chat-wall".into(), "reaper".into()])
    } else {
        let path = path.unwrap_or_else(|| "pulse.toml".into());
        let text = std::fs::read_to_string(&path).map_err(|e| {
            format!("cannot read {path}: {e}\nwrite a config, or pass --dev-open for local development")
        })?;
        let config = Config::parse(&text).map_err(|e| format!("{path}: {e}"))?;
        (config.bind.clone(), config.passes(), config.nodes)
    };
    let bind: SocketAddr = bind.unwrap_or(configured_bind).parse().map_err(|e| format!("bad bind address: {e}"))?;
    if open && !bind.ip().is_loopback() {
        return Err("--dev-open only binds a loopback address".into());
    }
    Ok(Setup { bind, passes, nodes })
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
    let hub = Arc::new(Hub::new(setup.passes));
    for node in &setup.nodes {
        let started = match node.as_str() {
            "chat-wall" => host(hub.clone(), ChatWall::default()).await,
            "reaper" => host(hub.clone(), Reaper::new(Duration::from_millis(250))).await,
            other => Err(format!("unknown node {other:?} in `nodes`").into()),
        };
        if let Err(e) = started {
            eprintln!("pulse: {e}");
            exit(2)
        }
    }
    let listener = tokio::net::TcpListener::bind(setup.bind).await.unwrap_or_else(|e| {
        eprintln!("pulse: cannot bind {}: {e}", setup.bind);
        exit(1)
    });
    tracing::info!("hub up on http://{}", setup.bind);
    axum::serve(listener, gate::router(hub)).await.expect("serve");
}
