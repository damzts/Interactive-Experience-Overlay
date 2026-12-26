//! What happens in a round of `pulse --demo`, and when. All of it is written here, and nobody in it exists.

use crate::cloud::Step;
use pulse_settings::Language;
use pulse_wire::{
    claude::Work,
    persona::Mood,
    twitch::{Happening, User},
};

pub(crate) const ROUND_MS: u64 = 120_000;

/// English, then Spanish.
#[derive(Clone, Copy)]
pub(crate) struct Text(&'static str, &'static str);

impl Text {
    pub fn of(self, language: Language) -> &'static str {
        match language {
            Language::English => self.0,
            Language::Spanish => self.1,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Viewer {
    /// With a hyphen, which no name on Twitch can have.
    pub name: &'static str,
    /// Without one, chat has the colour of the theme.
    pub color: Option<&'static str>,
}

const fn viewer(name: &'static str, color: &'static str) -> Viewer {
    Viewer { name, color: Some(color) }
}

pub(crate) const STREAMER: Viewer = Viewer { name: "The-Streamer", color: None };
const ROCK: Viewer = viewer("Mossy-Rock", "#9acd32");
const KETTLE: Viewer = viewer("Tea-Kettle", "#ff7f50");
const OWL: Viewer = viewer("Late-Owl", "#1e90ff");
const NOODLE: Viewer = viewer("Space-Noodle", "#ff69b4");
const CLOUD: Viewer = viewer("Tiny-Cloud", "#87ceeb");
const WAFFLE: Viewer = viewer("Sir-Waffle", "#daa520");
const SNAIL: Viewer = viewer("Turbo-Snail", "#00ff7f");
const PIXEL: Viewer = viewer("Lost-Pixel", "#b19cd9");
const BISCUIT: Viewer = viewer("Captain-Biscuit", "#ff4500");
const BOAT: Viewer = viewer("Paper-Boat", "#5f9ea0");
const FOX: Viewer = viewer("Button-Fox", "#d2691e");

pub(crate) enum Act {
    Chat(Viewer, Text),
    StreamerTypes(Text),
    Votes(Viewer, u8),
    /// The streamer brings the next long effect that chat does not vote for.
    StreamerBringsWeather,
    Happens(Viewer, fn(User) -> Happening),
    /// `{name}` stands for whoever's turn it is.
    Asks(Viewer, Text),
    Answers(Mood, Text),
    RecapBegins,
    Recap(Text),
    Thinks(Work, Text),
    Job(&'static Errand, JobStage),
}

/// A session of the demo.
pub(crate) struct Errand {
    pub agent: &'static str,
    pub goal: Text,
    pub result: Text,
    pub report: Text,
    pub used_usd: f64,
}

pub(crate) enum JobStage {
    Starts,
    Leaves,
    Is { on: Step, used_usd: f64 },
    Ends,
}

pub(crate) const JOB_MAX_USD: f64 = 1.0;
static CODER: Errand = Errand {
    agent: "coder",
    goal: Text("make the start button easier to find", "haz que el botón de inicio sea más fácil de encontrar"),
    result: Text(
        "The start button is bigger now, and it comes first.",
        "El botón de inicio ahora es más grande y va primero.",
    ),
    report: Text(
        "It was the last of six buttons, in the colour of the background. Now it is on top, twice as high, and Enter presses \
         it. The other five did not move.",
        "Era el último de seis botones, del color del fondo. Ahora está arriba, mide el doble y se activa con Enter. Los \
         otros cinco no se movieron.",
    ),
    used_usd: 0.42,
};
static REVIEWER: Errand = Errand {
    agent: "reviewer",
    goal: Text("look for typos in the menus", "busca errores de escritura en los menús"),
    result: Text(
        "Two typos in the menus, and both are in an issue.",
        "Hay dos errores en los menús, y ambos están en un issue.",
    ),
    report: Text(
        "One is in the options and one in the credits. Nothing else was changed.",
        "Uno está en las opciones y otro en los créditos. No se cambió nada más.",
    ),
    used_usd: 0.17,
};

use Act::*;

/// The milliseconds are from the start of the round.
///
/// What needs the room for itself has it: a hint comes at 0 and 60 seconds and is not shown beside a job, an effect waits
/// for the end of the one before, and a persona has said one line before the next is due.
#[rustfmt::skip]
pub(crate) const SCRIPT: &[(u64, Act)] = &[
    (0, Chat(OWL, Text("hi everyone!", "¡hola a todos!"))),
    (1_500, Chat(KETTLE, Text("made it just in time", "llegué justo a tiempo"))),
    (3_000, Happens(PIXEL, |who| Happening::Follow { who })),
    (4_000, Chat(NOODLE, Text("get comfy, there is room for all", "pónganse cómodos, hay lugar para todos"))),
    (6_500, Chat(WAFFLE, Text("this music is so good", "qué buena está esta música"))),
    (8_000, StreamerTypes(Text("!now Waffle Quest", "!now Waffle Quest"))),
    (9_000, Chat(ROCK, Text("what a view from up there", "qué vista desde allá arriba"))),

    (11_000, Asks(CLOUD, Text("{name}, what should we build first?", "{name}, ¿qué construimos primero?"))),
    (12_500, Thinks(Work::Reply, Text("Weighing a house against a bridge", "Comparando una casa con un puente"))),
    (14_500, Thinks(Work::Reply, Text("Choosing the one with a view", "Eligiendo lo que tiene mejor vista"))),
    (16_000, Answers(Mood::Happy, Text("a bridge! Then everybody can come and visit.", "¡un puente! Así todos pueden venir de visita."))),
    (18_000, Chat(SNAIL, Text("team bridge!", "¡equipo puente!"))),
    (20_000, Chat(WAFFLE, Text("a bridge with a waffle stand, please", "un puente con puesto de waffles, por favor"))),

    (22_000, StreamerTypes(Text("!vote weather", "!vote weather"))),
    (25_000, Votes(ROCK, 1)),
    (26_500, Votes(OWL, 2)),
    (27_500, Votes(KETTLE, 1)),
    (29_000, Votes(NOODLE, 3)),
    (30_500, Votes(SNAIL, 1)),
    (32_000, Votes(WAFFLE, 2)),
    (33_500, Chat(CLOUD, Text("so hard to choose", "qué difícil elegir"))),
    (35_000, Votes(PIXEL, 1)),
    (37_000, Votes(NOODLE, 1)),
    (39_000, Votes(CLOUD, 2)),
    (44_000, Chat(ROCK, Text("yes! that is the one I wanted", "¡sí! esa es la que quería"))),
    (46_500, Chat(OWL, Text("this is so cozy", "qué acogedor"))),

    (48_000, Happens(KETTLE, |who| Happening::Sub { who })),
    (51_000, Chat(NOODLE, Text("welcome to the club", "bienvenida al club"))),
    (54_000, Chat(PIXEL, Text("look, they all came to listen", "miren, vinieron todos a escuchar"))),

    (57_000, RecapBegins),
    (58_500, Thinks(Work::Digest, Text("Reading what chat said", "Leyendo lo que dijo el chat"))),
    (61_000, Thinks(Work::Digest, Text("Picking what most people talked about", "Eligiendo de qué habló la mayoría"))),
    (63_000, Recap(Text(
        "So far: chat wants a bridge, loves the music, and picked the weather.",
        "Hasta ahora: el chat quiere un puente, ama la música y eligió el clima.",
    ))),
    (66_000, Chat(WAFFLE, Text("and the waffle stand!", "¡y el puesto de waffles!"))),
    (70_000, Chat(SNAIL, Text("a slightly longer message, to see how a line of chat looks when it wraps", "un mensaje un poco más largo, para ver cómo queda una línea que no cabe"))),
    (74_000, StreamerBringsWeather),
    (76_500, Chat(CLOUD, Text("hold on to your hats", "agárrense los sombreros"))),

    (79_000, Happens(BISCUIT, |from| Happening::Raid { from, viewers: 40 })),
    (79_800, Chat(BISCUIT, Text("hello! we brought biscuits", "¡hola! trajimos galletas"))),
    (80_300, Chat(BOAT, Text("biscuit raid!", "¡raid de galletas!"))),
    (80_700, Chat(FOX, Text("hi hi hi", "hola hola hola"))),
    (81_200, Chat(ROCK, Text("welcome in!", "¡bienvenidos!"))),
    (81_600, Chat(BOAT, Text("what a lovely place", "qué lugar tan bonito"))),
    (82_100, Chat(OWL, Text("so many of you!", "¡cuántos son!"))),
    (82_600, Chat(FOX, Text("where do we put the biscuits?", "¿dónde dejamos las galletas?"))),
    (83_500, Chat(KETTLE, Text("next to the tea", "junto al té"))),

    (88_000, StreamerTypes(Text("!session coder, make the start button easier to find", "!session coder, haz que el botón de inicio sea más fácil de encontrar"))),
    (88_300, Job(&CODER, JobStage::Starts)),
    (90_500, Job(&CODER, JobStage::Leaves)),
    (91_800, StreamerTypes(Text("!session reviewer, look for typos in the menus", "!session reviewer, busca errores de escritura en los menús"))),
    (92_100, Job(&REVIEWER, JobStage::Starts)),
    (93_000, Job(&CODER, JobStage::Is { on: Step::Reading, used_usd: 0.08 })),
    (94_800, Job(&REVIEWER, JobStage::Leaves)),
    (96_000, Asks(SNAIL, Text("{name}, we lost to the boss again", "{name}, volvimos a perder contra el jefe"))),
    (97_000, Job(&CODER, JobStage::Is { on: Step::Editing, used_usd: 0.21 })),
    (97_500, Thinks(Work::Reply, Text("Looking for something kind to say", "Buscando algo amable que decir"))),
    (99_500, Answers(Mood::Sad, Text("that was so close. I could not look.", "estuvo tan cerca. No pude ni mirar."))),
    (100_500, Job(&REVIEWER, JobStage::Is { on: Step::Reading, used_usd: 0.09 })),
    (101_500, Job(&CODER, JobStage::Is { on: Step::Command, used_usd: 0.35 })),
    (103_000, Chat(FOX, Text("one more try!", "¡un intento más!"))),
    (105_000, StreamerBringsWeather),
    (103_500, Job(&REVIEWER, JobStage::Ends)),
    (107_500, Job(&CODER, JobStage::Ends)),
    (110_000, Chat(WAFFLE, Text("that was fast", "qué rápido"))),
    (112_500, Chat(CLOUD, Text("good job, coder", "bien hecho, coder"))),
    (116_000, Chat(BOAT, Text("I am staying, this is fun", "me quedo, esto es divertido"))),
];
