//! The login, its renewal and the socket for follows, against a fake Twitch.

mod fake;

use fake::{CHANNEL, CLIENT_ID, Fake, TOKEN};
use pulse_hub::{Hub, gate};
use pulse_link::{Join, Link};
use pulse_twitch::{Config, Timing, follows, run};
use pulse_wire::Down;
use serde_json::Value;
use std::{path::PathBuf, sync::Arc, time::Duration};
use tokio::{net::TcpListener, task::JoinHandle, time::timeout};

const EARS: &str = "pass = [{ who = 'ears', key = 'e', hear = ['twitch.**'] }]";

struct Stream {
    fake: Fake,
    hub: Arc<Hub>,
    url: String,
    ears: Link,
    file: PathBuf,
    reader: JoinHandle<()>,
}

fn timing() -> Timing {
    let ms = Duration::from_millis;
    Timing { retry: ms(20), max: ms(100), answer: ms(500), check: ms(300), ..Timing::default() }
}

fn read(fake: &Fake, url: &str, file: &std::path::Path) -> JoinHandle<()> {
    let at = fake.addr;
    let urls = follows::Urls {
        id: format!("http://{at}/oauth2"),
        api: format!("http://{at}/helix"),
        events: format!("ws://{at}/ws"),
    };
    tokio::spawn(run(Config {
        hub_url: url.into(),
        hub_key: Some("t".into()),
        channel: "Chan".into(),
        irc_url: format!("ws://{at}/irc"),
        follows: Some(follows::Config { client_id: CLIENT_ID.into(), login: file.into(), urls }),
        timing: timing(),
    }))
}

/// A hub and a reader, with a login if `kept` has one.
async fn stream(name: &str, kept: Option<&str>) -> Stream {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("follows-{name}"));
    let _ = std::fs::remove_dir_all(&home);
    let file = home.join("cache").join("twitch-login.json");
    if let Some(kept) = kept {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, kept).unwrap();
    }
    let hub = Hub::new(pulse_core::config::Config::parse(EARS).unwrap().passes());
    hub.bus().admit(pulse_twitch::pass("t")).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/ws", listener.local_addr().unwrap());
    let app = gate::router(hub.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let join = Join { who: "ears".into(), key: Some("e".into()), hear: vec!["twitch.**".into()], ..Default::default() };
    let mut ears = Link::join(&url, join).await.unwrap();
    assert!(matches!(ears.recv().await.unwrap(), Some(Down::Ready { .. })));
    let fake = Fake::start().await;
    let reader = read(&fake, &url, &file);
    Stream { fake, hub, url, ears, file, reader }
}

impl Stream {
    fn down(&self) -> Option<String> {
        self.hub.bus().health().parts.into_iter().find(|part| part.who == "twitch")?.down
    }

