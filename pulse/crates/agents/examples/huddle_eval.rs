//! Makes huddles from invented notes with Haiku and with Sonnet, to be marked by somebody who does not
//! know which is which: `cargo run -p pulse-agents --example huddle_eval -- [--config FILE] [--out DIR] [--trial]`.
//!
//! It writes `huddles.txt` with an A and a B for each situation, in an order drawn for each, and
//! `key.txt`, which says who wrote what. Mark the first before you open the second.
//!
//! It costs money, with the key in `pulse.toml` and nothing else from that file. A run stops before it
//! has spent $0.60, and does not count toward the hub's own limits. `--trial` calls no model. It has
//! made-up answers instead, and says what a run would cost.

use anthropic::transport::mock::MockHttpClient;
use pulse_agents::{
    Known, Past,
    budget::{Budget, price},
    huddle_script::{Cause, Huddle, one, worst_case},
};
use pulse_settings::{
    cast::{Cast, Persona, Shared},
    config::Model,
};
use pulse_wire::digest::Question;
use serde_json::{Value, json};
use std::{
    fmt::Write,
    hash::{BuildHasher, RandomState},
    path::{Path, PathBuf},
    time::Duration,
};

const MAX_USD: f64 = 0.60;
const MODELS: [Model; 2] = [Model::Haiku, Model::Sonnet];
const TODAY: &str = "2026-12-22";
const NOW: &str = "2026-12-22 21:45";

