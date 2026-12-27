//! `pulse --demo` as the owner runs it, in a folder with a file full of keys and programs. Only a debug build can be
//! pointed at a fake Twitch.
#![cfg(debug_assertions)]

use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command},
    thread::sleep,
    time::Duration,
};

struct Pulse(Child);

impl Drop for Pulse {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A command that leaves a file with this name in the folder that it runs in.
fn leaves(name: &str) -> String {
    let shell = if cfg!(windows) { "'cmd', '/c'" } else { "'sh', '-c'" };
    format!("[{shell}, 'echo ran> {name}']")
}

fn a_file_with_everything() -> String {
    let (voice, listen, server) = (leaves("ran-voice"), leaves("ran-mic"), leaves("ran-mic-server"));
    format!(
        "[twitch]\nchannel = 'fakechannel'\n[host]\nuser_id = 'FAKE-HOST'\n[chat]\n[reader]\n[idle]\n[events]\n\
         [claude]\napi_key = 'FAKE-KEY'\n[digest]\n[responder]\n[backstage]\n[desk]\n\
         [github]\ngithub_token = 'FAKE-TOKEN'\nrepo = 'https://github.com/fake/fake'\nbase = 'fake'\n\
         [session]\n[agents.coder]\ndescription = 'x'\n[task]\nroutine = 'trig_01'\nroutine_token = 'FAKE-ROUTINE'\n\
         [mic]\nlisten = {listen}\nserver = {server}\n\
         [cast]\nmain = 'ene'\nmedia = 'pics'\n[persona.kaz]\nname = 'Kaz'\ncharacter = 'FAKE-CHARACTER'\n\
         [persona.ene]\nname = 'Ene'\ncharacter = 'FAKE-CHARACTER'\nvoice = {{ command = {voice}, server = {voice} }}\n\
         [[pass]]\nwho = 'other'\nkey = 'FAKE-PASS'\nsay = ['other.*']\n"
    )
}

fn free() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap()
}

/// Nothing while the hub does not answer.
fn parts(at: SocketAddr) -> Option<BTreeSet<String>> {
    let mut http = TcpStream::connect(at).ok()?;
    http.write_all(format!("GET /healthz HTTP/1.1\r\nhost: {at}\r\nconnection: close\r\n\r\n").as_bytes()).ok()?;
    let mut answer = String::new();
    http.read_to_string(&mut answer).ok()?;
    let health: Value = serde_json::from_str(answer.split_once("\r\n\r\n")?.1).ok()?;
    Some(health["parts"].as_array()?.iter().map(|part| part["who"].as_str().unwrap().into()).collect())
}

fn files(home: &Path) -> BTreeSet<String> {
    fs::read_dir(home).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap()).collect()
}

struct Ran {
    parts: BTreeSet<String>,
    files: BTreeSet<String>,
    called_twitch_or_github: bool,
    window: String,
}

/// Fails when it is not `enough` within 10 seconds.
fn run(name: &str, demo: bool, enough: impl Fn(&Ran) -> bool) -> Ran {
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("demo-{name}"));
    let home = base.join("home");
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("pulse.toml"), a_file_with_everything()).unwrap();
    fs::write(home.join("phrasebook.toml"), "").unwrap();

    let outside = TcpListener::bind("127.0.0.1:0").unwrap();
    outside.set_nonblocking(true).unwrap();
    let (at, window) = (free(), base.join("window"));
    let file = File::create(&window).unwrap();
    let mut pulse = Command::new(env!("CARGO_BIN_EXE_pulse"));
    // Without `--config`, as the owner starts it.
    pulse.current_dir(&home).args(["--bind", &at.to_string()]).args(demo.then_some("--demo"));
    for service in ["PULSE_FAKE_TWITCH", "PULSE_FAKE_GITHUB"] {
        pulse.env(service, outside.local_addr().unwrap().to_string());
    }
    pulse.stdout(file.try_clone().unwrap()).stderr(file);
    let _pulse = Pulse(pulse.spawn().unwrap());

    let mut called_twitch_or_github = false;
    for _ in 0..100 {
        sleep(Duration::from_millis(100));
        called_twitch_or_github |= outside.accept().is_ok();
        let window = fs::read_to_string(&window).unwrap();
        let ran = Ran { parts: parts(at).unwrap_or_default(), files: files(&home), called_twitch_or_github, window };
        if enough(&ran) {
            return ran;
        }
    }
    panic!("not enough in {}", fs::read_to_string(&window).unwrap());
}

const PROGRAMS: [&str; 3] = ["ran-mic", "ran-mic-server", "ran-voice"];

#[test]
fn a_demo_starts_nothing_that_reaches_outside_whatever_is_in_the_file() {
    // Proves that this file starts all of it, so that the demo could be caught.
    let outside = [
        "chat-digest",
        "host-mic",
        "mic server",
        "responder",
        "session-runner",
        "task-runner",
        "twitch",
        "voice",
        "voice server",
    ];
    let whole = |ran: &Ran| {
        ran.called_twitch_or_github
            && PROGRAMS.iter().all(|file| ran.files.contains(*file))
            && outside.iter().all(|part| ran.parts.contains(*part))
    };
    let real = run("real", false, whole);
    assert!(real.files.contains("cache"));

    // A program that was started leaves its file within these 3 seconds.
    let looks = std::cell::Cell::new(0);
    let demo = run("made-up", true, |ran| {
        looks.set(looks.get() + usize::from(ran.parts.contains("demo")));
        looks.get() > 30
    });
    // Before you add a part here, make sure that it reaches nothing outside.
    let made_up = [
        "backstage",
        "cast",
        "chat-wall",
        "crowd",
        "demo",
        "desk",
        "evening",
        "flow",
        "herald",
        "hints",
        "host-gate",
        "mouth",
        "now",
        "presenter",
        "rules",
        "thanks",
        "theme",
        "vote",
        "world-keeper",
    ];
    assert_eq!(demo.parts.iter().map(String::as_str).collect::<Vec<_>>(), made_up);
    assert_eq!(demo.files.iter().map(String::as_str).collect::<Vec<_>>(), ["phrasebook.toml", "pulse.toml"]);
    assert!(!demo.called_twitch_or_github);
    assert!(demo.window.contains("DEMO") && !demo.window.to_lowercase().contains("fake"), "{}", demo.window);
}

#[test]
fn a_demo_needs_no_file_unless_one_is_named() {
    let pulse = |args: &[&str]| {
        let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("demo-alone");
        fs::create_dir_all(&home).unwrap();
        Command::new(env!("CARGO_BIN_EXE_pulse")).args(args).current_dir(&home).output().unwrap()
    };
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = taken.local_addr().unwrap().to_string();
    let why = |args: &[&str]| String::from_utf8(pulse(args).stderr).unwrap();
    assert!(why(&["--demo", "--bind", &at]).contains("cannot bind"), "it got as far as the address");
    assert!(why(&["--demo", "--config", "other.toml"]).contains("cannot read other.toml"));
    for other in ["--check", "--dev-open"] {
        assert!(why(&["--demo", other]).contains("usage"), "{other}");
    }
}
