//! What is said and shown about a job, in both languages. A line is in the language of whoever says
//! it, and the card in that of the main persona. Nothing here decides anything.

use crate::{cloud::Step, github::Missing, issue::Unfit, job::Kind, kit::Kit};
use pulse_settings::Language::{self, English, Spanish};

/// What a persona says about a job. Whatever others wrote in it has been through `Private`.
#[derive(Debug, PartialEq)]
pub(crate) enum Line {
    NotSetUp,
    TooLong,
    /// It is not known who or what. These can be sent.
    SayWho(Vec<String>),
    Missing(Missing),
    /// The issue that the host named is not handed over.
    Unfit(Unfit),
    SayWhat,
    /// Nothing under `[context]` is called so. The names could be too many to say.
    NoSuchName,
    /// No task has a pull request that more could be done on.
    NothingOpen,
    /// It is not the pull request of a task, so it is left alone.
    NotATasks(u64),
    /// The pull request of the task is merged or closed.
    PullOver {
        number: u64,
        merged: bool,
    },
    NothingLeftToday,
    CannotStart,
    Started {
        agent: Option<String>,
        /// The pull request that it goes on with.
        on: Option<u64>,
        goal: Option<String>,
    },
    /// It starts once others give back the money that is set aside for them.
    Waits {
        agent: String,
        goal: Option<String>,
    },
    /// It starts when the round on this pull request is over.
    WaitsFor(u64),
    MaybeStarted,
    NotStarted,
    Unseen,
    Cancelling,
    /// Nobody knows which of these to cancel: who does it, and what. There are `more` that are not named.
    WhichOne {
        some: Vec<(String, Option<String>)>,
        more: usize,
    },
    Done {
        agent: Option<String>,
        came: Came,
    },
    /// It reached its limit, and there is something on GitHub all the same.
    OutOfBudgetWith(String),
    OutOfBudget,
    Failed,
    Cancelled,
    LetGo,
    /// These pull requests were merged. There are `more` that are not named. Of a single one, what it was for.
    Merged {
        numbers: Vec<u64>,
        more: usize,
        goal: Option<String>,
    },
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

/// "12, 14 and 15", or "12, 14 and 3 more"
fn listed(numbers: &[u64], more: usize, and: &str, others: &str) -> String {
    let mut all: Vec<String> = numbers.iter().map(u64::to_string).collect();
    if more > 0 {
        all.push(format!("{more} {others}"));
    }
    let last = all.pop().unwrap_or_default();
    if all.is_empty() { last } else { format!("{} {and} {last}", all.join(", ")) }
}

impl Line {
    pub fn say_who(kit: &Kit) -> Self {
        Self::SayWho(kit.agents().keys().cloned().collect())
    }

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
            (English, Self::TooLong) => format!("That {job} is too long."),
            (Spanish, Self::TooLong) => format!("Esa {job} es demasiado larga."),
            (English, Self::SayWho(names)) => format!("Say who should do it, and what: {}.", names.join(", ")),
            (Spanish, Self::SayWho(names)) => format!("Di quién debe hacerlo, y qué: {}.", names.join(", ")),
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
            (English, Self::SayWhat) => format!("Say what the {job} is."),
            (Spanish, Self::SayWhat) => format!("Di cuál es la {job}."),
            (English, Self::NoSuchName) => "Nothing has that plus name, so I start nothing. Check the console.".into(),
            (Spanish, Self::NoSuchName) => "No hay nada con ese nombre, así que no empiezo. Revisa la consola.".into(),
            (English, Self::NothingOpen) => format!("There is no open {job}. Ask for a new one."),
            (Spanish, Self::NothingOpen) => format!("No hay ninguna {job} abierta. Pide una nueva."),
            (English, Self::NotATasks(number)) => {
                format!("Pull request {number} is not from one of my {job}s, so I leave it alone.")
            }
            (Spanish, Self::NotATasks(number)) => {
                format!("El pull request {number} no es de una {job} mía, así que no lo toco.")
            }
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
            (English, Self::CannotStart) => "I can't start that. Check the console.".into(),
            (Spanish, Self::CannotStart) => "No puedo empezar eso. Revisa la consola.".into(),
            (English, Self::Started { agent, on, goal }) => {
                let on = on.map_or_else(String::new, |on| format!(", on pull request {on}"));
                let who =
                    agent.as_ref().map_or(format!("The {job} is under way"), |agent| format!("The {agent} is on it"));
                format!("{who}{on}{}", repeated(goal))
            }
            (Spanish, Self::Started { agent, on, goal }) => {
                let on = on.map_or_else(String::new, |on| format!(", en el pull request {on}"));
                let who = agent
                    .as_ref()
                    .map_or(format!("La {job} está en marcha"), |agent| format!("{} ya está en eso", capital(agent)));
                format!("{who}{on}{}", repeated(goal))
            }
            (English, Self::Waits { agent, goal }) => format!(
                "Noted for the {agent}{} The rest of today's budget is set aside, so it starts when another {job} ends.",
                repeated(goal)
            ),
            (Spanish, Self::Waits { agent, goal }) => format!(
                "Anotado para {agent}{} El resto del presupuesto de hoy está apartado, así que empieza cuando termine otra {job}.",
                repeated(goal)
            ),
            (English, Self::WaitsFor(number)) => {
                format!("Noted. It starts when the round on pull request {number} is over.")
            }
            (Spanish, Self::WaitsFor(number)) => {
                format!("Anotado. Empieza cuando termine la ronda en el pull request {number}.")
            }
            (English, Self::MaybeStarted) => format!("I don't know if the {job} started. Check the console."),
            (Spanish, Self::MaybeStarted) => format!("No sé si la {job} empezó. Revisa la consola."),
            (English, Self::NotStarted) => format!("The {job} did not start. Check the console."),
            (Spanish, Self::NotStarted) => format!("La {job} no empezó. Revisa la consola."),
            (English, Self::Unseen) => format!("I can't see how the {job} is going. Check the console."),
            (Spanish, Self::Unseen) => format!("No puedo ver cómo va la {job}. Revisa la consola."),
            (English, Self::Cancelling) => format!("Cancelling the {job}."),
            (Spanish, Self::Cancelling) => format!("Cancelo la {job}."),
            (English, Self::WhichOne { some, more }) => {
                let more = if *more > 0 { format!(" and {more} more") } else { String::new() };
                format!("There are: {}{more}. Type cancel and which one, or cancel all {job}s.", named(some))
            }
            (Spanish, Self::WhichOne { some, more }) => {
                let more = if *more > 0 { format!(" y {more} más") } else { String::new() };
                format!("Están: {}{more}. Escribe cancel y cuál, o cancel todas.", named(some))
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
            (English, Self::OutOfBudgetWith(what)) => {
                format!("The {job} ran out of budget, but it opened {what}. It may not be finished.")
            }
            (Spanish, Self::OutOfBudgetWith(what)) => {
                format!("La {job} se quedó sin presupuesto, pero dejó esto: {what}. Puede que no esté terminado.")
            }
            (English, Self::OutOfBudget) => format!("The {job} ran out of budget."),
            (Spanish, Self::OutOfBudget) => format!("La {job} se quedó sin presupuesto."),
            (English, Self::Failed) => format!("The {job} failed. Check the console."),
            (Spanish, Self::Failed) => format!("La {job} falló. Revisa la consola."),
            (English, Self::Cancelled) => format!("The {job} is cancelled."),
            (Spanish, Self::Cancelled) => format!("La {job} está cancelada."),
            (English, Self::LetGo) => format!("I stopped following the {job}, but it may still be running."),
            (Spanish, Self::LetGo) => format!("Dejé de seguir la {job}, pero puede que siga en marcha."),
            (English, Self::Merged { numbers, more, goal }) => match (&numbers[..], more) {
                ([number], 0) => format!("It landed! Pull request {number} is merged{}", repeated(goal)),
                _ => format!("They landed! Pull requests {} are merged.", listed(numbers, *more, "and", "more")),
            },
            (Spanish, Self::Merged { numbers, more, goal }) => match (&numbers[..], more) {
                ([number], 0) => format!("¡Ya está dentro! El pull request {number} está fusionado{}", repeated(goal)),
                _ => {
                    format!("¡Ya están dentro! Pull requests fusionados: {}.", listed(numbers, *more, "y", "más"))
                }
            },
        }
    }
}