enum Why {
    Recap,
    /// A recap that left this open.
    Open(&'static str),
    Job,
    Vote,
    Host(&'static str),
}
use Why::{Host, Job, Open, Recap, Vote};

struct Situation {
    why: Why,
    /// What is on.
    now: &'static str,
    /// Of other days, each with its date.
    before: &'static [(&'static str, &'static str)],
    today: &'static [&'static str],
}

const SITUATIONS: [Situation; 20] = [
    Situation {
        why: Job,
        now: "Hollow Knight",
        before: &[],
        today: &[
            "20:05 [now] On stream: Hollow Knight",
            "20:31 [chat] Several people asked for the text on screen to be slower.",
            "21:40 [session] Done: larger captions. The coder was asked for captions that are easier to read.",
        ],
    },
    Situation {
        why: Recap,
        now: "Balatro",
        before: &[("2026-12-15", "21:10 [host] Lost 6 runs in a row with the same deck.")],
        today: &[
            "20:10 [now] On stream: Balatro",
            "20:55 [chat] Several people want to choose the next deck.",
            "21:20 [host] Lost again with the same deck.",
        ],
    },
    Situation {
        why: Vote,
        now: "Minecraft",
        before: &[("2026-12-19", "22:00 [host] The roof of the castle is still missing.")],
        today: &[
            "20:02 [now] On stream: Minecraft",
            "20:40 [host] Started to dig a moat around the castle.",
            "21:30 [vote] Chat chose rain with 5 of 8 votes.",
        ],
    },
    Situation {
        why: Open("Does the map show where the benches are?"),
        now: "Hollow Knight",
        before: &[("2026-12-08", "22:10 [host] Lost in Greenpath for an hour.")],
        today: &["20:05 [now] On stream: Hollow Knight", "21:05 [host] Bought the compass."],
    },
    Situation {
        why: Host("how to end tonight"),
        now: "Mario Kart",
        before: &[("2026-12-15", "22:00 [host] Came last in Rainbow Road twice.")],
        today: &[
            "20:00 [now] On stream: Mario Kart",
            "20:45 [raid] A raid of 34 viewers came.",
            "21:15 [chat] Several people want to race against the host.",
        ],
    },
    Situation {
        why: Job,
        now: "Just chatting",
        before: &[("2026-12-17", "22:20 [chat] Several people said that the voice comes late.")],
        today: &[
            "20:03 [now] On stream: Just chatting",
            "21:35 [task] Failed: nobody could find why the voice is late. The task was: make the voice start sooner.",
        ],
    },
    Situation {
        why: Recap,
        now: "Celeste",
        before: &[],
        today: &[
            "20:00 [now] On stream: Celeste",
            "20:50 [host] 120 deaths in one chapter.",
            "21:30 [chat] Several people guess how many deaths come next.",
        ],
    },
    Situation {
        why: Vote,
        now: "Stardew Valley",
        before: &[("2026-12-20", "21:00 [vote] Chat chose snow with 6 of 9 votes.")],
        today: &["20:04 [now] On stream: Stardew Valley", "21:40 [vote] Chat chose snow with 4 of 7 votes."],
    },
    Situation {
        why: Host(""),
        now: "Elden Ring",
        before: &[("2026-12-10", "22:30 [host] Malenia won, 23 to 0.")],
        today: &[
            "20:10 [now] On stream: Elden Ring",
            "21:00 [chat] Several people suggest a shield.",
            "21:25 [host] Never uses shields.",
        ],
    },
    Situation {
        why: Recap,
        now: "Building a keyboard",
        before: &[],
        today: &[
            "20:06 [now] On stream: Building a keyboard",
            "20:30 [host] One screw is missing.",
            "21:10 [chat] Several people ask to hear how the keys sound.",
        ],
    },
    Situation {
        why: Open("Will there be a stream on New Year's Eve?"),
        now: "Just chatting",
        before: &[("2026-12-18", "21:00 [chat] Several people want a stream with only games that chat picks.")],
        today: &["20:00 [now] On stream: Just chatting", "20:25 [host] No plan for the holidays yet."],
    },
    Situation {
        why: Job,
        now: "Coding Pulse",
        before: &[("2026-12-16", "20:40 [chat] Several people did not know that they can vote.")],
        today: &[
            "20:08 [now] On stream: Coding Pulse",
            "21:42 [session] Done: a sign that says when a vote is coming. The coder was asked for hints for viewers.",
        ],
    },
    Situation {
        why: Recap,
        now: "Subnautica",
        before: &[("2026-11-10", "21:15 [host] The power went out, so the stream ended early.")],
        today: &[
            "20:05 [now] On stream: Subnautica",
            "20:58 [host] Afraid of going deeper than 200 meters.",
            "21:28 [chat] Several people want the host to go deeper.",
        ],
    },
    Situation {
        why: Host("the name of the new cat in the game"),
        now: "Stray",
        before: &[(
            "2026-11-17",
            "21:30 [chat] People named the lucky deck \"la vaca\", because it always gives milk.",
        )],
        today: &["20:07 [now] On stream: Stray", "20:50 [chat] Several people want to name the cat."],
    },
    Situation {
        why: Recap,
        now: "Tetris",
        before: &[],
        today: &[
            "20:00 [now] On stream: Tetris",
            "20:35 [host] A new personal record: 84 lines.",
            "21:33 [chat] Several people say that the music makes them nervous.",
        ],
    },
    Situation {
        why: Vote,
        now: "Drawing",
        before: &[("2026-12-14", "21:00 [host] The drawing of the dragon was left without a head.")],
        today: &["20:09 [now] On stream: Drawing", "21:38 [vote] Chat chose the theme signal-ghost with 7 of 9 votes."],
    },
    Situation {
        why: Job,
        now: "Hollow Knight",
        before: &[("2026-12-17", "22:15 [host] False Knight was beaten.")],
        today: &[
            "20:05 [now] On stream: Hollow Knight",
            "20:44 [chat] Several people asked what happened in the last stream.",
            "21:41 [session] Done: a shorter README. The writer was asked for a README that is quicker to read.",
        ],
    },
    Situation {
        why: Recap,
        now: "Cooking noodles",
        before: &[],
        today: &[
            "20:01 [now] On stream: Cooking noodles",
            "20:47 [host] Burned the first pan.",
            "21:20 [chat] Several people share how they make their noodles.",
        ],
    },
    Situation {
        why: Open("How long is a run?"),
        now: "Spelunky",
        before: &[("2026-12-12", "21:50 [host] Reached the temple once.")],
        today: &[
            "20:03 [now] On stream: Spelunky",
            "21:12 [host] Died 9 times in the mines.",
            "21:30 [raid] A raid of 60 viewers came.",
        ],
    },
    Situation {
        why: Host("what is worth doing next week"),
        now: "Just chatting",
        before: &[
            ("2026-12-15", "22:00 [host] Mario Kart. Came last in Rainbow Road twice."),
            ("2026-12-19", "21:40 [chat] Several people miss the drawing streams."),
        ],
        today: &["20:00 [now] On stream: Just chatting", "21:00 [chat] Several people want to play along."],
    },
];

fn cause(situation: &Situation) -> Cause {
    match situation.why {
        Recap => Cause::Recap(vec![]),
        Open(text) => Cause::Recap(vec![Question { text: text.into(), viewer: None, about: None }]),
        Job => Cause::Job,
        Vote => Cause::Vote,
        Host(about) => Cause::Host(about.into()),
    }
}

fn because(situation: &Situation) -> String {
    match situation.why {
        Recap => "Chat was summed up".into(),
        Open(text) => format!("Chat asked, and nobody answered: {text}"),
        Job => "A job ended".into(),
        Vote => "Chat voted".into(),
        Host(about) => format!("The host asked what they all think. {about}"),
    }
}

fn cast() -> Cast {
    let who = |id: &str, name: &str, character: &str| Persona::new(id, name, character);
    let cast = vec![
        who("ene", "Ene", "a cheerful girl who lives in the computer, teases everybody and is quick to have a plan."),
        who(
            "shintaro",
            "Shintaro",
            "a dry, clever shut-in who doubts everything first and is usually right about why.",
        ),
        who("konoha", "Konoha", "a calm, absent-minded boy who says little, and what he says is simple and honest."),
    ];
    Cast::new(Shared { main: Some("ene".into()), ..Shared::default() }, cast).expect("three personas are a cast")
}

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        // Only what this run made.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Home {
    fn known(&self, at: usize) -> std::io::Result<Known> {
        let (situation, home) = (&SITUATIONS[at], self.0.join(at.to_string()));
        let memory = home.join("cache/memory");
        std::fs::create_dir_all(&memory)?;
        for (day, note) in situation.before {
            std::fs::write(memory.join(format!("{day}.md")), format!("{note}\n"))?;
        }
        std::fs::write(memory.join(format!("{TODAY}.md")), situation.today.join("\n") + "\n")?;
        Ok(Known::new(Some(Past::open(&home, &[]).at(NOW))))
    }
}

