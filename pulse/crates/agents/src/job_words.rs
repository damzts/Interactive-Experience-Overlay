//! What is said and shown about a job, in both languages. A line is in the language of whoever says
//! it, and the card in that of the main persona. Nothing here decides anything.

use crate::{cloud::Step, github::Missing, issue::Unfit, job::Kind};
use pulse_settings::Language::{self, English, Spanish};

/// What a persona says about a job. Whatever others wrote in it has been through `Private`.
#[derive(Debug, PartialEq)]
pub(crate) enum Line {
    NotSetUp,
    Busy,
    TooLong,
    /// Neither who nor what is known. These can be sent.
    SayWho(Vec<String>),
    /// What is to be done is known, so a name is enough.
    Who(Vec<String>),
    Missing(Missing),
    /// There is no idea of today that could be handed over.
    NoIdea,
    /// The issue that the host named is not handed over.
    Unfit(Unfit),
    SayWhat,
    /// No task has a pull request that more could be done on.
    NothingOpen,
    /// The pull request of the task is merged or closed.
    PullOver {
        number: u64,
        merged: bool,
    },
    NothingLeftToday,
    /// It waits for its code.
    Ready {
        agent: Option<String>,
        goal: Option<String>,
    },
    WrongCode,
    Dropped,
    CannotStart,
    Started {
        agent: Option<String>,
        goal: Option<String>,
    },
    /// It was confirmed, and starts once there is room.
    Waits {
        agent: String,
        goal: Option<String>,
    },
    MaybeStarted,
    NotStarted,
    Unseen,
    Cancelling,
    /// Nobody knows which of these to cancel: who does it, and what.
    WhichOne(Vec<(String, Option<String>)>),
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

/// What was understood, to end a sentence with. Nothing if it is not to be repeated.
fn repeated(goal: &Option<String>) -> String {
    let goal = goal.as_deref().map(|goal| goal.trim_end_matches(['.', ' '])).filter(|goal| !goal.is_empty());
    match goal {
        Some(goal) if goal.ends_with(['…', '!', '?']) => format!(": {goal}"),
        Some(goal) => format!(": {goal}."),
        None => ".".into(),
    }
}

/// "coder (fix the readme), reviewer"
fn named(all: &[(String, Option<String>)]) -> String {
    let one = |(agent, goal): &(String, Option<String>)| match goal {
        Some(goal) => format!("{agent} ({})", goal.trim_end_matches(['.', ' '])),
        None => agent.clone(),
    };
    all.iter().map(one).collect::<Vec<_>>().join(", ")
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
            (English, Self::Who(names)) => format!("Who should do it: {}?", names.join(", ")),
            (Spanish, Self::Who(names)) => format!("¿Quién debe hacerlo: {}?", names.join(", ")),
            (English, Self::Missing(Missing::Token)) => "GitHub does not accept the token. Check the console.".into(),
            (Spanish, Self::Missing(Missing::Token)) => "GitHub no acepta el token. Revisa la consola.".into(),
            (English, Self::Missing(Missing::Repo)) => "GitHub can't find the repository. Check the console.".into(),
            (Spanish, Self::Missing(Missing::Repo)) => "GitHub no encuentra el repositorio. Revisa la consola.".into(),
            (English, Self::Missing(Missing::Base)) => "The base branch is not on GitHub. Check the console.".into(),
            (Spanish, Self::Missing(Missing::Base)) => "La rama base no está en GitHub. Revisa la consola.".into(),
            (English, Self::Missing(Missing::Protection)) => {
                "Careful, GitHub does not protect the base branch. Check the console.".into()
            }
            (Spanish, Self::Missing(Missing::Protection)) => {
                "Ojo, GitHub no protege la rama base. Revisa la consola.".into()
            }
            (English, Self::Unfit(unfit)) => match unfit {
                Unfit::Nothing(number) => format!("There is no issue {number}."),
                Unfit::PullRequest(number) => format!("Number {number} is a pull request, not an issue."),
                Unfit::NotOwners(number) => {
                    format!("I won't pass on issue {number}. Not all of it is by the owner of the repository.")
                }
                Unfit::TooLong(number) => format!("Issue {number} is too long."),
                Unfit::Unread(number) => format!("I can't read issue {number}. Check the console."),
                Unfit::Several => "Only one issue at a time, please.".into(),
            },
            (Spanish, Self::Unfit(unfit)) => match unfit {
                Unfit::Nothing(number) => format!("No existe el issue {number}."),
                Unfit::PullRequest(number) => format!("El número {number} es un pull request, no un issue."),
                Unfit::NotOwners(number) => {
                    format!("No voy a pasar el issue {number}. No todo lo escribió quien tiene el repositorio.")
                }
                Unfit::TooLong(number) => format!("El issue {number} es demasiado largo."),
                Unfit::Unread(number) => format!("No puedo leer el issue {number}. Revisa la consola."),
                Unfit::Several => "Solo un issue a la vez, por favor.".into(),
            },
            (English, Self::NoIdea) => "I have no idea from today that I could hand over.".into(),
            (Spanish, Self::NoIdea) => "Hoy no tengo ninguna idea que pueda pasar.".into(),
            (English, Self::SayWhat) => format!("Say what the {job} is."),
            (Spanish, Self::SayWhat) => format!("Di cuál es la {job}."),
            (English, Self::NothingOpen) => format!("There is no open {job}. Ask for a new one."),
            (Spanish, Self::NothingOpen) => format!("No hay ninguna {job} abierta. Pide una nueva."),
            (English, Self::PullOver { number, merged }) => {
                let over = if *merged { "merged" } else { "closed" };
                format!("Pull request {number} is already {over}. Ask for a new {job}.")
            }
            (Spanish, Self::PullOver { number, merged }) => {
                let over = if *merged { "fusionado" } else { "cerrado" };
                format!("El pull request {number} ya está {over}. Pide una nueva {job}.")
            }
            (English, Self::NothingLeftToday) => format!("The {job} budget for today is used up."),
            (Spanish, Self::NothingLeftToday) => format!("Se acabó el presupuesto de hoy para otra {job}."),
            (English, Self::Ready { agent: Some(agent), goal }) => {
                format!("{} ready for the {agent}{} The code is on your screen.", capital(job), repeated(goal))
            }
            (Spanish, Self::Ready { agent: Some(agent), goal }) => {
                format!("{} lista para {agent}{} El código está en tu pantalla.", capital(job), repeated(goal))
            }
            (English, Self::Ready { agent: None, goal }) => {
                format!("{} ready{} The code is on your screen.", capital(job), repeated(goal))
            }
            (Spanish, Self::Ready { agent: None, goal }) => {
                format!("{} lista{} El código está en tu pantalla.", capital(job), repeated(goal))
            }
            (English, Self::WrongCode) => format!("That is not the code for the {job}."),
            (Spanish, Self::WrongCode) => format!("Ese no es el código de la {job}."),
            (English, Self::Dropped) => format!("I dropped that {job}."),
            (Spanish, Self::Dropped) => format!("Descarté esa {job}."),
            (English, Self::CannotStart) => "I can't start that. Check the console.".into(),
            (Spanish, Self::CannotStart) => "No puedo empezar eso. Revisa la consola.".into(),
            (English, Self::Started { agent: Some(agent), goal }) => format!("The {agent} is on it{}", repeated(goal)),
            (Spanish, Self::Started { agent: Some(agent), goal }) => {
                format!("{} ya está en eso{}", capital(agent), repeated(goal))
            }
            (English, Self::Started { agent: None, goal }) => format!("The {job} is under way{}", repeated(goal)),
            (Spanish, Self::Started { agent: None, goal }) => format!("La {job} está en marcha{}", repeated(goal)),
            (English, Self::Waits { agent, goal }) => {
                format!("Noted for the {agent}{} It starts when another {job} ends.", repeated(goal))
            }
            (Spanish, Self::Waits { agent, goal }) => {
                format!("Anotado para {agent}{} Empieza cuando termine otra {job}.", repeated(goal))
            }
            (English, Self::MaybeStarted) => format!("I don't know if the {job} started. Check the console."),
            (Spanish, Self::MaybeStarted) => format!("No sé si la {job} empezó. Revisa la consola."),
            (English, Self::NotStarted) => format!("The {job} did not start. Check the console."),
            (Spanish, Self::NotStarted) => format!("La {job} no empezó. Revisa la consola."),
            (English, Self::Unseen) => format!("I can't see how the {job} is going. Check the console."),
            (Spanish, Self::Unseen) => format!("No puedo ver cómo va la {job}. Revisa la consola."),
            (English, Self::Cancelling) => format!("Cancelling the {job}."),
            (Spanish, Self::Cancelling) => format!("Cancelo la {job}."),
            (English, Self::WhichOne(all)) => {
                format!("There are: {}. Type cancel and which one, or cancel all {job}s.", named(all))
            }
            (Spanish, Self::WhichOne(all)) => {
                format!("Están: {}. Escribe cancel y cuál, o cancel todas.", named(all))
            }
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
    /// How much of its limit a job has used, from 0 to 1, if that is known.
    pub fn used(&self) -> Option<f64> {
        match self {
            Self::At(_, Some((usd, max))) if *max > 0.0 => Some((usd / max).clamp(0.0, 1.0)),
            _ => None,
        }
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::{REPEATED_CHARS, SESSION, TASK};

    /// The mouth drops a line over 200.
    #[test]
    fn the_longest_goal_fits_in_a_line_with_the_longest_name() {
        for goal in ["x".repeat(REPEATED_CHARS), "x".repeat(REPEATED_CHARS - 1) + "…"] {
            for (kind, agent) in [(SESSION, Some("a".repeat(20))), (TASK, None)] {
                let (agent, goal) = (agent.clone(), Some(goal.clone()));
                for line in [Line::Ready { agent: agent.clone(), goal: goal.clone() }, Line::Started { agent, goal }] {
                    for language in [English, Spanish] {
                        let text = line.text(language, kind);
                        assert!(text.chars().count() <= 200 && !text.contains("…."), "{text}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_goal_ends_the_sentence_as_it_was_said() {
        let started =
            |goal: &str| Line::Started { agent: Some("coder".into()), goal: Some(goal.into()) }.text(English, SESSION);
        assert_eq!(started("add a dark theme."), "The coder is on it: add a dark theme.");
        assert_eq!(started("why does it fail?"), "The coder is on it: why does it fail?");
        assert_eq!(started("..."), "The coder is on it.");
    }
}
