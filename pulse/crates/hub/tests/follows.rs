//! The hub as the owner runs it, against a fake Twitch: from the login in its window to the caption.
//! Only a debug build can be pointed at a fake.
#![cfg(debug_assertions)]

#[path = "../../twitch/tests/fake/mod.rs"]
mod fake;

use fake::{CHANNEL, CLIENT_ID, Fake, TOKEN};
use pulse_link::{Join, Link};
use pulse_wire::Down;
use std::{
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

struct Pulse(Child);

impl Drop for Pulse {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

async fn until(what: &str, holds: impl Fn() -> bool) {
    for _ in 0..400 {
        if holds() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("never {what}");
}

/// The next caption that is not empty.
async fn caption(ears: &mut Link) -> String {
    let shown = async {
        loop {
            let Some(Down::Signal(signal)) = ears.recv().await.unwrap() else { continue };
            if signal.body["kind"] == "caption"
                && let Some(text) = signal.body["props"]["text"].as_str()
            {
                return text.to_string();
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(20), shown).await.expect("no caption")
}

#[tokio::test]
async fn follows_and_raids_become_captions_and_no_token_is_ever_shown() {
    let fake = Fake::start().await;
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("hub-follows");
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let config = format!(
        "[twitch]\nchannel = '{CHANNEL}'\nclient_id = '{CLIENT_ID}'\n[cast]\nmain = 'ene'\n\
         [persona.ene]\nname = 'Ene'\ncharacter = 'a tease'\n\
         [persona.kaz]\nname = 'Kaz'\ncharacter = 'a robot'\nlanguages = ['Spanish']\n\
         [events]\n[events.raid]\nwho = ['kaz']\nleast = 5\n\
         [[pass]]\nwho = 'ears'\nkey = 'e'\nhear = ['stage.**']\n"
    );
    std::fs::write(home.join("pulse.toml"), config).unwrap();
    std::fs::write(
        home.join("phrasebook.toml"),
        "line = [{ event = 'follow', text = 'Hi {name}.' }, { event = 'follows', text = 'Hi, all {count}.' },\n\
         { event = 'raid', text = 'Ene: {name}, {count}.', who = ['ene'] },\n\
         { event = 'raid', text = 'Hola, {name} y {count}.', language = 'Spanish' }]",
    )
    .unwrap();
    let bind = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    let pulse = |more: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_pulse"));
        command.args(["--config", home.join("pulse.toml").to_str().unwrap(), "--bind", &bind]).args(more);
        command.env("PULSE_FAKE_TWITCH", fake.addr.to_string());
        command
    };
    let checked = |more: &str| {
        let said = pulse(&["--check"]).output().unwrap();
        let said = String::from_utf8_lossy(&said.stdout).into_owned();
        assert!(said.lines().any(|l| l.contains("[twitch] login") && l.contains(more)), "{said}");
    };
    checked("nobody has logged in yet");

    let window = home.join("window.txt");
    let out = std::fs::File::create(&window).unwrap();
    let hub = Pulse(pulse(&[]).stdout(out.try_clone().unwrap()).stderr(Stdio::from(out)).spawn().unwrap());
    let read = |file: &Path| std::fs::read_to_string(file).unwrap_or_default();
    until("shows the code", || read(&window).contains("device-code=ABCDEFGH")).await;
    fake.approve(CHANNEL);
    until("hears of follows", || fake.told() == 1).await;

    let join = Join { who: "ears".into(), key: Some("e".into()), hear: vec!["stage.**".into()], ..Default::default() };
    let mut ears = Link::join(&format!("ws://{bind}/ws"), join).await.unwrap();
    assert!(matches!(ears.recv().await.unwrap(), Some(Down::Ready { .. })));
    fake.follow("1", "Ana");
    assert_eq!(caption(&mut ears).await, "Hi Ana.");
    for n in 0..500 {
        fake.follow(&format!("b{n}"), &format!("Bot{n}"));
    }
    assert_eq!(caption(&mut ears).await, "Hi, all 500.");

    fake.expire();
    fake.close();
    until("renews the login", || fake.asked() == (1, 1) && fake.told() == 1).await;
    fake.follow("2", "Bo");
    assert_eq!(caption(&mut ears).await, "Hi Bo.");
    fake.raid("r1", "Few", 4);
    fake.raid("r2", "Many", 5);
    assert_eq!(caption(&mut ears).await, "Hola, Many y 5.", "by the one who does raids, without the small one");
    drop(hub);
    checked("ok ");

    let log = read(&home.join("cache").join("pulse.log"));
    assert!(log.contains("hears of new followers") && !log.contains("ABCDEFGH"), "{log}");
    assert!(!log.contains(TOKEN) && !read(&window).contains(TOKEN), "{log}");
    assert!(read(&home.join("cache").join("twitch-login.json")).contains(TOKEN), "it is kept there and only there");
}