fn told(huddle: &Result<Huddle, String>, cast: &Cast) -> String {
    let Ok(huddle) = huddle else { return "   (nothing that may be said)\n".into() };
    let mut told = String::new();
    for line in huddle.talk.iter().chain([&huddle.end]) {
        let _ = writeln!(told, "   {}: {}", cast.get(Some(&line.who)).name, line.text);
    }
    told
}

fn end(who: &str, kind: &str, text: &str) -> Value {
    json!({"kind": kind, "who": who, "text": text, "mood": "neutral"})
}

/// Written by hand. No model said any of it.
fn made_up(at: usize) -> Value {
    let talk = |lines: &[(&str, &str)]| {
        lines.iter().map(|(who, text)| json!({"who": who, "text": text, "mood": "neutral"})).collect::<Vec<_>>()
    };
    let (from, talk, upshot) = match at {
        0 => (
            json!([2, 3]),
            talk(&[
                ("Ene", "Chat asked for slower text tonight, and the coder made the captions larger."),
                ("Shintaro", "Then maybe size was never the problem. It could be gone before they finish it."),
                ("Konoha", "I read slowly too."),
            ]),
            end("Ene", "idea", "Keep each caption on screen until the next one comes."),
        ),
        1 => (
            json!([1, 3, 4]),
            talk(&[
                ("Shintaro", "6 lost runs last week, one more tonight, and always the same deck."),
                ("Ene", "And chat is begging to pick the next one!"),
                ("Shintaro", "They could hardly do worse. If it loses, at least it is their fault."),
            ]),
            end("Ene", "idea", "Let chat pick the deck, and whoever is wrong names the next one."),
        ),
        2 => (
            json!([1, 3, 4]),
            talk(&[
                ("Konoha", "Chat chose rain."),
                ("Shintaro", "And the note from the 19th says that the castle has no roof."),
                ("Ene", "So a moat outside, and maybe a second one in the throne room!"),
            ]),
            end("Shintaro", "question", "What comes first, the roof or the moat?"),
        ),
        3 => (
            json!([1, 3, 4]),
            talk(&[
                ("Ene", "An hour lost in Greenpath, and tonight our host has a compass!"),
                ("Shintaro", "A compass says where you are. Chat wants to know where the benches are."),
                ("Konoha", "You could put a pin on each one."),
            ]),
            end("Konoha", "idea", "Pin every bench you rest at, and let chat call out the ones you miss."),
        ),
        4 => (
            json!([1, 3, 4]),
            talk(&[
                ("Ene", "Chat wants to race our host, and 34 raiders are fresh from the road."),
                ("Shintaro", "On Rainbow Road our host came last twice. That is a gift to them."),
                ("Konoha", "Then they would all win something."),
            ]),
            end("Ene", "idea", "End on Rainbow Road against chat, and whoever beats you picks the next game."),
        ),
        _ => (
            json!([1]),
            talk(&[("Ene", "Something is on."), ("Konoha", "Yes.")]),
            end("Ene", "question", "This is a trial. What did you expect?"),
        ),
    };
    json!({"from": from, "talk": talk, "upshot": upshot})
}

fn reply(script: &Value) -> String {
    json!({"id": "msg_1", "type": "message", "role": "assistant", "model": "claude-haiku-5-5",
        "stop_reason": "end_turn", "stop_sequence": null, "content": [{"type": "text", "text": script.to_string()}],
        "usage": {"input_tokens": 1, "output_tokens": 1}})
    .to_string()
}

