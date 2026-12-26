mod check;
#[cfg(test)]
mod demo_tests;
#[cfg(test)]
mod design_drift;
mod keep_log;
mod start;
mod tries;
mod watch;

use pulse_agents::Kit;
use pulse_hub::{Hub, Passes, gate};
use pulse_persona::phrasebook::Phrasebook;
use pulse_settings::{
    cast::Cast,
    config::{Config, RESERVED, Shown},
    effects, look, own, prompts, system,
};
use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
    process::exit,
    time::Duration,
};

const USAGE: &str = "usage: pulse [--config FILE] [--bind ADDR] [--watch [TOPIC]] [--dev-open | --check | --demo | --try TOPIC [NAME=VALUE ...]]

  --config FILE   what to run, instead of pulse.toml
  --bind ADDR     the address of the overlay, instead of `bind` in the config
  --watch         also prints what is said on the hub, who said it and what caused it. With a topic, such as
                  --watch room.* it prints what is in those too
  --check         looks whether everything that the config names is there, and ends
  --try           says what your rules do when this is said, and ends. Nothing is said or shown. For example:
                  --try twitch.event kind=raid viewers=40
  --demo          shows the overlay with made-up viewers, votes, a raid, a job and Claude, round after round, to place it
                  in OBS. It needs no pulse.toml. If there is one, only its personas and its address count. It
                  connects to nothing, costs nothing and keeps nothing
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
    /// Only say what the rules make of this.
    tries: Option<tries::Said>,
    /// Prints what is said, and for some topics what is in it.
    watch: Option<Option<String>>,
    /// The config is that of [`Config::demo`].
    demo: bool,
    /// Connected to instead of Twitch, for tests.
    fake_twitch: Option<SocketAddr>,
}

fn setup(args: impl Iterator<Item = String>) -> Result<Setup, String> {
    let (mut path, mut bind, mut open, mut check, mut demo) = (None, None, false, false, false);
    let (mut args, mut watch, mut tries) = (args.peekable(), None, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => path = Some(args.next().ok_or(USAGE)?),
            "--bind" => bind = Some(args.next().ok_or(USAGE)?),
            "--dev-open" => open = true,
            "--check" => check = true,
            "--demo" => demo = true,
            "--watch" => watch = Some(args.next_if(|next| !next.starts_with("--"))),
            "--try" => {
                let topic = args.next().ok_or(USAGE)?;
                let values = std::iter::from_fn(|| args.next_if(|next| !next.starts_with("--")));
                tries = Some(tries::Said::read(topic, values)?);
            }
            _ => return Err(USAGE.into()),
        }
    }
    let only_looks = check || tries.is_some();
    if demo && (open || only_looks) || only_looks && watch.is_some() || tries.is_some() && (open || check) {
        return Err(USAGE.into());
    }
    let named = path.is_some();
    let path = path.unwrap_or_else(|| "pulse.toml".into());
    let home = Path::new(&path).parent().map(Path::to_path_buf).unwrap_or_default();
    // Before everything else, which looks at its values.
    if let Some(text) = beside(&home, system::FILE)? {
        system::open(&text)?;
    }
    if let Some(text) = beside(&home, prompts::FILE)? {
        prompts::open(&text)?;
    }
    // Before what names a component, an effect or a theme, because it adds to the lists of them.
    own::open(&home.join(own::FOLDER))?;
    let world = beside(&home, "world.toml")?;
    let read = || {
        let text = std::fs::read_to_string(&path).map_err(|e| {
            format!("cannot read {path}: {e}\nwrite a config, or pass --dev-open for local development")
        })?;
        Config::read(&text, world.as_deref())
            .map_err(|e| if e.starts_with("world.toml") { e } else { format!("{path}: {e}") })
    };
    // What runs without a pulse.toml. The world may still have its file.
    let bare = || world.as_deref().map_or_else(|| Ok(Config::open()), |text| Config::open().with_world(text));
    let (config, passes) = if open {
        (bare()?, Passes::open().reserving(&RESERVED))
    } else if demo {
        // It works without a file, but not without the one that was asked for.
        let owners = if named || Path::new(&path).exists() { read()? } else { bare()? };
        (Config::demo(owners), Passes::default().reserving(&RESERVED))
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
    Ok(Setup { bind, passes, config, home, open, check, tries, watch, demo, fake_twitch: fake("PULSE_FAKE_TWITCH") })
}

