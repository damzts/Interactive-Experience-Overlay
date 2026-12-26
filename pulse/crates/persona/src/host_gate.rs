//! Turns what the host types or says into `host.cmd`. Everyone else's chat stays data.

use pulse_link::{Grant, Node, Out};
use pulse_settings::{
    Language,
    cast::Cast,
    effects::Effect,
    themes,
    when::one_day,
    words::{THAT_ONE, fold, politely, sound},
};
use pulse_wire::{
    Signal,
    host::{self, Cmd, Command, Heard},
    twitch::{self, Chat},
    world::{self, Ask, By},
};
use serde_json::json;

/// Spoken lines longer than this are a mic left open, not somebody talking to her. A session or a
/// task may have 1,000, and needs a few words before it.
const MAX_SPOKEN: usize = 1_100;

/// Words that may come before her name, in English and Spanish, as recognizers spell them.
const GREETINGS: [&str; 12] = ["hey", "hi", "hello", "ok", "okay", "hola", "oye", "ey", "oy", "y", "e", "and"];

/// What other parts call their things, which the gate knows only as data.
#[derive(Debug, Clone, Default)]
pub struct Names {
    /// What the host may bring to the world.
    pub effects: Vec<Effect>,
    /// Whom a session can be given to. Each is one word in small letters.
    pub agents: Vec<String>,
    /// Whether they can put their heads together. If not, "what do you all think?" is talk.
    pub huddle: bool,
}

/// Who a line is for, and what is left of it.
#[derive(Debug, PartialEq)]
struct Meant {
    /// The id of a persona, or nobody if the line named none.
    pub to: Option<String>,
    pub text: String,
}

/// Who the host spoke to: the one whose name starts the line, or else ends it. Greetings may come
/// first, and a name at the start is left out. A line that names nobody is for one of them only if
/// it is `free`, as when a key is held.
fn meant_for(text: &str, free: bool, cast: &Cast) -> Option<Meant> {
    match called(text, cast) {
        Some((meant, _)) => Some(meant),
        None => free.then(|| Meant { to: None, text: text.into() }),
    }
}

/// Who is named, and whether the name came first.
fn called(text: &str, cast: &Cast) -> Option<(Meant, bool)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let heard: Vec<String> = words.iter().map(|word| fold(word)).collect();
    // As it is written, and only then as it sounds, so that Cas is not taken for Kaz if both are here.
    named(&words, &heard, cast, false).or_else(|| named(&words, &heard, cast, true))
}

/// A name may be heard as this many words more than it has, like "con oa".
const SPLIT: usize = 2;
/// A shorter name sounds like too many other words.
const LEAST_SOUND: usize = 3;

fn named(words: &[&str], heard: &[String], cast: &Cast, by_sound: bool) -> Option<(Meant, bool)> {
    let how = |word: &str| if by_sound { sound(word) } else { word.to_string() };
    let hello = heard.iter().take_while(|w| GREETINGS.contains(&w.as_str())).count();
    let of = |name: &str| (name.split_whitespace().count(), how(&fold(name)));
    let mut names: Vec<(&str, (usize, String))> =
        cast.personas().iter().flat_map(|who| who.called().map(move |name| (who.id.as_str(), of(name)))).collect();
    if by_sound {
        // What was misheard is no name: "ee" for Ene would make "eh" one.
        names =
            cast.personas().iter().flat_map(|who| who.named().map(move |name| (who.id.as_str(), of(name)))).collect();
        names.retain(|(_, (_, name))| name.chars().count() >= LEAST_SOUND);
    }
    names.retain(|(_, (_, name))| !name.is_empty());
    // The longest first, so that "Ana María" is not taken for "Ana".
    names.sort_by_key(|(_, (count, _))| std::cmp::Reverse(*count));
    let is = |part: Option<&[String]>, name: &str| part.is_some_and(|part| how(&part.concat()) == name);
    // From each greeting on, because a name can start like one: "e and e". Gives where the rest starts.
    let starts = |(count, name): &(usize, String)| {
        let lengths = || (1..=count + SPLIT).rev();
        (0..=hello).find_map(|at| lengths().map(|n| at + n).find(|end| is(heard.get(at..*end), name)))
    };
    // Everybody's name at the start comes before anybody's at the end: "Ana, do you like Kaz?"
    if let Some((to, end)) = names.iter().find_map(|(to, name)| Some((to, starts(name)?))) {
        let rest = words[end..].join(" ");
        // Only a name is still something to answer.
        let text = if rest.is_empty() { words.join(" ") } else { rest };
        return Some((Meant { to: Some(to.to_string()), text }, true));
    }
    let ends = |(count, name): &(usize, String)| {
        (1..=count + SPLIT).any(|n| is(heard.len().checked_sub(n).and_then(|at| heard.get(at..)), name))
    };
    let (to, _) = names.iter().find(|(_, name)| ends(name))?;
    Some((Meant { to: Some(to.to_string()), text: words.join(" ") }, false))
}

