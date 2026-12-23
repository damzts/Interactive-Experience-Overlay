//! `pulse --check`: whether what the config names is there, before the stream needs it. It reads
//! and looks. It runs no program and no node, and asks nobody but GitHub, where looking is free.

use super::{Setup, claude, fake_github, phrasebook, twitch_login};
use pulse_agents::{check_github, check_skills};
use pulse_hub::gate;
use pulse_persona::program;
use pulse_twitch::login;
use std::{net::TcpListener, path::Path};

/// What was looked at, and what to do if it is broken.
type Found = (String, Result<(), String>);

pub async fn check(setup: &Setup) -> Vec<Found> {
    let (config, home) = (&setup.config, setup.home.as_path());
    let mut found: Vec<Found> = vec![];
    let mut add = |what: String, is: Result<(), String>| found.push((what, is));

    add(
        format!("address {}", setup.bind),
        TcpListener::bind(setup.bind)
            .map(drop)
            .map_err(|e| format!("{e}. Close the other Pulse or program that uses it, or change `bind`")),
    );
    add(
        "overlay page".into(),
        gate::has_page().then_some(()).ok_or("this pulse was built without its `world` folder. Build it again".into()),
    );
    if let Some(twitch) = &config.twitch {
        add(format!("[twitch] {}, not looked up on Twitch", twitch.channel), Ok(()));
        match twitch.client_id() {
            Some(id) => add("[twitch] login for follows, not tried".into(), login::missing(&twitch_login(setup), id)),
            None => add("[twitch] no news of follows, because there is no `client_id`".into(), Ok(())),
        }
    }
    for (name, on) in [
        ("chat", config.chat.is_some()),
        ("world", config.world.is_some()),
        ("hints", config.hints.is_some()),
        ("reader", config.reader.is_some()),
        ("desk", config.desk.is_some()),
    ] {
        if on {
            add(format!("[{name}]"), Ok(()));
        }
    }
    if let Some(told) = config.off_but_seen() {
        add(told, Ok(()));
    }
    // `Config` refuses a cast that cannot work.
    let cast = config.cast().ok().flatten();
    if let Some(cast) = &cast {
        let dir = cast.media.as_ref().map(|media| home.join(media)).unwrap_or_default();
        if let Some(media) = &cast.media {
            let is = if dir.is_dir() {
                Ok(())
            } else {
                Err(format!("there is no folder {}. Make it or correct `media`", dir.display()))
            };
            add(format!("[cast] media {media:?}"), is);
        }
        add(format!("[cast] main is {}", cast.main().id), Ok(()));
        for persona in cast.personas() {
            let table = format!("persona.{}", persona.id);
            add(format!("[{table}]"), Ok(()));
            let mut pictures: Vec<_> = persona.avatar.iter().map(|(mood, file)| (format!("{mood:?}"), file)).collect();
            pictures.sort();
            for (mood, file) in pictures {
                add(format!("[{table}] {} picture {file:?}", mood.to_lowercase()), picture(&dir, file));
            }
            let Some(voice) = &persona.voice else { continue };
            let writes = voice.command.iter().any(|arg| arg.contains("{out}"));
            let command = program::find(&voice.command, home).and_then(|()| {
                writes.then_some(()).ok_or("it needs `{out}` where the program takes the file to write".into())
            });
            add(format!("[{table}.voice] command"), command);
            if !voice.server.is_empty() {
                add(format!("[{table}.voice] server"), program::find(&voice.server, home));
            }
        }
    }
    if let Some(mic) = &config.mic {
        add("[mic] record".into(), program::find(&mic.record, home));
        add("[mic] transcribe".into(), program::find(&mic.transcribe, home));
        if !mic.server.is_empty() {
            add("[mic] server".into(), program::find(&mic.server, home));
        }
    }
    let book = |file: &str| cast.as_ref().map(|cast| phrasebook(setup, file, cast, 0));
    for (table, file) in [
        ("idle", config.idle.as_ref().map(|t| &t.phrasebook)),
        ("events", config.events.as_ref().map(|t| &t.phrasebook)),
    ] {
        let Some((file, book)) = file.and_then(|file| Some((file, book(file)?))) else { continue };
        let absent: Vec<_> = book.iter().flat_map(|book| book.absent()).collect();
        let absent = match absent.as_slice() {
            [] => String::new(),
            ids => format!(", which also has lines for somebody who is not on stream: {}", ids.join(", ")),
        };
        add(format!("[{table}] {file:?}{absent}"), book.map(drop));
    }
    if let (Some(idle), Some(cast)) = (&config.idle, &cast)
        && let Some(Ok(book)) = book(&idle.phrasebook)
    {
        for persona in cast.doing(&idle.who) {
            let why = "has no line that it may say. Add a [[line]] without `event`, in one of its `languages`, \
                       and with nobody or with this id in `who`";
            let is = book.is_for(persona).then_some(()).ok_or(format!("{:?} {why}", idle.phrasebook));
            add(format!("[idle] lines for {}", persona.id), is);
        }
    }
    // The error may quote the key, so it is not passed on.
    let key = || claude(setup).map(drop).map_err(|_| "`api_key` under [claude] is not a key. Paste it again".into());
    for (name, on) in [
        ("digest", config.digest.is_some()),
        ("responder", config.responder.is_some()),
        ("huddle", config.huddle.is_some()),
    ] {
        if on {
            add(format!("[{name}] key, not tried"), key());
        }
    }
    if let Some(session) = &config.session {
        add("[session] key, not tried".into(), key());
        add("[session] skills".into(), check_skills(session, home));
    }
    if config.task.is_some() {
        // The config is refused without its id and token.
        add("[task] routine on your Claude subscription, not tried".into(), Ok(()));
    }
    if let Some(github) = &config.github {
        let is = match github.github_token.reveal() {
            None => Err("`github_token` is empty. docs/github.md says how to make one".into()),
            Some(_) => check_github(github, fake_github().as_deref()).await,
        };
        add("[github] token, repo and base, looked up on GitHub".into(), is);
    }
    found
}

fn picture(dir: &Path, file: &str) -> Result<(), String> {
    if gate::picture(file).is_none() {
        return Err("the overlay shows only webp, png, jpg and gif, by a path inside `media` with `/`".into());
    }
    let path = dir.join(file);
    if path.is_file() {
        Ok(())
    } else {
        Err(format!("there is no file {}. Put it there or correct `avatar`", path.display()))
    }
}

/// Prints a line for each. True if nothing is broken.
pub fn print(found: &[Found]) -> bool {
    for (what, is) in found {
        match is {
            Ok(()) => println!("ok      {what}"),
            Err(why) => println!("BROKEN  {what}: {why}"),
        }
    }
    let broken = found.iter().filter(|(_, is)| is.is_err()).count();
    match broken {
        0 => println!("\nNothing is broken."),
        n => println!("\nBroken: {n}."),
    }
    broken == 0
}
