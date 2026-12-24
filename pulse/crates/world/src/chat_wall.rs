//! The simplest useful node: show recent Twitch chat for a few seconds. Also the reference for writing your own.

use pulse_core::config::Chat;
use pulse_link::{Grant, Node, Out};
use pulse_wire::{
    Signal,
    host::{self, Cmd, Command},
    stage::{self, Area},
    twitch::{self, Origin, Removed},
};
use serde_json::json;
use std::{collections::VecDeque, time::Duration};

/// Longer messages are cut so they stay on screen.
const MAX_SHOWN: usize = 80;
/// Soon enough that a viewer sees no delay.
const TICK_MS: u64 = 200;
/// New lines in one tick. Each is two signals, so a raid costs 30 a second of the 50 allowed.
const PER_TICK: usize = 3;

struct Line {
    from: Origin,
    text: String,
    /// None is the colour of the theme.
    color: Option<String>,
}

/// One new line in the column, and the one that makes room for it.
struct Step {
    down: Option<u64>,
    up: u64,
    line: Line,
}

/// Which messages are drawn, and when. In a raid only the newest get a turn.
#[derive(Default)]
struct Column {
    /// Messages on screen at once, and the most that wait. A newer one takes the oldest down.
    lines: usize,
    waiting: VecDeque<Line>,
    drawn: u64,
    /// The newest lines drawn, as many as fit, so that one can be taken down.
    shown: VecDeque<(u64, Origin)>,
}

impl Column {
    fn new(lines: usize) -> Self {
        Self { lines, ..Self::default() }
    }

    fn hear(&mut self, line: Line) {
        if self.waiting.len() == self.lines {
            self.waiting.pop_front();
        }
        self.waiting.push_back(line);
    }

    fn clear(&mut self) {
        self.waiting.clear();
    }

    /// Forgets what was removed from chat, and names the drawn lines that must go.
    fn forget(&mut self, removed: &Removed) -> Vec<u64> {
        self.waiting.retain(|line| !removed.covers(&line.from));
        self.shown.iter().filter(|(_, from)| removed.covers(from)).map(|(n, _)| *n).collect()
    }

    /// The next few lines, oldest first.
    fn turn(&mut self) -> Vec<Step> {
        let ready = self.waiting.len().min(PER_TICK);
        let lines = self.lines as u64;
        let steps = self.waiting.drain(..ready).zip(self.drawn..);
        let steps: Vec<_> = steps.map(|(line, up)| Step { down: up.checked_sub(lines), up, line }).collect();
        self.drawn += ready as u64;
        self.shown.extend(steps.iter().map(|s| (s.up, s.line.from.clone())));
        self.shown.drain(..self.shown.len().saturating_sub(self.lines));
        steps
    }
}

pub struct ChatWall {
    column: Column,
    shown_ms: u64,
    commands: bool,
}

impl ChatWall {
    pub fn new(config: &Chat) -> Self {
        Self {
            column: Column::new(config.lines),
            shown_ms: config.seconds.saturating_mul(1_000),
            commands: config.commands,
        }
    }
}

impl Default for ChatWall {
    fn default() -> Self {
        Self::new(&Chat::default())
    }
}

