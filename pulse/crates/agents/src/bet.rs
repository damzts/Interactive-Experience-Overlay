//! A bet of two personas on what happens next. It is only about what Pulse can count itself, and Pulse
//! writes what is said of it. So what they bet is exactly what is checked, and no model says who won.

use pulse_settings::{Language, cast::Cast};
use serde::Deserialize;
use serde_json::{Value, json};

const COUNT: std::ops::RangeInclusive<u32> = 1..=500;
const MINUTES: std::ops::RangeInclusive<u64> = 5..=60;

/// Where the note of a bet that is over is said to be from.
pub(crate) const BET: &str = "bet";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum About {
    Raid,
    Followers,
    Messages,
    /// The one under way.
    Session,
    Task,
}
use About::{Followers, Messages, Raid, Session, Task};

impl About {
    /// The kind of job, if it is about one.
    pub(crate) fn job(self) -> Option<&'static str> {
        match self {
            Session => Some("session"),
            Task => Some("task"),
            Raid | Followers | Messages => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Raid => "raid",
            Followers => "followers",
            Messages => "messages",
            Session => "session",
            Task => "task",
        }
    }

    /// What the model is told that it means.
    fn told(self) -> &'static str {
        match self {
            Raid => "raid: another channel raids this one within `minutes`",
            Followers => "followers: at least `count` new followers come within `minutes`",
            Messages => "messages: chat writes at least `count` more messages within `minutes`",
            Session => "session: the session under way ends well",
            Task => "task: the task under way ends well",
        }
    }
}

/// Something that can be bet on now. A job has its id here, because another may start before it ends.
#[derive(Debug, Clone, PartialEq)]
pub struct Stake {
    pub about: About,
    pub job: Option<String>,
}

/// What the model may choose from, as data.
pub(crate) fn list(of: &[Stake]) -> Vec<&'static str> {
    of.iter().map(|stake| stake.about.told()).collect()
}

/// Nothing, or a bet about one of these. `names` are those of the personas.
pub(crate) fn schema(of: &[Stake], names: &[&str]) -> Value {
    let about: Vec<&str> = of.iter().map(|stake| stake.about.word()).collect();
    let bet = json!({
        "type": "object",
        "properties": {
            "about": {"type": "string", "enum": about},
            "count": {"type": "integer"},
            "minutes": {"type": "integer"},
            "yes": {"type": "string", "enum": names},
            "no": {"type": "string", "enum": names},
        },
        "required": ["about", "count", "minutes", "yes", "no"],
        "additionalProperties": false,
    });
    json!({"anyOf": [{"type": "null"}, bet]})
}

/// A bet as the model wrote it, with names.
#[derive(Debug, Deserialize)]
pub(crate) struct Wish {
    about: About,
    #[serde(default)]
    count: i64,
    #[serde(default)]
    minutes: i64,
    yes: String,
    no: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bet {
    pub on: Stake,
    /// At least so many. One, for what is not counted.
    count: u32,
    /// Nothing for a job, which ends when it ends.
    minutes: Option<u64>,
    /// The ids of who says that it happens, and who does not.
    pub yes: String,
    pub no: String,
}

impl Wish {
    /// `of` is what can be bet on now.
    pub fn fit(&self, of: &[Stake], cast: &Cast) -> Result<Bet, &'static str> {
        let on = of.iter().find(|stake| stake.about == self.about).ok_or("it bets on what cannot be checked now")?;
        let id =
            |name: &str| cast.personas().iter().find(|who| who.name.trim() == name.trim()).map(|who| who.id.clone());
        let (Some(yes), Some(no)) = (id(&self.yes), id(&self.no)) else { return Err("a side of the bet is nobody's") };
        if yes == no {
            return Err("nobody bets against it");
        }
        let count = match self.about {
            Followers | Messages => u32::try_from(self.count).ok().filter(|n| COUNT.contains(n)),
            Raid | Session | Task => Some(1),
        };
        let minutes = match self.about.job() {
            Some(_) => Some(None),
            None => u64::try_from(self.minutes).ok().filter(|n| MINUTES.contains(n)).map(Some),
        };
        let (Some(count), Some(minutes)) = (count, minutes) else { return Err("the numbers of the bet make no sense") };
        Ok(Bet { on: on.clone(), count, minutes, yes, no })
    }
}

fn many(n: u64, one: &str, more: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {more}") }
}