/// What becomes of the words after a phrase.
enum Rest {
    /// There must be none. The command gets these words instead.
    Fixed(&'static str),
    /// They go with the command, if they fit it.
    Told(fn(&str) -> bool),
}
use Rest::{Fixed, Told};

fn any(_: &str) -> bool {
    true
}

/// Digits and nothing else, so "confirm my order" stays talk.
fn code(rest: &str) -> bool {
    !rest.chars().any(char::is_alphabetic) && rest.chars().any(|c| c.is_ascii_digit())
}

fn theme(rest: &str) -> bool {
    themes::named(rest).is_some()
}

/// One day and nothing else, so "forget the boss" stays talk.
fn day(rest: &str) -> bool {
    one_day(rest, chrono::Local::now().date_naive()).is_some()
}

/// Something to keep. "Remember that time we lost?" asks and does not tell.
fn fact(rest: &str) -> bool {
    const TIMES: [&str; 14] = [
        "time", "day", "night", "stream", "game", "one", "week", "guy", "vez", "dia", "noche", "tarde", "semana",
        "juego",
    ];
    let first = rest.split_whitespace().map(fold).find(|word| !word.is_empty());
    !rest.trim_end().ends_with('?') && first.is_some_and(|word| !TIMES.contains(&word.as_str()))
}

/// Everything that is a command when it is said: the command, what goes with it, and the phrases for
/// it in English and Spanish. The phrases have no capitals, accents or punctuation, see [`fold`].
#[rustfmt::skip]
const PHRASES: &[(Command, Rest, &[&str])] = &[
    (Command::Shush, Fixed(""), &[
        "shush", "be quiet", "stop talking",
        "callate", "callate ya", "ya callate", "silencio", "guarda silencio", "deja de hablar", "para de hablar",
    ]),
    (Command::Clear, Fixed(""), &[
        "clear chat", "clear the screen",
        "limpia el chat", "borra el chat", "limpia la pantalla", "borra la pantalla",
    ]),
    (Command::Read, Fixed(""), &["read chat", "lee el chat"]),
    (Command::Digest, Fixed(""), &["chat recap", "resumen del chat", "resume el chat"]),
    (Command::Forget, Fixed(""), &["forget everything", "olvida todo", "olvidalo todo"]),
    (Command::Forget, Told(day), &["forget", "olvida", "olvidate"]),
    (Command::Remember, Told(fact), &["remember that", "recuerda que", "acuerdate de que", "acuerdate que"]),
    (Command::Tidy, Fixed(""), &[
        "tidy up", "tidy your notes", "tidy up your notes",
        "ordena tus notas", "ordena las notas", "ordena tus recuerdos",
    ]),
    (Command::Huddle, Fixed(""), &[
        "what do you all think", "what do yall think", "what do you guys think", "put your heads together",
        "talk to each other",
        "que piensan", "que piensan ustedes", "que piensan todos", "que opinan", "que opinan ustedes", "que opinan todos",
        "que pensais", "que opinais", "hablen entre ustedes", "hablad entre vosotros",
    ]),
    (Command::Huddle, Told(any), &[
        "what do you all think of", "what do you all think about", "what do yall think of", "what do yall think about",
        "what do you guys think of", "what do you guys think about", "put your heads together about",
        "talk to each other about",
        "que piensan de", "que piensan sobre", "que piensan ustedes de", "que piensan ustedes sobre",
        "que opinan de", "que opinan sobre", "que opinan ustedes de", "que opinan ustedes sobre",
        "que pensais de", "que pensais sobre", "que opinais de", "que opinais sobre",
        "hablen entre ustedes de", "hablen entre ustedes sobre", "hablad entre vosotros de", "hablad entre vosotros sobre",
    ]),
    (Command::Vote, Fixed(""), &["start a vote", "empieza una votacion", "inicia una votacion", "abre una votacion"]),
    (Command::Vote, Fixed("weather"), &["vote on the weather", "voten el clima", "voten por el clima", "votad el clima"]),
    (Command::Vote, Fixed("theme"), &["vote on the theme", "voten el tema", "voten por el tema", "votad el tema"]),
    (Command::Now, Fixed(""), &["now playing", "now playing nothing", "ahora jugando", "ahora jugando nada", "ahora jugando a nada"]),
    (Command::Now, Told(any), &["now playing", "ahora jugando", "ahora jugando a"]),
    (Command::Theme, Told(theme), &["theme", "tema"]),
    (Command::Say, Told(any), &["say", "di"]),
    // Recognizers write "cesión" for "sesión", and "en cargo" for "encargo".
    (Command::Session, Told(any), &[
        "session for the", "the session for the", "new session", "job for the", "the job for the",
        "sesion para el", "sesion para la", "cesion para el", "cesion para la", "nueva sesion", "nueva cesion",
        "encargo", "en cargo", "recado",
    ]),
    (Command::Task, Told(any), &["new task", "nueva tarea"]),
    (Command::Round, Told(any), &["on the task", "en la tarea"]),
    (Command::Confirm, Told(code), &["confirm", "confirma", "confirmo"]),
    (Command::Cancel, Fixed("session"), &[
        "cancel session", "cancel the session", "cancel the job",
        "cancela sesion", "cancela la sesion", "cancel la sesion", "cancel a la sesion", "cancela la cesion",
        "cancela encargo", "cancela el encargo", "cancel el encargo", "cancela en cargo", "cancela el en cargo",
        "cancela recado", "cancela el recado",
    ]),
    (Command::Cancel, Fixed("all sessions"), &[
        "cancel all sessions", "cancel all the sessions", "cancel every session", "cancel all jobs", "cancel all the jobs",
        "cancela todas las sesiones", "cancela todas las cesiones", "cancela todos los encargos",
        "cancela todos los recados",
    ]),
    (Command::Cancel, Fixed("task"), &[
        "cancel task", "cancel the task", "cancela tarea", "cancela la tarea", "cancel la tarea", "cancel a la tarea",
    ]),
];

/// The words for a session, which recognizers write in many ways, and those that they write well.
const SESSION_WORDS: [&str; 2] = ["session", "sesion"];
const JOB_WORDS: [&str; 3] = ["job", "encargo", "recado"];
const ARTICLES: [&str; 7] = ["the", "a", "el", "la", "un", "una", "al"];
/// What may stand between such a word and the name of an agent.
const FOR: [&[&str]; 8] =
    [&["for", "the"], &["for", "a"], &["for"], &["para", "el"], &["para", "la"], &["para"], &["al"], &[]];

/// How many letters have to change to make one word of the other.
fn distance(a: &str, b: &str) -> usize {
    let first = (0..=b.chars().count()).collect::<Vec<_>>();
    let last = a.chars().enumerate().fold(first, |above, (i, a)| {
        let mut row = vec![i + 1];
        for (j, b) in b.chars().enumerate() {
            let changed = above[j] + usize::from(a != b);
            row.push(changed.min(above[j + 1] + 1).min(row[j] + 1));
        }
        row
    });
    last[last.len() - 1]
}

/// The agent that this word is. A letter more is a mishearing, as in "codera".
fn agent<'a>(word: &str, agents: &'a [String]) -> Option<&'a String> {
    let close = |name: &str| word.strip_prefix(name).is_some_and(|more| more.chars().count() < 2);
    agents.iter().find(|name| fold(name) == word).or_else(|| agents.iter().find(|name| close(&fold(name))))
}