impl Node for ChatWall {
    const WHO: &str = "chat-wall";
    const MAY: Grant = Grant {
        say: &[stage::PUT, stage::REMOVE, stage::CLEAR],
        hear: &[twitch::CHAT, twitch::IGNORED, twitch::REMOVED, host::CMD],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(TICK_MS))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        // `!clear` from the host, typed or spoken. It removes only what the wall put up.
        if sig.topic == host::CMD {
            if sig.read::<Cmd>().is_some_and(|cmd| cmd.cmd == Command::Clear) {
                self.column.clear();
                out.say(stage::CLEAR, json!({}));
            }
            return;
        }
        if sig.topic == twitch::REMOVED {
            if let Some(removed) = sig.read() {
                for n in self.column.forget(&removed) {
                    out.say(stage::REMOVE, json!({"id": format!("chat-{n}")}));
                }
            }
            return;
        }
        let Some(chat) = sig.read::<twitch::Chat>() else { return };
        if !self.commands && chat.is_command() {
            return;
        }
        let from = chat.origin();
        let mut text = format!("{}: {}", chat.display, chat.text);
        if let Some((cut, _)) = text.char_indices().nth(MAX_SHOWN) {
            text.truncate(cut);
            text.push('…');
        }
        self.column.hear(Line { from, text, color: chat.color });
    }

    fn on_tick(&mut self, _now: u64, out: &mut Out) {
        for Step { down, up, line } in self.column.turn() {
            if let Some(oldest) = down {
                out.say(stage::REMOVE, json!({"id": format!("chat-{oldest}")}));
            }
            // A new id for each message, because a reused one would keep its old place in the column.
            out.say(
                stage::PUT,
                json!({
                    "id": format!("chat-{up}"),
                    "kind": "text",
                    "area": Area::Chat,
                    "props": {"text": line.text, "color": line.color, "about": line.from.id},
                    "ttl_ms": self.shown_ms,
                }),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const LINES: usize = 8;

    fn signal(topic: &str, body: Value) -> Signal {
        Signal { n: 1, at: 0, topic: topic.into(), from: "x".into(), re: None, root: 1, depth: 0, body }
    }

    fn line(i: u64) -> Line {
        Line { from: Origin::default(), text: i.to_string(), color: None }
    }

    /// Feeds one message every `gap_ms` for `ms`, then lets the column finish. Returns what
    /// each tick did.
    fn run(gap_ms: u64, ms: u64) -> Vec<Vec<Step>> {
        let mut column = Column::new(LINES);
        let mut ticks = vec![];
        for now in 0..ms + 1_000 {
            if now < ms && now % gap_ms == 0 {
                column.hear(line(now / gap_ms));
            }
            if now % TICK_MS == TICK_MS - 1 {
                ticks.push(column.turn());
            }
        }
        ticks
    }

    #[test]
    fn a_raid_stays_under_the_rate_and_ends_on_the_newest_message() {
        let ticks = run(10, 5_000);
        let second = (1_000 / TICK_MS) as usize;
        let signals = |tick: &Vec<Step>| tick.iter().map(|s| 1 + usize::from(s.down.is_some())).sum::<usize>();
        let busiest = ticks.windows(second).map(|w| w.iter().map(signals).sum::<usize>()).max().unwrap();
        assert!((1..=30).contains(&busiest), "{busiest} signals in a second");

        let texts: Vec<u64> = ticks.iter().flatten().map(|s| s.line.text.parse().unwrap()).collect();
        assert!(texts.is_sorted(), "lines keep the order of chat");
        assert_eq!(texts[texts.len() - LINES..], [492, 493, 494, 495, 496, 497, 498, 499]);
    }

    #[test]
    fn a_calm_chat_is_drawn_whole_and_at_the_next_tick() {
        for tick in run(TICK_MS, 4_000).iter().take(20) {
            assert_eq!(tick.len(), 1);
        }
        let burst = run(1, LINES as u64);
        assert_eq!(burst.iter().flatten().count(), LINES, "a burst that fits is only spread out");
    }

    #[test]
    fn the_wall_never_holds_more_than_its_lines_and_drops_the_oldest() {
        let mut up = VecDeque::new();
        for step in run(10, 5_000).into_iter().flatten() {
            if let Some(down) = step.down {
                assert_eq!(up.pop_front(), Some(down));
            }
            up.push_back(step.up);
            assert!(up.len() <= LINES);
        }
        assert_eq!(up.len(), LINES);
    }

    #[test]
    fn a_wall_of_one_line_shows_the_newest_for_as_long_as_the_owner_says() {
        let (mut wall, mut out) =
            (ChatWall::new(&Chat { lines: 1, seconds: 30, ..Chat::default() }), Out::new(Some(1)));
        for text in ["a", "b", "c"] {
            let chat = json!({"id":text,"room":"r","login":"v","user_id":"1","display":"V","text":text});
            wall.on_signal(&signal(twitch::CHAT, chat), &mut out);
            if text != "b" {
                wall.on_tick(0, &mut out);
            }
        }
        let said: Vec<_> = out.drain().into_iter().map(|(topic, body, _)| (topic, body)).collect();
        let shown: Vec<_> = said.iter().filter(|(t, _)| t == stage::PUT).map(|(_, b)| &b["props"]["text"]).collect();
        assert_eq!(shown, ["V: a", "V: c"]);
        assert_eq!(said[1], (stage::REMOVE.to_string(), json!({"id": "chat-0"})));
        assert_eq!(said[2].1["ttl_ms"], 30_000);
    }

    /// What is drawn of these messages.
    fn drawn(mut wall: ChatWall, topic: &str, texts: &[&str]) -> Vec<String> {
        let mut out = Out::new(Some(1));
        for text in texts {
            let chat = json!({"id":text,"room":"r","login":"v","user_id":"1","display":"V","text":text});
            wall.on_signal(&signal(topic, chat), &mut out);
            wall.on_tick(0, &mut out);
        }
        out.drain().into_iter().map(|(_, put, _)| put["props"]["text"].as_str().unwrap().into()).collect()
    }

    #[test]
    fn commands_are_shown_unless_the_owner_hides_them() {
        let all = ["!vote", "!1", "!so @cy", "!!!", "! no", "hi !1"];
        assert_eq!(drawn(ChatWall::default(), twitch::CHAT, &all), all.map(|text| format!("V: {text}")));
        let hides = || ChatWall::new(&Chat { commands: false, ..Chat::default() });
        assert_eq!(drawn(hides(), twitch::CHAT, &all), ["V: !!!", "V: ! no", "V: hi !1"]);
        assert_eq!(drawn(hides(), twitch::IGNORED, &["!1", "Welcome!"]), ["V: Welcome!"], "a bot has chat like others");
    }

    #[test]
    fn the_host_can_wipe_the_wall_and_the_lines_that_wait() {
        let (mut wall, mut out) = (ChatWall::default(), Out::new(Some(1)));
        let chat = json!({"id":"m","room":"r","login":"v","user_id":"1","display":"V","text":"hi"});
        wall.on_signal(&signal(twitch::CHAT, chat.clone()), &mut out);
        wall.on_signal(&signal(host::CMD, json!({"cmd":"clear","args":""})), &mut out);
        wall.on_tick(0, &mut out);
        let said: Vec<String> = out.drain().into_iter().map(|(topic, ..)| topic).collect();
        assert_eq!(said, [stage::CLEAR]);
        wall.on_signal(&signal(twitch::CHAT, chat), &mut out);
        wall.on_tick(0, &mut out);
        assert_eq!(out.drain()[0].0, stage::PUT, "chat goes on after it");
    }

    #[test]
    fn a_removed_message_leaves_the_wall_at_once_and_a_waiting_one_never_gets_there() {
        let (mut wall, mut out) = (ChatWall::default(), Out::new(Some(1)));
        let chat =
            |id: &str, user: &str| json!({"id":id,"room":"r","login":"v","user_id":user,"display":"V","text":id});
        for (id, user) in [("a", "1"), ("b", "2"), ("c", "1")] {
            wall.on_signal(&signal(twitch::CHAT, chat(id, user)), &mut out);
        }
        wall.on_tick(0, &mut out);
        wall.on_signal(&signal(twitch::CHAT, chat("d", "2")), &mut out);
        out.drain();
        let mut taken = |wall: &mut ChatWall, removed| {
            wall.on_signal(&signal(twitch::REMOVED, removed), &mut out);
            out.drain().into_iter().map(|(topic, body, _)| (topic, body["id"].clone())).collect::<Vec<_>>()
        };
        let gone = |n: u64| (stage::REMOVE.to_string(), json!(format!("chat-{n}")));
        assert_eq!(taken(&mut wall, json!({"kind":"message","id":"b"})), [gone(1)]);
        assert_eq!(taken(&mut wall, json!({"kind":"viewer","user_id":"1"})), [gone(0), gone(2)]);
        assert_eq!(taken(&mut wall, json!({"kind":"message","id":"d"})), []);
        wall.on_tick(0, &mut out);
        assert_eq!(out.drain().len(), 0, "it waited, and is forgotten");
    }

    #[test]
    fn a_long_message_is_cut_on_a_character() {
        let (mut wall, mut out) = (ChatWall::default(), Out::new(None));
        let body = json!({"id":"m","room":"r","login":"v","user_id":"1","display":"V","text":"é".repeat(500)});
        wall.on_signal(&signal(twitch::CHAT, body), &mut out);
        wall.on_tick(0, &mut out);
        let (_, put, _) = out.drain().remove(0);
        let shown = put["props"]["text"].as_str().unwrap();
        assert_eq!((shown.chars().count(), shown.ends_with('…')), (MAX_SHOWN + 1, true));
    }
}