impl Bet {
    /// What they bet on, to be said before it is known.
    fn claim(&self, language: Language) -> String {
        let (count, minutes) = (u64::from(self.count), self.minutes.unwrap_or_default());
        match (language, self.on.about) {
            (Language::English, Raid) => format!("we get a raid within {minutes} minutes"),
            (Language::Spanish, Raid) => format!("nos llega un raid en menos de {minutes} minutos"),
            (Language::English, Followers) => {
                format!("at least {} within {minutes} minutes", many(count, "new follower", "new followers"))
            }
            (Language::Spanish, Followers) => {
                format!("al menos {} en {minutes} minutos", many(count, "seguidor nuevo", "seguidores nuevos"))
            }
            (Language::English, Messages) => {
                format!("chat writes at least {} in {minutes} minutes", many(count, "more message", "more messages"))
            }
            (Language::Spanish, Messages) => {
                format!("el chat escribe al menos {} en {minutes} minutos", many(count, "mensaje más", "mensajes más"))
            }
            (Language::English, Session) => "this session ends well".into(),
            (Language::Spanish, Session) => "esta sesión termina bien".into(),
            (Language::English, Task) => "this task ends well".into(),
            (Language::Spanish, Task) => "esta tarea termina bien".into(),
        }
    }

    /// What came of it, as Pulse counted.
    fn result(&self, language: Language, has_happened: bool, seen: u64) -> String {
        match (language, self.on.about, has_happened) {
            (Language::English, Raid, true) => "a raid came".into(),
            (Language::Spanish, Raid, true) => "llegó un raid".into(),
            (Language::English, Raid, false) => "no raid came".into(),
            (Language::Spanish, Raid, false) => "no llegó ningún raid".into(),
            (Language::English, Followers, _) => format!("new followers: {seen} of {}", self.count),
            (Language::Spanish, Followers, _) => format!("seguidores nuevos: {seen} de {}", self.count),
            (Language::English, Messages, _) => format!("messages in chat: {seen} of {}", self.count),
            (Language::Spanish, Messages, _) => format!("mensajes en el chat: {seen} de {}", self.count),
            (Language::English, Session, true) => "the session ended well".into(),
            (Language::Spanish, Session, true) => "la sesión terminó bien".into(),
            (Language::English, Session, false) => "the session did not end well".into(),
            (Language::Spanish, Session, false) => "la sesión no terminó bien".into(),
            (Language::English, Task, true) => "the task ended well".into(),
            (Language::Spanish, Task, true) => "la tarea terminó bien".into(),
            (Language::English, Task, false) => "the task did not end well".into(),
            (Language::Spanish, Task, false) => "la tarea no terminó bien".into(),
        }
    }

    /// What `yes` says to begin it.
    pub fn aloud(&self, cast: &Cast) -> String {
        let (me, other) = (cast.get(Some(&self.yes)), cast.get(Some(&self.no)).name.trim());
        let claim = self.claim(me.language());
        match me.language() {
            Language::English => format!("I bet {claim}. {other} bets against it."),
            Language::Spanish => {
                format!("Apuesto a que {claim}. {other} apuesta en contra.").replace("a que al", "por al")
            }
        }
    }
}

/// A bet that was said.
#[derive(Debug, Clone)]
pub(crate) struct Open {
    pub bet: Bet,
    seen: u64,
    until: Option<u64>,
}

#[derive(Debug, PartialEq)]
pub(crate) struct Over {
    /// The id of the winner, who says it.
    pub winner: String,
    pub text: String,
    pub note: String,
}

impl Open {
    pub fn new(bet: Bet, now: u64) -> Self {
        let until = bet.minutes.map(|minutes| now.saturating_add(minutes * 60_000));
        Self { bet, seen: 0, until }
    }

    /// `n` more of these have happened.
    pub fn saw(&mut self, about: About, n: u32) {
        if self.bet.on.about == about {
            self.seen = self.seen.saturating_add(n.into());
        }
    }

    /// Whether it has happened, once that is known.
    pub fn is_over(&self, now: u64) -> Option<bool> {
        if self.seen >= self.bet.count.into() {
            return Some(true);
        }
        self.until.is_some_and(|until| now >= until).then_some(false)
    }