/// A session for an agent that is named: "session coder, ...", "sesión para el coder, ...". Because a
/// name follows, the word for a session may be misheard, as in "section" and "se sion".
fn session_for(words: &[&str], heard: &[&str], agents: &[String]) -> Option<String> {
    let close = |word: &str| SESSION_WORDS.iter().any(|session| distance(word, session) <= 2);
    let start = usize::from(heard.first().is_some_and(|word| ARTICLES.contains(word)));
    let one = heard.get(start).is_some_and(|word| close(word) || JOB_WORDS.contains(word));
    let two = heard.get(start..start + 2).is_some_and(|two| close(&two.concat()));
    let ends = [one.then_some(start + 1), two.then_some(start + 2)];
    for end in ends.into_iter().flatten() {
        for between in FOR.iter().filter(|between| heard[end..].starts_with(between)) {
            let at = end + between.len();
            let Some(name) = heard.get(at).and_then(|word| agent(word, agents)) else { continue };
            let goal = words[at + 1..].join(" ");
            return Some(if goal.is_empty() { name.clone() } else { format!("{name}, {goal}") });
        }
    }
    None
}

/// "Cancel the coder's job", "cancela la sesión sobre el readme": one session of several. It has to name an agent, or say what the
/// session is about, and nothing else may be in it.
fn cancel_one(heard: &[&str], agents: &[String]) -> Option<String> {
    let said = politely(heard);
    let said = said.strip_prefix(&["cancel"]).or(said.strip_prefix(&["cancela"]))?;
    let about = said.iter().position(|word| ["about", "sobre"].contains(word)).unwrap_or(said.len());
    let (mut who, mut is_session) = (None, false);
    for word in &said[..about] {
        if SESSION_WORDS.contains(word) || JOB_WORDS.contains(word) || *word == "cesion" {
            is_session = true;
        } else if !ARTICLES.contains(word) && !["for", "para", "de", "del"].contains(word) {
            // "The coder's" has lost its mark here.
            who = Some(agent(word, agents)?);
        }
    }
    let goal = said.get(about + 1..).unwrap_or_default();
    if who.is_none() && (!is_session || goal.is_empty()) {
        return None;
    }
    let words = ["session"].into_iter().chain(who.map(String::as_str)).chain(goal.iter().copied());
    Some(words.collect::<Vec<_>>().join(" "))
}

/// A line that is nothing but the name of an agent, which answers who should do it.
fn only_agent<'a>(heard: &[&str], agents: &'a [String]) -> Option<&'a String> {
    let heard = politely(heard);
    let heard = heard.strip_prefix(&["for"]).or(heard.strip_prefix(&["para"])).unwrap_or(heard);
    match heard {
        [name] => agent(name, agents),
        [article, name] if ARTICLES.contains(article) => agent(name, agents),
        _ => None,
    }
}

/// Behind these comes the name of an agent.
const GIVE_IT: [&str; 14] = [
    "give that one to",
    "give that idea to",
    "give that to",
    "hand that one to",
    "hand that idea to",
    "hand that to",
    "dale esa",
    "dale esa idea",
    "pasale esa",
    "pasale esa idea",
    "dale esa a",
    "dale esa idea a",
    "pasale esa a",
    "pasale esa idea a",
];

/// "Do that one", or "give that one to the coder", with the agent.
fn idea_for(heard: &[&str], agents: &[String]) -> Option<String> {
    let said = politely(heard).join(" ");
    // Alone these say too little to be a command.
    if THAT_ONE.contains(&said.as_str()) && !["that one", "that idea", "esa", "esa idea"].contains(&said.as_str()) {
        return Some(String::new());
    }
    GIVE_IT.iter().find_map(|give| {
        let give: Vec<&str> = give.split(' ').collect();
        only_agent(heard.strip_prefix(give.as_slice())?, agents).cloned()
    })
}

