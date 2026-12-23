//! What is said and shown about a job, in both languages. A line is in the language of whoever says
//! it, and the card in that of the main persona. Nothing here decides anything.

use crate::{cloud::Step, job::Kind};
use pulse_core::Language::{self, English, Spanish};

/// What a persona says about a job. Whatever others wrote in it has been through `Private`.
#[derive(Debug, PartialEq)]
pub(crate) enum Line {
    NotSetUp,
    Busy,
    TooLong,
    /// Nobody could be chosen. These can be.
    SayWho(Vec<String>),
    SayWhat,
    NothingLeftToday,
    /// It waits for its code.
    Ready {
        agent: Option<String>,
    },
    WrongCode,
    Dropped,
    CannotStart,
    Started {
        agent: Option<String>,
    },
    MaybeStarted,
    NotStarted,
    Unseen,
    Cancelling,
    Done {
        agent: Option<String>,
        came: Came,
    },
    OutOfBudget,
    Failed,
    Cancelled,
    LetGo,
}

/// What came of a job that is done, as far as viewers may know it.
#[derive(Debug, PartialEq)]
pub(crate) enum Came {
    Result(String),
    /// "pull request 12"
    Opened(String),
    Untold,
}

/// Where a job stands, on its card.
#[derive(Debug, PartialEq)]
pub(crate) enum Note {
    Starting,
    Working,
    /// The kind of step it is on, and what it has cost and may cost if that is known.
    At(Step, Option<(f64, f64)>),
    Unknown,
    MaybeStarted,
    NotStarted,
    Opened(String),
    Done,
    OutOfBudget,
    Failed,
    Cancelled,
}

fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

impl Line {
    pub fn text(&self, language: Language, kind: Kind) -> String {
        let job = kind.called(language);
        // Both kinds are feminine in Spanish.
        let of = |agent: &Option<String>| match (agent, language) {
            (Some(agent), _) => capital(agent),
            (None, English) => format!("The {job}"),
            (None, Spanish) => format!("La {job}"),
        };
        match (language, self) {
            (English, Self::NotSetUp) => format!("I can't run {job}s yet. Check the console."),
            (Spanish, Self::NotSetUp) => format!("Todavía no puedo empezar una {job}. Revisa la consola."),
            (English, Self::Busy) => format!("I'm still on the last {job}."),
            (Spanish, Self::Busy) => format!("Todavía estoy con la última {job}."),
            (English, Self::TooLong) => format!("That {job} is too long."),
            (Spanish, Self::TooLong) => format!("Esa {job} es demasiado larga."),
            (English, Self::SayWho(names)) => format!("Say who should do it, and what: {}.", names.join(", ")),
            (Spanish, Self::SayWho(names)) => format!("Di quién debe hacerlo, y qué: {}.", names.join(", ")),
            (English, Self::SayWhat) => format!("Say what the {job} is."),
            (Spanish, Self::SayWhat) => format!("Di cuál es la {job}."),
            (English, Self::NothingLeftToday) => format!("The {job} budget for today is used up."),
            (Spanish, Self::NothingLeftToday) => format!("Se acabó el presupuesto de hoy para otra {job}."),
            (English, Self::Ready { agent: Some(agent) }) => {
                format!("{} ready for the {agent}. The code is on your screen.", capital(job))
            }
            (Spanish, Self::Ready { agent: Some(agent) }) => {
                format!("{} lista para {agent}. El código está en tu pantalla.", capital(job))
            }
            (English, Self::Ready { agent: None }) => {
                format!("{} ready. The code is on your screen.", capital(job))
            }
            (Spanish, Self::Ready { agent: None }) => {
                format!("{} lista. El código está en tu pantalla.", capital(job))
            }
            (English, Self::WrongCode) => format!("That is not the code for the {job}."),
            (Spanish, Self::WrongCode) => format!("Ese no es el código de la {job}."),
            (English, Self::Dropped) => format!("I dropped that {job}."),
            (Spanish, Self::Dropped) => format!("Descarté esa {job}."),
            (English, Self::CannotStart) => "I can't start that. Check the console.".into(),
            (Spanish, Self::CannotStart) => "No puedo empezar eso. Revisa la consola.".into(),
            (English, Self::Started { agent: Some(agent) }) => format!("The {agent} is on it."),
            (Spanish, Self::Started { agent: Some(agent) }) => format!("{} ya está en eso.", capital(agent)),
            (English, Self::Started { agent: None }) => format!("The {job} is under way."),
            (Spanish, Self::Started { agent: None }) => format!("La {job} está en marcha."),
            (English, Self::MaybeStarted) => format!("I don't know if the {job} started. Check the console."),
            (Spanish, Self::MaybeStarted) => format!("No sé si la {job} empezó. Revisa la consola."),
            (English, Self::NotStarted) => format!("The {job} did not start. Check the console."),
            (Spanish, Self::NotStarted) => format!("La {job} no empezó. Revisa la consola."),
            (English, Self::Unseen) => format!("I can't see how the {job} is going. Check the console."),
            (Spanish, Self::Unseen) => format!("No puedo ver cómo va la {job}. Revisa la consola."),
            (English, Self::Cancelling) => format!("Cancelling the {job}."),
            (Spanish, Self::Cancelling) => format!("Cancelo la {job}."),
            (English, Self::Done { agent, came }) => {
                let came = match came {
                    Came::Result(result) => result.clone(),
                    Came::Opened(what) => format!("It opened {what}."),
                    Came::Untold => "Check the console.".into(),
                };
                format!("{} is done. {came}", of(agent))
            }
            (Spanish, Self::Done { agent, came }) => {
                let came = match came {
                    Came::Result(result) => result.clone(),
                    Came::Opened(what) => format!("Resultado: {what}."),
                    Came::Untold => "Revisa la consola.".into(),
                };
                format!("{} terminó. {came}", of(agent))
            }
            (English, Self::OutOfBudget) => format!("The {job} ran out of budget."),
            (Spanish, Self::OutOfBudget) => format!("La {job} se quedó sin presupuesto."),
            (English, Self::Failed) => format!("The {job} failed. Check the console."),
            (Spanish, Self::Failed) => format!("La {job} falló. Revisa la consola."),
            (English, Self::Cancelled) => format!("The {job} is cancelled."),
            (Spanish, Self::Cancelled) => format!("La {job} está cancelada."),
            (English, Self::LetGo) => format!("I stopped following the {job}, but it may still be running."),
            (Spanish, Self::LetGo) => format!("Dejé de seguir la {job}, pero puede que siga en marcha."),
        }
    }
}