impl Note {
    /// How a job ended, in a word or two for the memory.
    pub fn ending(&self, may_run: bool) -> &'static str {
        match self {
            _ if may_run => "not followed any more, may still run",
            Self::Done | Self::Opened(_) => "done",
            Self::NotStarted => "did not start",
            Self::OutOfBudget => "out of budget",
            Self::Cancelled => "cancelled",
            _ => "failed",
        }
    }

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
                for language in [English, Spanish] {
                    let line = Line::Started { agent: agent.clone(), on: Some(1234), goal: goal.clone() };
                    let text = line.text(language, kind);
                    assert!(text.chars().count() <= 200 && !text.contains("…."), "{text}");
                }
            }
        }
    }

    #[test]
    fn what_was_merged_together_is_one_line() {
        let merged = |numbers: &[u64], more, goal: Option<&str>| {
            let line = Line::Merged { numbers: numbers.into(), more, goal: goal.map(String::from) };
            [English, Spanish].map(|language| line.text(language, TASK))
        };
        let one = merged(&[12], 0, Some("fix the readme"));
        assert_eq!(one[0], "It landed! Pull request 12 is merged: fix the readme.");
        assert_eq!(one[1], "¡Ya está dentro! El pull request 12 está fusionado: fix the readme.");
        assert_eq!(merged(&[12, 14], 0, None)[0], "They landed! Pull requests 12 and 14 are merged.");
        let many = merged(&[12, 14, 15], 4, None);
        assert_eq!(many[0], "They landed! Pull requests 12, 14, 15 and 4 more are merged.");
        assert_eq!(many[1], "¡Ya están dentro! Pull requests fusionados: 12, 14, 15 y 4 más.");
    }

    #[test]
    fn a_goal_ends_the_sentence_as_it_was_said() {
        let started = |goal: &str| {
            Line::Started { agent: Some("coder".into()), on: None, goal: Some(goal.into()) }.text(English, SESSION)
        };
        assert_eq!(started("add a dark theme."), "The coder is on it: add a dark theme.");
        assert_eq!(started("why does it fail?"), "The coder is on it: why does it fail?");
        assert_eq!(started("..."), "The coder is on it.");
    }
}