/// What the host said into the mic. A phrase of the table is that command, and anything else is
/// talk for her to answer. Nothing here does more than a typed command could, and the worst a
/// misheard word does is one of these.
fn spoken(text: &str, names: &Names) -> Option<Cmd> {
    let text = text.trim();
    if !text.chars().any(char::is_alphanumeric) {
        return None;
    }
    let length = text.chars().count();
    if length > MAX_SPOKEN {
        tracing::warn!(length, most = MAX_SPOKEN, "what you said to her was too long, so she did nothing");
        return None;
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    // "¡Cállate!" is one word, and a lone "-" is none.
    let heard: Vec<String> = words.iter().map(|w| fold(w)).collect();
    let is = |phrase: &str| phrase.split_whitespace().map(fold).eq(heard.iter().cloned());
    if let Some(effect) = names.effects.iter().find(|effect| effect.phrases().any(is)) {
        return Some(Cmd { cmd: Command::Effect, args: effect.name.clone(), to: None });
    }
    let heard: Vec<&str> = heard.iter().map(String::as_str).collect();
    let ideas = names.huddle && !names.agents.is_empty();
    if let Some(args) = idea_for(&heard, &names.agents).filter(|_| ideas) {
        return Some(Cmd { cmd: Command::Idea, args, to: None });
    }
    if let Some(args) = session_for(&words, &heard, &names.agents) {
        return Some(Cmd { cmd: Command::Session, args, to: None });
    }
    if let Some(args) = cancel_one(&heard, &names.agents) {
        return Some(Cmd { cmd: Command::Cancel, args, to: None });
    }
    let mut best: Option<((bool, usize), Cmd)> = None;
    for (cmd, rest, phrases) in PHRASES.iter().filter(|(cmd, ..)| *cmd != Command::Huddle || names.huddle) {
        for phrase in *phrases {
            let phrase: Vec<&str> = phrase.split(' ').collect();
            if heard.len() < phrase.len() || heard.iter().zip(&phrase).any(|(h, p)| h != p) {
                continue;
            }
            let after = words[phrase.len()..].join(" ");
            let args = match rest {
                Fixed(args) if after.is_empty() => args.to_string(),
                Told(fits) if !after.is_empty() && fits(&after) => after,
                _ => continue,
            };
            // The whole line goes before a start of it, and a longer start before a shorter one.
            let rank = (matches!(rest, Fixed(_)), phrase.len());
            if best.as_ref().is_none_or(|(than, _)| rank > *than) {
                best = Some((rank, Cmd { cmd: cmd.clone(), args, to: None }));
            }
        }
    }
    let other = || match only_agent(&heard, &names.agents) {
        Some(name) => Cmd { cmd: Command::Session, args: name.clone(), to: None },
        None => Cmd { cmd: Command::Talk, args: text.into(), to: None },
    };
    Some(best.map_or_else(other, |(_, cmd)| cmd))
}

/// The effect with this name, in any of the languages: `!effect rain`, `!effect lluvia`.
fn effect<'a>(name: &str, effects: &'a [Effect]) -> Option<&'a Effect> {
    let folded = |text: &str| text.split_whitespace().map(fold).collect::<Vec<_>>();
    let named = |effect: &Effect| {
        [&effect.name, effect.called(Language::English), effect.called(Language::Spanish)]
            .iter()
            .any(|called| folded(called) == folded(name))
    };
    effects.iter().find(|effect| named(effect))
}

/// What a line from the mic asks for, and of whom. Nothing if it is for nobody here.
fn asked(text: &str, free: bool, cast: &Cast, names: &Names) -> Option<Cmd> {
    let Meant { to, text } = meant_for(text, free, cast)?;
    Some(Cmd { to, ..spoken(&text, names)? })
}

/// As [`asked`], for a sentence that may have been cut into recordings. It is for whoever is named
/// first at the start of one of them, because a name can follow a breath: "... anyway. Ana, shush".
fn asked_in(heard: &Heard, free: bool, cast: &Cast, names: &Names) -> Option<Cmd> {
    if heard.more {
        return None;
    }
    let parts: Vec<&str> = heard.before.iter().chain([&heard.text]).map(|part| part.trim()).collect();
    let from = parts.iter().position(|part| called(part, cast).is_some_and(|(_, first)| first)).unwrap_or(0);
    asked(parts[from..].join(" ").trim(), free, cast, names)
}

/// The host is the broadcaster, or the configured `user_id`. Never a login: it can be renamed.
pub fn is_host(chat: &Chat, host_id: Option<&str>) -> bool {
    chat.badges.iter().any(|b| b == "broadcaster") || host_id.is_some_and(|id| !id.is_empty() && id == chat.user_id)
}

fn command(chat: &Chat, host_id: Option<&str>) -> Option<Cmd> {
    typed(chat).filter(|_| is_host(chat, host_id))
}

/// The name of an effect that a viewer typed, as it is in the list. `effects` are those open to viewers.
pub fn wish<'a>(chat: &Chat, host_id: Option<&str>, effects: &'a [Effect]) -> Option<&'a Effect> {
    let cmd = typed(chat).filter(|cmd| cmd.cmd == Command::Effect && !is_host(chat, host_id))?;
    effect(&cmd.args, effects)
}

/// A command as anybody could type it.
fn typed(chat: &Chat) -> Option<Cmd> {
    let line = chat.text.strip_prefix('!')?;
    let (name, args) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let named = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let cmd = Cmd { cmd: Command::named(&name.to_ascii_lowercase()), args: args.trim().into(), to: None };
    named.then_some(cmd)
}

pub struct HostGate {
    host_id: Option<String>,
    cast: Cast,
    /// Whether a line from an open mic must name somebody. If not, the main persona gets it.
    needs_name: bool,
    names: Names,
}

impl HostGate {
    pub fn new(host_id: Option<String>, cast: Cast, needs_name: bool) -> Self {
        Self { host_id, cast, needs_name, names: Names::default() }
    }

    /// What the host can name besides the personas.
    pub fn knowing(self, names: Names) -> Self {
        Self { names, ..self }
    }
}