impl Note {
    pub fn text(&self, language: Language) -> String {
        let text = match (language, self) {
            (_, Self::At(step, None)) => step.words(language),
            (English, Self::At(step, Some((usd, max)))) => {
                return format!("{} · ${usd:.2} of ${max:.2}", step.words(language));
            }
            (Spanish, Self::At(step, Some((usd, max)))) => {
                return format!("{} · ${usd:.2} de ${max:.2}", step.words(language));
            }
            // As GitHub calls it.
            (_, Self::Opened(what)) => what,
            (_, Self::Working) => Step::Other.words(language),
            (English, Self::Starting) => "starting",
            (Spanish, Self::Starting) => "empezando",
            (English, Self::Unknown) => "not known now",
            (Spanish, Self::Unknown) => "ahora no se sabe",
            (English, Self::MaybeStarted) => "not sure it started",
            (Spanish, Self::MaybeStarted) => "quizás no empezó",
            (English, Self::NotStarted) => "did not start",
            (Spanish, Self::NotStarted) => "no empezó",
            (English, Self::Done) => "done",
            (Spanish, Self::Done) => "lista",
            (English, Self::OutOfBudget) => "out of budget",
            (Spanish, Self::OutOfBudget) => "sin presupuesto",
            (English, Self::Failed) => "failed",
            (Spanish, Self::Failed) => "falló",
            (English, Self::Cancelled) => "cancelled",
            (Spanish, Self::Cancelled) => "cancelada",
        };
        text.into()
    }
}

/// What is kept for later streams: how a job ended, and what it was.
pub(crate) fn remembered(language: Language, kind: Kind, agent: Option<&str>, ended: &str, goal: &str) -> String {
    let job = kind.called(language);
    match (language, agent) {
        (English, Some(agent)) => format!("{ended} The {job} for the {agent} was: {goal}"),
        (English, None) => format!("{ended} The {job} was: {goal}"),
        (Spanish, Some(agent)) => format!("{ended} La {job} para {agent} era: {goal}"),
        (Spanish, None) => format!("{ended} La {job} era: {goal}"),
    }
}