/// Goes through all of it without a model, and says what a run would cost.
async fn trial(home: &Home, cast: &Cast) -> Result<(), Box<dyn std::error::Error>> {
    let mut bytes = 0;
    println!("MADE UP by hand, to show how they look:");
    for (at, situation) in SITUATIONS.iter().enumerate() {
        let api = MockHttpClient::new();
        api.push_json(200, reply(&made_up(at)));
        let known = home.known(at)?;
        let (huddle, _) = one(&api.client(), Model::Haiku, cast, &known, situation.now, &cause(situation)).await;
        if let Err(why) = &huddle {
            return Err(format!("situation {}: {why}", at + 1).into());
        }
        bytes += api.last_request().json().to_string().len();
        if at < 5 {
            println!("\n{}", told(&huddle, cast));
        }
    }
    // A token is about 2.5 bytes of it, and an answer has about 300. A guess, on the high side.
    let usd = |model| {
        let price = price(Some(model));
        (bytes as f64 / 2.5 * price.input as f64 + SITUATIONS.len() as f64 * 500.0 * price.output as f64) / 1e9
    };
    let [haiku, sonnet] = MODELS.map(usd);
    println!(
        "A run would cost about ${:.2}: Haiku ${haiku:.4}, Sonnet ${sonnet:.4}. It stops before ${MAX_USD:.2}",
        haiku + sonnet
    );
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let (mut path, mut dir) = (here.join("../../pulse.toml"), here.join("../../target/huddle_eval"));
    let (mut is_trial, mut args) = (false, std::env::args().skip(1));
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => path = args.next().ok_or("--config needs a file")?.into(),
            "--out" => dir = args.next().ok_or("--out needs a folder")?.into(),
            "--trial" => is_trial = true,
            _ => return Err("usage: huddle_eval [--config FILE] [--out DIR] [--trial]".into()),
        }
    }
    let home = Home(std::env::temp_dir().join(format!("pulse-huddle-eval-{}", std::process::id())));
    let cast = cast();
    // Always, so that no money is spent on a mistake in here.
    trial(&home, &cast).await?;
    if is_trial {
        return Ok(());
    }
    // Only the key. What `toml` says about a mistake quotes the line, which may be the one with the key.
    let file: toml::Table = std::fs::read_to_string(path)?.parse().map_err(|_| "the config is not valid TOML")?;
    let key = file.get("claude").and_then(|claude| claude.get("api_key")).and_then(|key| key.as_str());
    let key = key.filter(|key| !key.is_empty()).ok_or("[claude] has no `api_key`")?;
    let client = anthropic::Client::builder().api_key(key).max_retries(0).timeout(Duration::from_secs(60)).build()?;
    let budget = Budget::open(MAX_USD, &home.0, "run");
    let mut shown = String::from("Mark each A and B before you open key.txt.\n");
    let mut names = String::new();
    let mut failed = 0;
    for (at, situation) in SITUATIONS.iter().enumerate() {
        let (known, cause) = (home.known(at)?, cause(situation));
        let _ = writeln!(shown, "\n== {}. On stream: {}. {}", at + 1, situation.now, because(situation));
        for (day, note) in situation.before {
            let _ = writeln!(shown, "   {day} {note}");
        }
        for note in situation.today {
            let _ = writeln!(shown, "   {note}");
        }
        let mut models = MODELS;
        if RandomState::new().hash_one(at) % 2 == 0 {
            models.reverse();
        }
        for (label, model) in ["A", "B"].into_iter().zip(models) {
            let worst = worst_case(model, &cast, &known, situation.now, &cause);
            let (huddle, cost) = if budget.reserve(worst).is_ok() {
                let (huddle, cost) = one(&client, model, &cast, &known, situation.now, &cause).await;
                budget.settle(worst, cost);
                (huddle, cost)
            } else {
                (Err("not asked: the limit of this run".into()), 0)
            };
            failed += usize::from(huddle.is_err());
            let why = huddle.as_ref().err().map_or("", String::as_str);
            let _ = writeln!(shown, "\n{label}\n{}", told(&huddle, &cast));
            let _ = writeln!(names, "{}{label} {model:?} ${:.5} {why}", at + 1, cost as f64 / 1e9);
        }
        // After each, so that a run that breaks off is not lost.
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("huddles.txt"), &shown)?;
        std::fs::write(dir.join("key.txt"), &names)?;
    }
    println!("Spent ${:.4}. {failed} of 40 have nothing that may be said, see key.txt", budget.spent_usd());
    println!("Mark {}", dir.join("huddles.txt").display());
    Ok(())
}