impl Node for HostGate {
    const WHO: &str = "host-gate";
    const MAY: Grant = Grant { say: &[host::CMD, world::ASK], hear: &[twitch::CHAT, host::HEARD], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let cmd = if sig.topic == host::HEARD {
            let heard = sig.read::<Heard>();
            heard.and_then(|h| asked_in(&h, h.held || !self.needs_name, &self.cast, &self.names))
        } else {
            let typed = sig.read().and_then(|chat| command(&chat, self.host_id.as_deref()));
            // `!talk Kaz, hi` is for Kaz, as it would be aloud.
            typed.map(|cmd| match meant_for(&cmd.args, true, &self.cast) {
                Some(Meant { to, text }) if cmd.cmd == Command::Talk => Cmd { args: text, to, ..cmd },
                // `!cancel coder` is about a session, and leaves a task alone.
                _ if cmd.cmd == Command::Cancel && self.names.agents.contains(&cmd.args.to_lowercase()) => {
                    Cmd { args: format!("session {}", cmd.args), ..cmd }
                }
                _ => cmd,
            })
        };
        let Some(cmd) = cmd else { return };
        out.say(host::CMD, json!(cmd));
        if cmd.cmd == Command::Effect {
            match effect(&cmd.args, &self.names.effects) {
                Some(effect) => {
                    out.say(world::ASK, json!(Ask { effect: effect.name.clone(), by: By::Host, size: None }))
                }
                None => {
                    let names: Vec<_> = self.names.effects.iter().map(|effect| effect.name.as_str()).collect();
                    tracing::warn!("you cannot bring such an effect. Those you can: {}", names.join(", "));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_settings::{
        cast::{Persona, Shared},
        effects,
        words::that_one,
    };

    fn names(agents: &[&str]) -> Names {
        Names {
            effects: effects::all().to_vec(),
            agents: agents.iter().map(|name| name.to_string()).collect(),
            huddle: true,
        }
    }

    fn spoken(text: &str) -> Option<Cmd> {
        super::spoken(text, &names(&[]))
    }

    fn asked(text: &str, free: bool, cast: &Cast) -> Option<Cmd> {
        super::asked(text, free, cast, &names(&[]))
    }

    /// Each with its id and every spelling of its name. The first is the main one.
    fn cast(of: &[(&str, &[&str])]) -> Cast {
        let main = Some(of[0].0.to_string());
        let personas = of.iter().map(|(id, called)| Persona {
            heard_as: called[1..].iter().map(|name| name.to_string()).collect(),
            ..Persona::new(id, called[0], "a tease")
        });
        Cast::new(Shared { main, ..Default::default() }, personas.collect()).unwrap()
    }

    fn chat(user_id: &str, login: &str, badge: &str, text: &str) -> Chat {
        Chat {
            user_id: user_id.into(),
            login: login.into(),
            badges: vec![badge.into()],
            text: text.into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_name_is_known_by_its_sound_and_what_is_written_goes_first() {
        let cast = cast(&[("ene", &["Ene", "ee"]), ("kaz", &["Kaz"]), ("konoha", &["Konoha"])]);
        let meant = |text| meant_for(text, false, &cast).map(|m| (m.to.unwrap(), m.text));
        let found = |to: &str, text: &str| Some((to.to_string(), text.to_string()));
        assert_eq!(meant("Cas, what do you think?"), found("kaz", "what do you think?"));
        assert_eq!(meant("Oye con oa, ven"), found("konoha", "ven"));
        assert_eq!(meant("what about you, Caz?"), found("kaz", "what about you, Caz?"));
        for text in [
            "Casa Blanca is a film",
            "En el juego no",
            "any idea?",
            "so that is the case",
            "the cast is big",
            "Eh, wait",
        ] {
            assert_eq!(meant(text), None, "{text}");
        }
        let both = self::cast(&[("kaz", &["Kaz"]), ("cas", &["Cas"])]);
        assert_eq!(meant_for("Cas, hi", false, &both).unwrap().to.as_deref(), Some("cas"));
    }

    #[test]
    fn a_viewer_brings_only_what_is_open_and_only_by_its_name() {
        let open = &effects::all()[..1];
        let name = open[0].name.as_str();
        let wish = |badge: &str, text: &str| super::wish(&chat("9", "x", badge, text), None, open).map(|e| &*e.name);
        assert_eq!(wish("subscriber", &format!("!effect {name}")), Some(name));
        assert_eq!(wish("", &format!("!effect {}", open[0].called(Language::Spanish))), Some(name));
        for text in ["!effect", "!effect static", &format!("!effect {name} now"), &format!("effect {name}"), name] {
            assert_eq!(wish("", text), None, "{text}");
        }
        assert_eq!(wish("broadcaster", &format!("!effect {name}")), None, "the host has `host-gate`");
    }

    #[test]
    fn the_host_is_known_by_id_or_broadcaster_badge() {
        let say = Some(Cmd { cmd: Command::Say, args: "hello there".into(), to: None });
        assert_eq!(command(&chat("7", "x", "", "!Say  hello there "), Some("7")), say);
        assert_eq!(command(&chat("9", "x", "broadcaster", "!say hello there"), None), say);
    }

    #[test]
    fn speech_is_a_command_only_when_it_is_the_whole_phrase() {
        let heard = |text| spoken(text).map(|c| (c.cmd, c.args));
        let is = |cmd: &str, args: &str| Some((Command::named(cmd), args.to_string()));
        assert_eq!(heard("Clear chat."), is("clear", ""));
        assert_eq!(heard("chat recap"), is("digest", ""));
        assert_eq!(heard("Forget everything."), is("forget", ""));
        assert_eq!(heard("Tidy up your notes."), is("tidy", ""));
        assert_eq!(heard("tidy up the kitchen"), is("talk", "tidy up the kitchen"));
        assert_eq!(heard("forget everything I said about him"), is("talk", "forget everything I said about him"));
        assert_eq!(heard("Forget about yesterday."), is("forget", "about yesterday."));
        assert_eq!(heard("Forget the boss."), is("talk", "Forget the boss."));
        assert_eq!(heard("forget last week"), is("talk", "forget last week"));
        assert_eq!(heard("Remember that my cat is Tofu."), is("remember", "my cat is Tofu."));
        for text in [
            "Remember that time we lost?",
            "remember that night",
            "do you remember that boss",
            "remember that it was fun?",
        ] {
            assert_eq!(heard(text), is("talk", text));
        }
        assert_eq!(heard("Say hello everyone"), is("say", "hello everyone"));
        assert_eq!(heard("Say, hello!"), is("say", "hello!"));
        assert_eq!(heard("should I clear chat"), is("talk", "should I clear chat"));
        assert_eq!(heard("Session for the coder, fix the README."), is("session", "coder, fix the README."));
        assert_eq!(heard("New task, the vote card."), is("task", "the vote card."));
        assert_eq!(heard("On the task, make it smaller."), is("round", "make it smaller."));
        assert_eq!(heard("New task"), is("talk", "New task"), "it says nothing to do");
        assert_eq!(heard("Confirm 1 2 3 4."), is("confirm", "1 2 3 4."));
        assert_eq!(heard("confirm the order"), is("talk", "confirm the order"));
        assert_eq!(heard("Tell the agent, use tabs"), is("talk", "Tell the agent, use tabs"));
        assert_eq!(heard("Cancel the session."), is("cancel", "session"));
        assert_eq!(heard("Theme amber terminal."), is("theme", "amber terminal."));
        assert_eq!(heard("theme songs are great"), is("talk", "theme songs are great"));
        assert_eq!(heard("Talk to each other."), is("huddle", ""));
        assert_eq!(heard("Talk to each other about the boss."), is("huddle", "the boss."));
        assert_eq!(heard("What do you all think?"), is("huddle", ""));
        assert_eq!(heard("What do you guys think about the captions?"), is("huddle", "the captions?"));
        assert_eq!(heard("what do you think"), is("talk", "what do you think"), "that is for one of them");
        let off = super::spoken("What do you all think?", &Names::default()).unwrap();
        assert_eq!(off.cmd, Command::Talk, "without [huddle] one of them answers");
        assert_eq!(heard("Vote on the weather."), is("vote", "weather"));
        assert_eq!(heard("Now playing Elden Ring."), is("now", "Elden Ring."));
        assert_eq!(heard("Now playing nothing."), is("now", ""));
        assert_eq!(heard("now what do we do"), is("talk", "now what do we do"));
        assert_eq!(heard("sayonara friends"), is("talk", "sayonara friends"));
        assert_eq!(heard("  "), None);
        assert_eq!(heard("say"), is("talk", "say"));
        assert!(spoken(&format!("new task, {}", "a".repeat(1_000))).is_some(), "as long as a task may be");
        assert_eq!(spoken(&"a ".repeat(600)), None);
    }

    #[test]
    fn that_one_is_an_idea_only_where_there_are_ideas_and_agents() {
        let names = names(&["coder", "reviewer"]);
        for (text, cmd, args) in [
            ("Do that one.", "idea", ""),
            ("Do that one, please!", "idea", ""),
            ("Give that one to the coder.", "idea", "coder"),
            ("Haz esa.", "idea", ""),
            ("Hagan esa idea, por favor.", "idea", ""),
            ("Dale esa al coder.", "idea", "coder"),
            ("Pásale esa idea a la reviewer", "idea", "reviewer"),
            ("Session for the coder, do that one.", "session", "coder, do that one."),
            ("Do that one again", "talk", "Do that one again"),
            ("That one.", "talk", "That one."),
            ("Give that one to Bob", "talk", "Give that one to Bob"),
        ] {
            let got = super::spoken(text, &names).unwrap();
            assert_eq!((got.cmd, got.args.as_str()), (Command::named(cmd), args), "{text:?}");
        }
        assert!(that_one("do that one.") && that_one("esa idea") && !that_one("do that one twice") && !that_one(""));
        for without in [Names { huddle: false, ..names.clone() }, Names { agents: vec![], ..names }] {
            assert_eq!(super::spoken("Do that one.", &without).unwrap().cmd, Command::Talk);
        }
    }

    #[test]
    fn commands_can_be_spoken_in_spanish() {
        for (text, cmd, args) in [
            ("Cállate.", "shush", ""),
            ("¡Callate!", "shush", ""),
            ("Ca\u{301}llate ya", "shush", ""),
            ("Silencio", "shush", ""),
            ("Deja de hablar.", "shush", ""),
            ("Limpia el chat.", "clear", ""),
            ("Borra la pantalla", "clear", ""),
            ("Lee el chat.", "read", ""),
            ("Resumen del chat.", "digest", ""),
            ("Olvídalo todo.", "forget", ""),
            ("Olvida lo de ayer.", "forget", "lo de ayer."),
            ("Olvídate del martes pasado", "forget", "del martes pasado"),
            ("Ordena tus notas.", "tidy", ""),
            ("Recuerda que mañana no hay stream.", "remember", "mañana no hay stream."),
            ("Acuérdate de que mi gato es Tofu", "remember", "mi gato es Tofu"),
            ("Hablen entre ustedes.", "huddle", ""),
            ("Hablen entre ustedes sobre el jefe.", "huddle", "el jefe."),
            ("¿Qué opinan?", "huddle", ""),
            ("¿Qué piensan de los subtítulos?", "huddle", "los subtítulos?"),
            ("Empieza una votación.", "vote", ""),
            ("Voten por el clima.", "vote", "weather"),
            ("Voten el tema.", "vote", "theme"),
            ("Ahora jugando a Elden Ring.", "now", "Elden Ring."),
            ("Ahora jugando nada.", "now", ""),
            ("Tema amber terminal.", "theme", "amber terminal."),
            ("Di hola a todos", "say", "hola a todos"),
            ("Sesión para el coder, arregla el README.", "session", "coder, arregla el README."),
            ("Encargo, arregla el README.", "session", "arregla el README."),
            ("Nueva tarea, la tarjeta de votos.", "task", "la tarjeta de votos."),
            ("En la tarea, hazla más pequeña.", "round", "hazla más pequeña."),
            ("Confirma 1 2 3 4.", "confirm", "1 2 3 4."),
            ("Cancela el encargo.", "cancel", "session"),
        ] {
            let got = spoken(text).unwrap();
            assert_eq!((got.cmd, got.args.as_str()), (Command::named(cmd), args), "{text:?}");
        }
        for text in [
            "mi hermano nunca se calla",
            "cállate la boca le dije a mi hermano",
            "había silencio en la sala",
            "deja de hablar de eso y mira",
            "¿lees el chat?",
            "el tema de hoy es difícil",
            "tema difícil",
            "confirma la cita",
            "recuerda que vez ganamos",
            "olvida eso",
            "¿recuerdas que jugamos ayer?",
            "ahora vamos a jugar",
            "diciembre es frío",
        ] {
            assert_eq!(spoken(text).unwrap().cmd, Command::Talk, "{text:?}");
        }
    }

    #[test]
    fn an_effect_is_brought_by_the_words_of_its_entry_and_by_nothing_else() {
        for effect in effects::all() {
            for phrase in effect.phrases() {
                let shout = format!("¡{}!", phrase.to_uppercase());
                let want = Cmd { cmd: Command::Effect, args: effect.name.clone(), to: None };
                assert_eq!(spoken(&shout), Some(want), "{shout} is a phrase of its own");
                assert_eq!(
                    super::spoken(phrase, &Names::default()).unwrap().cmd,
                    Command::Talk,
                    "{phrase:?} is no other command"
                );
                assert_eq!(spoken(&format!("{phrase} tomorrow")).unwrap().cmd, Command::Talk);
            }
            for name in [&effect.name, effect.called(Language::English), effect.called(Language::Spanish)] {
                assert_eq!(super::effect(&format!(" {name}."), effects::all()), Some(effect));
            }
        }
        assert_eq!(super::effect("", effects::all()), None);
        assert_eq!(super::effect("rain tomorrow", effects::all()), None);
    }

    #[test]
    fn one_session_of_several_is_cancelled_by_its_agent_or_by_what_it_is_about() {
        let names = names(&["coder", "reviewer"]);
        let args = |text: &str| {
            let Cmd { cmd, args, .. } = super::spoken(text, &names).unwrap();
            (cmd == Command::Cancel).then_some(args)
        };
        for (text, means) in [
            ("Cancel the coder's job.", "session coder"),
            ("Cancel the session for the reviewer, please.", "session reviewer"),
            ("Cancel the coder.", "session coder"),
            ("Cancela la sesión del coder.", "session coder"),
            ("Cancela al coder.", "session coder"),
            ("Cancel the session about the readme.", "session the readme"),
            ("Cancel the coder's job about the start button.", "session coder the start button"),
            ("Cancela el encargo sobre el léeme.", "session el leeme"),
            ("Cancel the session.", "session"),
            ("Cancel all sessions.", "all sessions"),
            ("Cancela todas las sesiones.", "all sessions"),
            ("Cancel the task.", "task"),
        ] {
            assert_eq!(args(text).as_deref(), Some(means), "{text:?}");
        }
        for text in
            ["cancel the job I gave you", "cancel my order", "cancel the coder and the party", "cancel about ten"]
        {
            assert_eq!(args(text), None, "{text:?}");
        }
    }

    /// Most of them as whisper wrote them for ten voices.
    #[test]
    fn a_session_and_a_task_are_understood_as_recognizers_write_them() {
        for (text, cmd, args) in [
            ("Job for the coder, fix the readme.", "session", "coder, fix the readme."),
            ("The session for the reviewer look for bugs.", "session", "reviewer look for bugs."),
            ("Session for the coder, do issue 127.", "session", "coder, do issue 127."),
            ("Nueva tarea, haz el issue 127.", "task", "haz el issue 127."),
            ("New session. Fix the readme.", "session", "Fix the readme."),
            ("Cesión para el coder, arregla el readme.", "session", "coder, arregla el readme."),
            ("En cargo, coder arregla el readme.", "session", "coder arregla el readme."),
            ("En cargo para el coder, agrega una prueba.", "session", "para el coder, agrega una prueba."),
            ("Cancel the job.", "cancel", "session"),
            ("Cancel el encargo.", "cancel", "session"),
            ("Cancela en cargo.", "cancel", "session"),
            ("Cancel the task.", "cancel", "task"),
            ("Cancel a la tarea.", "cancel", "task"),
        ] {
            let got = spoken(text).unwrap();
            assert_eq!((got.cmd, got.args.as_str()), (Command::named(cmd), args), "{text:?}");
        }
        for text in [
            "Good job, everyone",
            "The job was hard",
            "cancel the job I gave you",
            "en cargos así no",
            "This session was great",
            "Session one was better",
            "Tarea para el coder, arregla el readme.",
            "The task for the coder is done",
        ] {
            assert_eq!(spoken(text).unwrap().cmd, Command::Talk, "{text:?}");
        }
    }

    /// Most of them as whisper wrote them for ten voices.
    #[test]
    fn a_session_is_understood_when_the_name_of_an_agent_follows() {
        let names = names(&["coder", "reviewer", "writer"]);
        let heard = |text: &str| {
            let cmd = super::spoken(text, &names).unwrap();
            (cmd.cmd, cmd.args)
        };
        for (text, args) in [
            ("Session coder, add a dark theme.", "coder, add a dark theme."),
            ("The session coder added their theme.", "coder, added their theme."),
            ("In session coder fix the read.", "coder, fix the read."),
            ("Section writer explained the vote.", "writer, explained the vote."),
            ("Section for the reviewer, look for bugs.", "reviewer, look for bugs."),
            ("Session for the coders, fix it.", "coder, fix it."),
            ("Job coder: fix it", "coder, fix it"),
            ("Seción para coder, arregla el readme.", "coder, arregla el readme."),
            ("Se sion codera regla el readme.", "coder, regla el readme."),
            ("Seccion writer explica los votos.", "writer, explica los votos."),
            ("En sesión coder, agrega una prueba.", "coder, agrega una prueba."),
            ("Sesión para el coder, arregla el README.", "coder, arregla el README."),
            ("New session, fix it.", "fix it."),
            ("Session coder", "coder"),
            ("The coder.", "coder"),
            ("Coder, please.", "coder"),
            ("El coder, por favor", "coder"),
            ("Para la reviewer", "reviewer"),
        ] {
            assert_eq!(heard(text), (Command::Session, args.into()), "{text:?}");
        }
        for text in [
            "The coder is done",
            "What did the coder do?",
            "I like the coder",
            "Session one was better",
            "Sesión para poder ver el chat",
            "That session was great, coder",
            "session the coder",
            "the",
            "please",
        ] {
            assert_eq!(heard(text).0, Command::Talk, "{text:?}");
        }
        assert_eq!(spoken("The coder.").unwrap().cmd, Command::Talk, "nobody has that name");
        assert_eq!(heard("Clear chat.").0, Command::Clear);
    }

    #[test]
    fn every_phrase_is_written_as_it_is_compared() {
        for phrase in PHRASES.iter().flat_map(|(_, _, phrases)| *phrases) {
            let folded = phrase.split(' ').map(fold).collect::<Vec<_>>().join(" ");
            assert_eq!(folded, *phrase, "it would never match");
        }
    }

    #[test]
    fn a_name_before_a_command_never_makes_it_talk() {
        let cast = cast(&[("ene", &["Ene"]), ("kaz", &["Kaz"])]);
        for free in [true, false] {
            for (text, to) in [("Ene, cállate.", "ene"), ("Oye Kaz, shush", "kaz")] {
                let cmd = asked(text, free, &cast).unwrap();
                assert_eq!((cmd.cmd, cmd.to.as_deref()), (Command::Shush, Some(to)), "{text:?} {free}");
            }
        }
        assert_eq!(asked("shush", true, &cast).unwrap().to, None);
        assert_eq!(asked("shush", false, &cast), None);
    }

    #[test]
    fn a_sentence_that_was_cut_is_one_command() {
        let cast = cast(&[("ene", &["Ene"]), ("kaz", &["Kaz"])]);
        let heard = |parts: &[&str]| {
            let (text, before) = parts.split_last().unwrap();
            let before = before.iter().map(|part| part.to_string()).collect();
            asked_in(&Heard { text: text.to_string(), before, ..Default::default() }, false, &cast, &Names::default())
                .map(|c| (c.cmd, c.args, c.to.unwrap()))
        };
        let is = |cmd: &str, args: &str, to: &str| Some((Command::named(cmd), args.into(), to.into()));
        assert_eq!(
            heard(&[
                "Ene, session for the coder, fix the README so it",
                "explains the breath,",
                "then open a pull request."
            ]),
            is("session", "coder, fix the README so it explains the breath, then open a pull request.", "ene")
        );
        assert_eq!(heard(&["Ene, clear chat.", ""]), is("clear", "", "ene"), "nothing followed");
        assert_eq!(heard(&["This boss is so hard, anyway.", "Ene, shush."]), is("shush", "", "ene"));
        assert_eq!(
            heard(&["So I went there,", "what do you think, Kaz?"]),
            is("talk", "So I went there, what do you think, Kaz?", "kaz")
        );
        assert_eq!(heard(&["This boss is", "so hard."]), None);
        let first = Heard { text: "Ene, clear chat.".into(), more: true, ..Default::default() };
        assert_eq!(asked_in(&first, true, &cast, &Names::default()), None, "it goes on");
    }

    #[test]
    fn an_open_mic_is_hers_only_when_she_is_named() {
        let cast = cast(&[("ene", &["ene", "e and e"])]);
        let to_her = |text| meant_for(text, false, &cast).map(|meant| meant.text);
        for text in [
            "Ene, clear chat.",
            "Hey Ene, clear chat.",
            "E.N.E., clear chat.",
            "E and E, clear chat.",
            "Oye y Ene, clear chat.",
        ] {
            assert_eq!(to_her(text).as_deref(), Some("clear chat."), "{text:?}");
        }
        assert_eq!(to_her("What do you think, Ene?").as_deref(), Some("What do you think, Ene?"));
        assert_eq!(to_her("Hey Ene.").as_deref(), Some("Hey Ene."));
        for text in [
            "clear chat",
            "say what you want",
            "I asked Ene about it",
            "the scene",
            "Hey",
            "Oye, mira",
            "y en enero",
            "",
        ] {
            assert_eq!(to_her(text), None, "{text:?}");
        }
    }

    #[test]
    fn the_host_calls_each_of_them_by_name() {
        let cast = cast(&[("ene", &["Ene"]), ("kaz", &["Kaz", "cass"]), ("ana", &["Ene Maria"])]);
        for (text, to, rest) in [
            ("Hey Kaz, say hello.", "kaz", "say hello."),
            ("Cass, are you there?", "kaz", "are you there?"),
            ("What do you think, Kaz?", "kaz", "What do you think, Kaz?"),
            ("Ene, do you like Kaz?", "ene", "do you like Kaz?"),
            ("Kaz, wake up Ene", "kaz", "wake up Ene"),
            ("Ene Maria, hi", "ana", "hi"),
        ] {
            for free in [true, false] {
                let meant = meant_for(text, free, &cast).unwrap();
                assert_eq!((meant.to.as_deref(), meant.text.as_str()), (Some(to), rest), "{text:?} {free}");
            }
        }
        assert_eq!(meant_for("hello there", false, &cast), None);
        assert_eq!(meant_for("hello there", true, &cast), Some(Meant { to: None, text: "hello there".into() }));
    }

    #[test]
    fn nobody_else_can_command() {
        assert_eq!(command(&chat("8", "streamer", "moderator", "!say hi"), Some("7")), None, "a copied login");
        assert_eq!(command(&chat("", "x", "", "!say hi"), Some("")), None, "no id configured, none sent");
        assert_eq!(command(&chat("8", "x", "", "!shush"), None), None);
    }

    #[test]
    fn ordinary_lines_are_not_commands() {
        for text in ["say hi", " !say hi", "!", "! say", "!!", "!say!"] {
            assert_eq!(command(&chat("7", "x", "broadcaster", text), None), None, "{text:?}");
        }
    }
}