/// What the demo shows and a stream would not, so that nobody places an empty source.
fn only_here(all: &[Shown], stream: &[Shown]) -> Option<String> {
    let missing = |one: &&Shown| !stream.iter().any(|other| other.name == one.name);
    let off: Vec<_> = all.iter().filter(missing).map(|one| one.name.as_str()).collect();
    (!off.is_empty()).then(|| {
        format!(
            "Off in world.toml: {}.\n  Here you can still place each with ?area= and its name. On a stream it is empty until \
             you turn on its table, such as [components.{}].",
            off.join(", "),
            off[0]
        )
    })
}

/// A file of the owner beside the config, if there is one.
fn beside(home: &Path, file: &str) -> Result<Option<String>, String> {
    let path = home.join(file);
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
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
    let longest = Duration::from_secs(system::get().claude.request_seconds);
    // No retries, so that one request is never billed twice.
    let client = anthropic::Client::builder().api_key(key).max_retries(0).timeout(longest).build()?;
    Ok(Some(client))
}

/// What the host can give to a job.
fn kit(setup: &Setup) -> Kit {
    let config = &setup.config;
    Kit::new(config.agents.clone(), config.context.clone(), &config.secrets(), &setup.home)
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
    if let Some(said) = &setup.tries {
        tries::tell(&setup, said).iter().for_each(|line| println!("{line}"));
        return;
    }
    // An open hub has no `media`, so there they are not drawn.
    let lost = if setup.open { vec![] } else { check::pictures(&setup) };
    if let Some((what, why)) = lost.into_iter().find_map(|(what, is)| Some((what, is.err()?))) {
        eprintln!("pulse: {what}: {why}");
        exit(2)
    }
    if setup.open {
        eprintln!("\n  *** OPEN DEV MODE: any local program can read and write the bus ***\n");
    }
    if setup.demo {
        eprintln!("\n  DEMO: the viewers, the job and Claude are made up. It connects to nothing and costs nothing.\n");
        if let Some(off) = only_here(&setup.config.world.placeable(), &setup.config.world.shown()) {
            eprintln!("  {off}\n");
        }
    }
    let hub = Hub::with_limits(std::mem::take(&mut setup.passes), system::get().limits());
    hub.allow_origins(setup.config.origins.clone());
    let own = setup.home.join(own::FOLDER);
    if own.is_dir() {
        hub.serve_own(own);
    }
    hub.picture(&effects::drawn(&setup.config.effects()));
    let world = &setup.config.world;
    hub.show(&if setup.demo { world.placeable() } else { world.shown() });
    if let Ok(Some(cast)) = setup.config.cast() {
        hub.dress(&look::looks(&cast));
    }
    let listener = tokio::net::TcpListener::bind(setup.bind).await.unwrap_or_else(|e| {
        eprintln!("pulse: cannot bind {}: {e}", setup.bind);
        exit(1)
    });
    // After the bind, so that a second hub that cannot start leaves the log of the first alone, and starts nothing.
    let logs = setup.home.join("cache");
    keep_log::start((!setup.open && !setup.demo).then_some(logs.as_path()));
    if let Some(topics) = setup.watch.take() {
        watch::watch(hub.clone(), topics);
    }
    // Read once and kept for as long as the hub runs, so every node can be made from it again.
    let setup: &'static Setup = Box::leak(Box::new(setup));
    if let Err(e) = start::start(&hub, setup).await {
        eprintln!("pulse: {e}");
        exit(2)
    }
    // They can call from now on, and are answered as soon as the hub serves.
    let at = listener.local_addr().unwrap_or(setup.bind);
    if let Err(e) = pulse_hub::host::programs(&hub, at, &setup.home) {
        eprintln!("pulse: {e}");
        exit(2)
    }
    tracing::info!("hub up on http://{}", setup.bind);
    axum::serve(listener, gate::router(hub)).await.expect("serve");
}