    async fn until(&self, what: &str, holds: impl Fn(&Self) -> bool) {
        for _ in 0..400 {
            if holds(self) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("never {what}: {:?}, {:?}", self.down(), self.fake.asked());
    }

    async fn works(&self) {
        self.until("works", |s| s.down().is_none() && s.fake.told() == 1).await;
    }

    async fn logged_in(name: &str) -> Self {
        let stream = stream(name, None).await;
        stream.until("asks", |s| s.fake.asked().0 == 1).await;
        stream.fake.approve(CHANNEL);
        stream.works().await;
        stream
    }

    async fn event(&mut self) -> Value {
        let frame = timeout(Duration::from_secs(8), self.ears.recv()).await.expect("no event").unwrap();
        let Some(Down::Signal(signal)) = frame else { panic!("expected a signal, got {frame:?}") };
        Value::clone(&signal.body)
    }

    async fn follower(&mut self) -> String {
        let event = self.event().await;
        assert_eq!((&event["kind"], &event["room"]), (&"follow".into(), &CHANNEL.into()), "{event}");
        event["who"]["display"].as_str().unwrap().into()
    }

    fn kept(&self) -> Value {
        serde_json::from_slice(&std::fs::read(&self.file).unwrap()).unwrap()
    }
}

#[tokio::test]
async fn the_owner_logs_in_once_and_a_restart_needs_no_login() {
    let mut stream = stream("login", None).await;
    stream.until("asks", |s| s.fake.asked().0 == 1).await;
    stream.until("says so", |s| s.down().is_some_and(|why| why.contains("nobody has logged in"))).await;
    assert!(!stream.down().unwrap().contains("ABCDEFGH"), "the code is only in the window");
    stream.fake.approve(CHANNEL);
    stream.works().await;
    stream.fake.follow("1", "Ana");
    assert_eq!(stream.follower().await, "Ana");

    stream.reader.abort();
    stream.until("gone", |s| s.fake.told() == 0).await;
    stream.reader = read(&stream.fake, &stream.url, &stream.file);
    stream.works().await;
    stream.fake.follow("2", "Bo");
    assert_eq!(stream.follower().await, "Bo");
    assert_eq!(stream.fake.asked().0, 1);
}

#[tokio::test]
async fn an_expired_login_renews_itself_and_the_next_one_is_kept() {
    let mut stream = Stream::logged_in("renewal").await;
    for renewals in 1..=3 {
        let before = stream.kept();
        stream.fake.expire();
        stream.until("renews", |s| s.fake.asked() == (1, renewals) && s.kept()["renewing"] == false).await;
        assert_ne!(stream.kept()["refresh_token"], before["refresh_token"]);
    }
    assert_eq!(stream.fake.told(), 1);
    stream.fake.follow("1", "Ana");
    assert_eq!(stream.follower().await, "Ana", "the connection went on");
}

#[tokio::test]
async fn a_login_that_no_longer_holds_is_said_and_asked_for_again() {
    // As the file is when the hub dies after Twitch took the refresh token.
    let cut_off = format!(
        r#"{{"client_id":"{CLIENT_ID}","access_token":"{TOKEN}-old","refresh_token":"{TOKEN}-used","renewing":true}}"#
    );
    let stream = stream("cut-off", Some(&cut_off)).await;
    let says = |s: &Stream, what: &str| s.down().is_some_and(|why| why.contains(what) && why.contains("To log in"));
    stream.until("asks again", |s| s.fake.asked().0 == 1 && says(s, "cut off")).await;
    stream.fake.approve(CHANNEL);
    stream.works().await;

    stream.fake.withdraw();
    stream.until("asks after it was withdrawn", |s| s.fake.asked().0 == 2).await;
    assert!(!stream.file.exists());
    stream.until("says so", |s| says(s, "withdrawn")).await;
}

#[tokio::test]
async fn a_file_that_is_damaged_or_of_another_app_is_no_login() {
    let other = r#"{"client_id":"x","access_token":"a","refresh_token":"b","renewing":false}"#;
    for (name, kept) in [("damaged", "{"), ("other-app", other)] {
        let stream = stream(name, Some(kept)).await;
        stream.until("asks", |s| s.fake.asked().0 == 1).await;
    }
}

#[tokio::test]
async fn an_approval_by_somebody_else_does_not_count() {
    let stream = stream("somebody-else", None).await;
    stream.until("asks", |s| s.fake.asked().0 == 1).await;
    stream.fake.approve("viewer");
    stream.until("asks again", |s| s.fake.asked().0 == 2).await;
    assert!(!stream.file.exists());
    stream.fake.approve(CHANNEL);
    stream.works().await;
}

#[tokio::test]
async fn a_login_is_kept_while_twitch_has_a_problem() {
    let mut stream = Stream::logged_in("problem").await;
    stream.fake.away(true);
    stream.fake.close();
    stream.until("says so", |s| s.down().is_some_and(|why| why.contains("503"))).await;
    stream.fake.expire();
    stream.fake.away(false);
    stream.works().await;
    assert_eq!(stream.fake.asked(), (1, 1));
    stream.fake.follow("1", "Ana");
    assert_eq!(stream.follower().await, "Ana");
}

#[tokio::test]
async fn a_lost_connection_comes_back_and_a_move_loses_nobody() {
    let mut stream = Stream::logged_in("lost").await;
    for (n, lose) in [Fake::close, Fake::hang].into_iter().enumerate() {
        lose(&stream.fake);
        stream.until("notices", |s| s.down().is_some()).await;
        stream.works().await;
        stream.fake.follow(&format!("{n}"), &format!("V{n}"));
        assert_eq!(stream.follower().await, format!("V{n}"));
    }

    stream.fake.move_on("Late");
    assert_eq!(stream.follower().await, "Late");
    stream.fake.follow("new", "Newer");
    assert_eq!(stream.follower().await, "Newer");
    assert_eq!(stream.down(), None);
    assert_eq!(stream.fake.asked(), (1, 0));
}

#[tokio::test]
async fn nobody_is_told_twice_and_a_crowd_is_one_event() {
    let mut stream = Stream::logged_in("crowd").await;
    stream.fake.follow("1", "Ana");
    stream.fake.follow("1", "Impostor");
    stream.fake.follow("2", "Ana");
    stream.fake.follow("3", "Bo");
    assert_eq!((stream.follower().await, stream.follower().await), ("Ana".into(), "Bo".into()));
    stream.fake.follow("4", "Ana");
    for n in 0..400 {
        stream.fake.follow(&format!("b{n}"), &format!("Bot{n}"));
    }
    let crowd = stream.event().await;
    assert_eq!((&crowd["kind"], &crowd["count"]), (&"follows".into(), &400.into()), "{crowd}");
}
