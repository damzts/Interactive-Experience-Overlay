//! The login, its renewal and the socket for follows, against a fake Twitch.

mod fake;

use fake::{CHANNEL, CLIENT_ID, Fake, TOKEN};
use pulse_hub::{Hub, Pass, Trust, host, session::serve};
use pulse_link::{Join, Link};
use pulse_twitch::{Config, Ignored, Reader, Timing, TwitchNode, follows};
use pulse_wire::Down;
use serde_json::Value;
use std::{path::PathBuf, sync::Arc, time::Duration};
use tokio::time::timeout;

struct Stream {
    fake: Fake,
    hub: Arc<Hub>,
    ears: Link,
    file: PathBuf,
}

fn timing() -> Timing {
    let ms = Duration::from_millis;
    Timing { retry: ms(20), max: ms(100), answer: ms(500), check: ms(300), ..Timing::default() }
}

async fn read(hub: &Arc<Hub>, fake: &Fake, file: &std::path::Path) {
    let at = fake.addr;
    let urls = follows::Urls {
        id: format!("http://{at}/oauth2"),
        api: format!("http://{at}/helix"),
        events: format!("ws://{at}/ws"),
    };
    let reader = Reader::new(Config {
        channel: "Chan".into(),
        irc_url: format!("ws://{at}/irc"),
        ignored: Ignored {
            logins: ["nightbot", "hostalt"].map(String::from).into(),
            host_id: Some("id-HostAlt".into()),
        },
        follows: Some(follows::Config { client_id: CLIENT_ID.into(), login: file.into(), urls }),
        timing: timing(),
    });
    host(hub.clone(), move || Ok(TwitchNode::start(reader.clone()))).await.unwrap();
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
    let hub = Hub::new(Default::default());
    let hear = vec!["twitch.**".to_string()];
    hub.bus().admit(Pass { who: "ears".into(), hear: hear.clone(), ..Default::default() }).unwrap();
    let (mut ears, end) = Link::local(Join { who: "ears".into(), hear, ..Default::default() }).await.unwrap();
    tokio::spawn(serve(end, hub.clone(), Trust::InProcess));
    assert!(matches!(ears.recv().await.unwrap(), Some(Down::Ready { .. })));
    let fake = Fake::start().await;
    read(&hub, &fake, &file).await;
    Stream { fake, hub, ears, file }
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

    /// The hub lets go of the node, and starts another one a second later.
    fn drop_node(&self) {
        let mut bus = self.hub.bus();
        let node = (0..10).find(|id| bus.who(*id) == Some("twitch")).expect("it has joined");
        bus.leave(node, pulse_hub::hub::now());
        drop(bus);
        // Its session looks up only when there is something to do.
        self.fake.chat("lost", "Cy", "nobody hears this");
    }

    async fn signal(&mut self) -> (String, Value) {
        let frame = timeout(Duration::from_secs(8), self.ears.recv()).await.expect("no event").unwrap();
        let Some(Down::Signal(signal)) = frame else { panic!("expected a signal, got {frame:?}") };
        (signal.topic.clone(), Value::clone(&signal.body))
    }

    async fn event(&mut self) -> Value {
        self.signal().await.1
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
async fn the_owner_logs_in_once_and_a_new_node_needs_no_login_and_tells_nobody_twice() {
    let mut stream = stream("login", None).await;
    stream.until("asks", |s| s.fake.asked().0 == 1).await;
    stream.until("says so", |s| s.down().is_some_and(|why| why.contains("nobody has logged in"))).await;
    assert!(!stream.down().unwrap().contains("ABCDEFGH"), "the code is only in the window");
    stream.fake.approve(CHANNEL);
    stream.works().await;
    stream.fake.follow("1", "Ana");
    assert_eq!(stream.follower().await, "Ana");

    stream.fake.chat("m1", "Cy", "hello");
    assert_eq!(stream.event().await["id"], "m1");

    stream.drop_node();
    stream.until("gone", |s| s.fake.told() == 0).await;
    stream.works().await;
    stream.fake.follow("1", "Ana");
    stream.fake.follow("2", "Ana");
    stream.fake.chat("m1", "Cy", "hello");
    stream.fake.follow("3", "Bo");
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
async fn an_ignored_account_is_only_shown_and_the_host_is_never_one() {
    let mut stream = Stream::logged_in("ignored").await;
    stream.fake.chat("m1", "Nightbot", "Ene, hi");
    stream.fake.raid("r1", "Nightbot", 50);
    stream.fake.chat("m2", "HostAlt", "!vote");
    stream.fake.raid("r2", "Ana", 5);
    let mut heard = vec![];
    for _ in 0..3 {
        let (topic, body) = stream.signal().await;
        heard.push((topic, body["id"].as_str().unwrap().to_string()));
    }
    let told = [("twitch.ignored", "m1"), ("twitch.chat", "m2"), ("twitch.event", "r2")];
    assert_eq!(heard, told.map(|(topic, id)| (topic.to_string(), id.to_string())));

    // Six in a moment would be a crowd.
    for name in ["Nightbot", "A", "B", "C", "D", "E"] {
        stream.fake.follow(name, name);
    }
    for name in ["A", "B", "C", "D", "E"] {
        assert_eq!(stream.follower().await, name);
    }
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
