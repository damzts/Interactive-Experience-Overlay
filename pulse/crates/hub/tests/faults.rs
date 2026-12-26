//! Misbehaving sockets and nodes: the hub lets go of them and keeps serving everyone else. A
//! node of its own is started again.

use futures_util::{SinkExt, StreamExt};
use pulse_core::Limits;
use pulse_hub::{
    Hub, Passes, gate,
    host::{host, keep_program},
};
use pulse_link::{
    Error, Grant, Node, Out,
    program::{Answers, keep},
};
use pulse_persona::{VoiceNode, host_mic::HostMic, voice::Synth};
use pulse_settings::config::Config;
use pulse_wire::{Signal, cue, persona};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

const JOIN: &str = r#"{"t":"join","v":1,"who":"node","key":"k"}"#;

async fn serve(limits: Limits) -> String {
    let config = Config::parse("pass = [{ who = 'node', key = 'k', say = ['**'] }]").unwrap();
    let hub = Hub::with_limits(config.passes(), limits);
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/ws", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, gate::router(hub)).await.unwrap() });
    url
}

async fn open(url: &str) -> Socket {
    connect_async(url).await.unwrap().0
}

/// The next text frame, or `None` once the hub has dropped the connection.
async fn next(ws: &mut Socket) -> Option<String> {
    loop {
        match timeout(Duration::from_secs(3), ws.next()).await.expect("hub kept the socket open")? {
            Ok(Message::Text(t)) => return Some(t.as_str().into()),
            Ok(Message::Close(_)) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

#[tokio::test]
async fn a_connection_that_never_joins_is_dropped() {
    let url = serve(Limits { join_ms: 50, ..Limits::default() }).await;
    let mut ws = open(&url).await;
    assert_eq!(next(&mut ws).await, None);
}

#[tokio::test]
async fn a_peer_that_stops_answering_frees_its_name() {
    let url = serve(Limits { ping_ms: 20, idle_ms: 100, ..Limits::default() }).await;
    let mut dead = open(&url).await;
    dead.send(Message::text(JOIN)).await.unwrap();
    assert!(next(&mut dead).await.unwrap().contains("ready"));
    // Not reading means pings go unanswered.
    tokio::time::sleep(Duration::from_millis(400)).await;
    let mut again = open(&url).await;
    again.send(Message::text(JOIN)).await.unwrap();
    assert!(next(&mut again).await.unwrap().contains("ready"));
}

#[tokio::test]
async fn a_quiet_but_healthy_peer_is_kept() {
    let url = serve(Limits { ping_ms: 20, idle_ms: 100, ..Limits::default() }).await;
    let mut ws = open(&url).await;
    ws.send(Message::text(JOIN)).await.unwrap();
    assert!(next(&mut ws).await.unwrap().contains("ready"));
    // Reading answers pings; after four idle periods it is still there.
    assert!(timeout(Duration::from_millis(400), ws.next_text()).await.is_err());
}

trait NextText {
    async fn next_text(&mut self);
}

impl NextText for Socket {
    async fn next_text(&mut self) {
        while let Some(Ok(m)) = self.next().await {
            if m.is_text() || m.is_close() {
                return;
            }
        }
    }
}

#[tokio::test]
async fn an_oversize_message_is_cut_off() {
    let url = serve(Limits::default()).await;
    let mut ws = open(&url).await;
    ws.send(Message::text(JOIN)).await.unwrap();
    assert!(next(&mut ws).await.unwrap().contains("ready"));
    let _ = ws.send(Message::text("x".repeat(200 * 1024))).await;
    assert_eq!(next(&mut ws).await, None);
}

/// Whether an upgrade with these headers is accepted.
async fn upgrades(url: &str, origin: Option<&str>, host: Option<&str>) -> bool {
    let mut request = url.into_client_request().unwrap();
    if let Some(origin) = origin {
        request.headers_mut().insert("origin", origin.parse().unwrap());
    }
    if let Some(host) = host {
        request.headers_mut().insert("host", host.parse().unwrap());
    }
    connect_async(request).await.is_ok()
}

#[tokio::test]
async fn only_the_hubs_own_pages_may_open_a_socket_from_a_browser() {
    let url = serve(Limits::default()).await;
    let port = url.split(':').nth(2).unwrap().trim_end_matches("/ws");
    let own = format!("http://127.0.0.1:{port}");
    assert!(upgrades(&url, None, None).await, "native nodes send no Origin");
    assert!(upgrades(&url, Some(&own), None).await);
    let local = format!("localhost:{port}");
    assert!(upgrades(&url, Some(&format!("http://{local}")), Some(&local)).await);
    for other in ["https://evil.example", "null", "http://127.0.0.1:1"] {
        assert!(!upgrades(&url, Some(other), None).await, "{other}");
    }
    // DNS rebinding: a foreign name that resolves here agrees with itself.
    assert!(!upgrades(&url, Some("http://evil.example"), Some("evil.example")).await);
}

/// What `/healthz` answers to a request for `host`, headers included.
async fn healthz(url: &str, host: &str) -> String {
    let mut http = TcpStream::connect(url.trim_start_matches("ws://").trim_end_matches("/ws")).await.unwrap();
    let request = format!("GET /healthz HTTP/1.1\r\nhost: {host}\r\nconnection: close\r\n\r\n");
    http.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    http.read_to_string(&mut response).await.unwrap();
    response
}

#[tokio::test]
async fn health_lists_who_is_connected_and_what_went_wrong() {
    let url = serve(Limits::default()).await;
    let mut ws = open(&url).await;
    ws.send(Message::text(JOIN)).await.unwrap();
    assert!(next(&mut ws).await.unwrap().contains("ready"));
    let healthy = healthz(&url, "localhost").await;
    assert!(healthy.contains(r#""nodes":[{"who":"node","queued":0}]"#), "{healthy}");
    assert!(healthy.contains(r#""parts":[{"who":"node","down":null,"stops":0,"refused":0}]"#), "{healthy}");

    ws.send(Message::text(r#"{"t":"say","topic":"stage.put","body":{}}"#)).await.unwrap();
    assert!(next(&mut ws).await.unwrap().contains("nope"));
    ws.send(Message::text(r#"{"t":"say","topic":"part.status","body":{"down":"no mic"}}"#)).await.unwrap();
    let expect = |part: &'static str| {
        let url = url.clone();
        async move {
            for _ in 0..100 {
                if healthz(&url, "127.0.0.1").await.contains(part) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            panic!("{part} is not in {}", healthz(&url, "127.0.0.1").await);
        }
    };
    expect(r#"{"who":"node","down":"no mic","stops":1,"refused":1}"#).await;
    ws.send(Message::text(r#"{"t":"say","topic":"part.status","body":{"down":null}}"#)).await.unwrap();
    expect(r#"{"who":"node","down":null,"stops":1,"refused":1}"#).await;
    drop(ws);
    expect(r#"{"who":"node","down":"it left","stops":2,"refused":1}"#).await;

    let foreign = healthz(&url, "evil.example").await;
    assert!(foreign.starts_with("HTTP/1.1 403") && !foreign.contains("node"), "{foreign}");
}

/// A node that does as it is told: it draws, breaks, or is slow.
struct Puppet {
    alive: Arc<AtomicUsize>,
}

impl Puppet {
    fn start(alive: &Arc<AtomicUsize>) -> Self {
        assert_eq!(alive.fetch_add(1, SeqCst), 0, "the one before it is gone");
        Self { alive: alive.clone() }
    }
}

impl Drop for Puppet {
    fn drop(&mut self) {
        // As if a program of its own took a moment to end.
        std::thread::sleep(Duration::from_millis(100));
        self.alive.fetch_sub(1, SeqCst);
    }
}

impl Node for Puppet {
    const WHO: &str = "puppet";
    const MAY: Grant = Grant { say: &["stage.put"], hear: &["do.*"], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        match sig.topic.as_str() {
            "do.draw" => out.say("stage.put", json!({"id": sig.body, "kind": "text"})),
            "do.sleep" => std::thread::sleep(Duration::from_millis(200)),
            "do.panic" => panic!("told to"),
            _ => {}
        }
    }
}

fn quick() -> Limits {
    Limits { queue: 8, restart_ms: 20, restart_max_ms: 80, ..Limits::default() }
}

fn tell(hub: &Hub, what: &str, body: Value) {
    hub.say("test", what, body, None).unwrap();
}

/// Why a part does not work, and how often it stopped.
fn part(hub: &Hub, who: &str) -> (Option<String>, u64) {
    hub.bus().health().parts.into_iter().find(|p| p.who == who).map(|p| (p.down, p.stops)).unwrap_or_default()
}

/// Waits until this holds.
async fn until(what: &str, holds: impl Fn() -> bool) {
    let start = Instant::now();
    while !holds() {
        assert!(start.elapsed() < Duration::from_secs(5), "never: {what}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

fn cleared(hub: &Hub, id: &str) -> bool {
    hub.bus().recent().any(|s| s.topic == "stage.clear" && s.from == "puppet" && s.body == json!({"ids": [id]}))
}

fn seated(hub: &Hub) -> bool {
    hub.bus().health().nodes.iter().any(|n| n.who == "puppet")
}

/// Tells the puppet to draw until it does, because it hears nothing while it is away.
async fn draws(hub: &Hub, id: &str) {
    let drawn = || hub.bus().recent().any(|s| s.topic == "stage.put" && s.body["id"] == id);
    let start = Instant::now();
    while !drawn() {
        assert!(start.elapsed() < Duration::from_secs(5), "never drew {id}");
        tell(hub, "do.draw", json!(id));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_node_that_panics_comes_back_to_a_clean_stage() {
    let hub = Hub::with_limits(Passes::default(), quick());
    let alive = Arc::new(AtomicUsize::new(0));
    host(hub.clone(), move || Ok(Puppet::start(&alive))).await.unwrap();
    for round in ["one", "two", "three"] {
        draws(&hub, round).await;
        tell(&hub, "do.panic", Value::Null);
        until("its props are gone", || cleared(&hub, round)).await;
        until("it is back", || seated(&hub)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_node_that_lags_comes_back() {
    let hub = Hub::with_limits(Passes::default(), quick());
    let (alive, starts) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let started = starts.clone();
    let make = move || {
        started.fetch_add(1, SeqCst);
        Ok(Puppet::start(&alive))
    };
    host(hub.clone(), make).await.unwrap();
    tell(&hub, "do.sleep", Value::Null);
    // More than its link and its queue hold together.
    (0..200).for_each(|_| tell(&hub, "do.nothing", Value::Null));
    until("another one", || starts.load(SeqCst) == 2 && seated(&hub)).await;
    draws(&hub, "after").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_node_that_keeps_failing_is_tried_less_often_and_never_given_up() {
    let hub = Hub::with_limits(Passes::default(), quick());
    let (alive, starts) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let started = starts.clone();
    let make = move || match started.fetch_add(1, SeqCst) {
        0 | 6.. => Ok(Puppet::start(&alive)),
        n if n % 2 == 0 => panic!("no luck"),
        _ => Err(Error::from("no luck")),
    };
    host(hub.clone(), make).await.unwrap();
    // Long enough to count as well, which must not make every later wait a short one.
    tokio::time::sleep(Duration::from_millis(100)).await;
    let broke = Instant::now();
    tell(&hub, "do.panic", Value::Null);
    until("the host can see why", || part(&hub, "puppet") == (Some("no luck".into()), 1)).await;
    until("the start that works", || starts.load(SeqCst) == 7).await;
    // 20, 40, and then 80 each time.
    assert!(broke.elapsed() >= Duration::from_millis(380), "{:?}", broke.elapsed());
    draws(&hub, "after").await;
    assert_eq!(part(&hub, "puppet"), (None, 1), "it was one stop");
}

#[tokio::test]
async fn the_first_start_fails_loudly() {
    let hub = Hub::new(Passes::default());
    let why = host(hub.clone(), || Err::<Puppet, _>("no such file".into())).await.unwrap_err();
    assert_eq!(why.to_string(), "no such file");
    let start = || Ok(Puppet::start(&Arc::default()));
    host(hub.clone(), start).await.unwrap();
    assert!(host(hub, start).await.unwrap_err().to_string().contains("puppet"), "a name is taken once");
}

/// A command line of the system's shell.
fn shell(line: &str) -> Vec<String> {
    let shell = if cfg!(windows) { ["cmd", "/c"] } else { ["sh", "-c"] };
    shell.into_iter().chain([line]).map(String::from).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_recorder_that_ends_is_started_again() {
    let hub = Hub::with_limits(Passes::default(), quick());
    let home = std::env::temp_dir();
    // It records one thing and ends, as if the mic was unplugged. The transcriber prints the name.
    let make = move || Ok(HostMic::start(&shell("echo hello"), &shell("echo {wav}"), &home, Arc::default())?);
    host(hub.clone(), make).await.unwrap();
    let heard = || hub.bus().recent().filter(|s| s.topic == "host.heard" && s.body["text"] == "hello").count();
    until("a third recorder", || heard() >= 3).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_listener_prints_the_words_itself() {
    let hub = Hub::with_limits(Passes::default(), quick());
    let home = std::env::temp_dir();
    let line = if cfg!(windows) {
        "echo part hel& echo nonsense& echo held hello"
    } else {
        "echo part hel; echo nonsense; echo held hello"
    };
    host(hub.clone(), move || Ok(HostMic::listen(&shell(line), &home, Arc::default())?)).await.unwrap();
    let said = |topic: &str, text: &str| hub.bus().recent().any(|s| s.topic == topic && s.body["text"] == text);
    until("the words", || said("host.heard", "hello") && said("host.hearing", "hel")).await;
    assert!(hub.bus().recent().any(|s| s.topic == "host.heard" && s.body["held"] == true));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_ends_is_started_again() {
    let home = std::env::temp_dir().join(format!("pulse-server-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let server = shell("echo up>> starts");
    let (folder, log) = (home.clone(), home.join("starts"));
    let hub = Hub::with_limits(Passes::default(), quick());
    keep_program(hub.clone(), "server", Arc::default(), move || keep(&server, &folder)).unwrap();
    until("a third start", || std::fs::read_to_string(&log).is_ok_and(|s| s.lines().count() >= 3)).await;
    assert!(part(&hub, "server").1 >= 2);
    assert!(
        keep_program(hub, "none", Arc::default(), || keep(&["no-such-program".into()], &std::env::temp_dir())).is_err()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mic_server_that_runs_but_gives_no_answer_is_replaced_and_silence_is_an_answer() {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mic-hangs");
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).unwrap();
    let print = |lines: &str| fs::write(home.join("lines"), lines).unwrap();
    print("");
    let starts = || fs::read_to_string(home.join("starts")).unwrap_or_default().lines().count();
    let hub = Hub::with_limits(Passes::default(), quick());
    let answers = Arc::<Answers>::default();
    // It reads its input until that closes, as the real one does.
    let server = shell(if cfg!(windows) { "echo up>> starts& sort" } else { "echo up>> starts; cat" });
    let folder = home.clone();
    keep_program(hub.clone(), "mic server", answers.clone(), move || keep(&server, &folder)).unwrap();
    // Past the time in which it may still load.
    until("the server is up", || starts() == 1).await;
    tokio::time::sleep(LOOKED).await;

    // Prints the lines there are and ends, and is started again.
    let listener = shell(if cfg!(windows) { "type lines" } else { "cat lines" });
    let hears = |lines: &str| {
        print(lines);
        let (listener, home, answers) = (listener.clone(), home.clone(), answers.clone());
        let node = HostMic::listen(&listener, &home, answers).unwrap();
        async move {
            tokio::time::sleep(LOOKED).await;
            drop(node);
        }
    };
    hears("missed part\nmissed said\npart \nmissed part\nmissed held\n").await;
    assert_eq!((starts(), part(&hub, "mic server")), (1, (None, 0)), "silence in between is an answer");
    hears("end\ndrop\nnonsense\n").await;
    assert_eq!(starts(), 1, "nobody was asked for these");
    hears("missed said\n").await;
    until("another server", || starts() == 2).await;
    until("the host can see that it works", || part(&hub, "mic server") == (None, 1)).await;
}

/// Long enough that the keeper of a program has looked at it.
const LOOKED: Duration = Duration::from_millis(600);

/// Ene's voice, with a server that answers for as long as there is a file `up`. One that `works` makes it when it starts.
struct Voiced {
    hub: Arc<Hub>,
    home: PathBuf,
    lines: u32,
}

impl Voiced {
    async fn start(test: &str, works: bool, limits: Limits) -> Self {
        let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        // 1000 bytes a second, and 10 of them.
        let mut wav = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        for word in [16u32, 0x0001_0001, 500, 1_000, 0x0010_0002] {
            wav.extend(word.to_le_bytes());
        }
        wav.extend(b"data\x0a\0\0\0");
        wav.extend([0; 10]);
        fs::write(home.join("clip.wav"), wav).unwrap();

        let command = if cfg!(windows) { "cmd /c .\\say.cmd {out}" } else { "sh say.sh {out}" };
        let up = if works { "echo x> up" } else { "echo" };
        // It reads its input until that closes, as the real one does.
        let server = if cfg!(windows) {
            shell(&format!("{up}& echo up>> starts& sort"))
        } else {
            shell(&format!("{up}; echo up>> starts; cat"))
        };
        let synth = Synth {
            command: command.split(' ').map(String::from).collect(),
            server,
            volume: 1.0,
            answers: Arc::default(),
            cache: home.join("clips"),
            home: home.clone(),
        };
        let hub = Hub::with_limits(Passes::default(), limits);
        let (server, folder) = (synth.server.clone(), home.clone());
        keep_program(hub.clone(), "voice server", synth.answers.clone(), move || keep(&server, &folder)).unwrap();
        let voices = HashMap::from([("ene".to_string(), synth)]);
        host(hub.clone(), move || Ok(VoiceNode::new("ene", voices.clone()))).await.unwrap();
        let voiced = Self { hub, home, lines: 0 };
        until("the server is up", || voiced.starts() == 1).await;
        voiced
    }

    fn starts(&self) -> usize {
        fs::read_to_string(self.home.join("starts")).unwrap_or_default().lines().count()
    }

    /// The server runs on, and gives nothing any more.
    fn hang(&self) {
        fs::remove_file(self.home.join("up")).unwrap();
    }

    /// Lets the server answer again without a new start.
    fn recover(&self) {
        fs::write(self.home.join("up"), "x").unwrap();
    }

    /// Says a line that ends before its program does, because the mouth does not wait for it.
    fn say(&mut self, outcome: &str) -> String {
        self.lines += 1;
        self.say_again(self.lines, outcome)
    }

    /// Says the text of a line `n`, which has a clip in the cache if it was heard before.
    fn say_again(&mut self, n: u32, outcome: &str) -> String {
        // Without a server it fails with the number of the line, so that each failure can be told from the last.
        let (script, text) = if cfg!(windows) {
            (
                "say.cmd",
                format!(
                    "@sort > nul\r\n@if not exist up (echo x> tried-{0}& exit {0})\r\n@copy clip.wav %1 > nul\r\n",
                    self.lines
                ),
            )
        } else {
            (
                "say.sh",
                format!(
                    "cat > /dev/null\n[ -e up ] || {{ echo x > tried-{0}; exit {0}; }}\ncp clip.wav \"$1\"\n",
                    self.lines
                ),
            )
        };
        fs::write(self.home.join(script), text).unwrap();
        let id = format!("line-{}", self.hub.bus().health().n);
        let text = format!("text {n}");
        let speak =
            json!({"persona": "ene", "line_id": id, "text": text, "kind": "reply", "mood": "neutral", "est_ms": 1});
        tell(&self.hub, persona::SPEAK, speak);
        if !outcome.is_empty() {
            tell(&self.hub, persona::DONE, json!({"persona": "ene", "line_id": id, "outcome": outcome}));
        }
        id
    }

    /// Says a line and waits until it is known that it has no clip.
    async fn silent(&mut self) {
        self.say("spoken");
        let code = format!(": {}", self.lines);
        until("a line without a clip", || part(&self.hub, "voice").0.is_some_and(|why| why.ends_with(&code))).await;
    }

    /// Says a line and waits for its clip.
    async fn heard(&mut self) {
        let id = self.say("");
        self.cued(id).await;
    }

    async fn cued(&self, id: String) {
        until("a clip", || self.hub.bus().recent().any(|s| s.topic == cue::AUDIO && s.body["line_id"] == id)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_voice_server_that_runs_but_gives_no_clip_is_replaced_after_the_third_line() {
    let mut ene = Voiced::start("voice-hangs", true, quick()).await;
    ene.heard().await;
    // Past the time in which it may still load.
    tokio::time::sleep(LOOKED).await;
    ene.hang();
    ene.silent().await;
    ene.silent().await;
    tokio::time::sleep(LOOKED).await;
    assert_eq!((ene.starts(), part(&ene.hub, "voice server")), (1, (None, 0)), "two lines are not enough");
    ene.silent().await;
    until("another server", || ene.starts() == 2).await;
    ene.heard().await;
    until("the host can see that it works", || part(&ene.hub, "voice server") == (None, 1)).await;
    assert_eq!(part(&ene.hub, "voice").0, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_clip_from_the_cache_says_nothing_about_the_server() {
    let mut ene = Voiced::start("voice-cached", true, quick()).await;
    ene.heard().await;
    let cached = ene.lines;
    tokio::time::sleep(LOOKED).await;
    ene.hang();
    ene.silent().await;
    ene.silent().await;
    let id = ene.say_again(cached, "");
    ene.cued(id).await;
    assert_eq!(ene.starts(), 1);
    ene.silent().await;
    until("another server", || ene.starts() == 2).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_clip_in_between_and_a_line_that_was_cut_do_not_count_as_a_hang() {
    let mut ene = Voiced::start("voice-stumbles", true, quick()).await;
    tokio::time::sleep(LOOKED).await;
    for _ in 0..2 {
        ene.hang();
        ene.silent().await;
        ene.say("dropped");
        let tried = ene.home.join(format!("tried-{}", ene.lines));
        until("the cut line fails too", || tried.exists()).await;
        ene.silent().await;
        tokio::time::sleep(LOOKED).await;
        ene.recover();
        ene.heard().await;
    }
    assert_eq!((ene.starts(), part(&ene.hub, "voice server")), (1, (None, 0)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_voice_server_that_may_still_load_is_left_alone() {
    let mut ene = Voiced::start("voice-loads", false, Limits { restart_max_ms: 600_000, ..quick() }).await;
    for _ in 0..4 {
        ene.silent().await;
    }
    tokio::time::sleep(LOOKED).await;
    assert_eq!((ene.starts(), part(&ene.hub, "voice server")), (1, (None, 0)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_voice_that_never_works_is_started_less_and_less_often() {
    let limits = Limits { restart_ms: 100, restart_max_ms: 400, ..quick() };
    let began = Instant::now();
    let mut ene = Voiced::start("voice-broken", false, limits).await;
    while ene.starts() < 4 {
        assert!(began.elapsed() < Duration::from_secs(60), "it is never given up");
        ene.silent().await;
    }
    // It may load for 400, 800 and 1600, and the waits are 100, 200 and 400.
    assert!(began.elapsed() >= Duration::from_millis(3_500), "{:?}", began.elapsed());
}