    /// The loser hears of it from the winner.
    pub fn over(&self, has_happened: bool, cast: &Cast) -> Over {
        let Bet { yes, no, .. } = &self.bet;
        let (winner, loser) = if has_happened { (yes, no) } else { (no, yes) };
        let (me, other) = (cast.get(Some(winner)), cast.get(Some(loser)).name.trim());
        let language = me.language();
        let (claim, result) = (self.bet.claim(language), self.bet.result(language, has_happened, self.seen));
        let my = me.name.trim();
        let (text, note) = match language {
            Language::English => (
                format!("{other}, you lost our bet. Pulse counted: {result}."),
                format!("The bet was: {claim}. {my} won against {other}, {result}."),
            ),
            Language::Spanish => (
                format!("{other}, perdiste la apuesta. Pulse lo contó: {result}."),
                format!("La apuesta era: {claim}. {my} le ganó a {other}, {result}."),
            ),
        };
        Over { winner: winner.clone(), text, note }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_settings::cast::{Persona, Shared};

    const ALL: [About; 5] = [Raid, Followers, Messages, Session, Task];

    fn all() -> Vec<Stake> {
        ALL.map(|about| Stake { about, job: about.job().map(String::from) }).into()
    }

    fn cast() -> Cast {
        let kaz = Persona { languages: vec!["Spanish".into()], ..Persona::new("kaz", "Kaz", "a robot") };
        let shared = Shared { main: Some("ene".into()), ..Shared::default() };
        Cast::new(shared, vec![Persona::new("ene", "Ene", "a tease"), kaz]).unwrap()
    }

    fn wish(about: About, count: i64, minutes: i64, yes: &str, no: &str) -> Wish {
        Wish { about, count, minutes, yes: yes.into(), no: no.into() }
    }

    #[test]
    fn only_a_bet_that_can_be_checked_is_one() {
        let fit = |wish: Wish| wish.fit(&all(), &cast());
        assert!(fit(wish(Messages, 40, 20, "Ene", "Kaz")).is_ok());
        assert!(fit(wish(Session, -1, 0, "Ene", "Kaz")).is_ok(), "these numbers mean nothing for a job");
        for (count, minutes) in [(0, 20), (501, 20), (-3, 20), (40, 4), (40, 61), (40, -1)] {
            assert!(fit(wish(Messages, count, minutes, "Ene", "Kaz")).is_err(), "{count} {minutes}");
        }
        assert!(fit(wish(Raid, 1, 20, "Ene", "Ene")).is_err() && fit(wish(Raid, 1, 20, "Ene", "Bob")).is_err());
        assert!(wish(Raid, 1, 20, "Ene", "Kaz").fit(&all()[2..3], &cast()).is_err());
    }

    #[test]
    fn what_was_counted_decides_and_the_winner_says_it() {
        let cast = cast();
        let open = |yes, no| Open::new(wish(Messages, 3, 10, yes, no).fit(&all(), &cast).unwrap(), 0);
        let mut bet = open("Ene", "Kaz");
        assert_eq!(
            bet.bet.aloud(&cast),
            "I bet chat writes at least 3 more messages in 10 minutes. Kaz bets against it."
        );
        bet.saw(Raid, 9);
        bet.saw(Messages, 2);
        assert_eq!((bet.is_over(599_999), bet.is_over(600_000)), (None, Some(false)));
        let over = bet.over(false, &cast);
        assert_eq!(
            (over.winner.as_str(), over.text.as_str()),
            ("kaz", "Ene, perdiste la apuesta. Pulse lo contó: mensajes en el chat: 2 de 3.")
        );
        bet.saw(Messages, 1);
        assert_eq!(bet.is_over(1), Some(true));
        let over = bet.over(true, &cast);
        assert_eq!(
            (over.winner.as_str(), over.text.as_str()),
            ("ene", "Kaz, you lost our bet. Pulse counted: messages in chat: 3 of 3.")
        );
        assert_eq!(
            over.note,
            "The bet was: chat writes at least 3 more messages in 10 minutes. Ene won against Kaz, messages in chat: 3 of 3."
        );
    }

    /// The mouth drops a line over 200.
    #[test]
    fn everything_fits_in_a_line_in_both_languages() {
        let cast = cast();
        for about in ALL {
            for (yes, no) in [("Ene", "Kaz"), ("Kaz", "Ene")] {
                for count in [1, 500] {
                    let mut open = Open::new(wish(about, count, 60, yes, no).fit(&all(), &cast).unwrap(), 0);
                    open.saw(about, 1);
                    for line in [open.bet.aloud(&cast), open.over(true, &cast).text, open.over(false, &cast).text] {
                        assert!(line.chars().count() <= 150 && !line.contains("  "), "{line}");
                        assert!(!line.contains("Apuesto a que al menos"), "{line}");
                    }
                }
            }
        }
    }
}
