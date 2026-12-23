//! `pulse --check`: whether what the config names is there, before the stream needs it. It reads
//! and looks. It runs no program and no node, and sends nothing.

use super::{Setup, claude, phrasebook, twitch_login};
use pulse_agents::check_skills;
use pulse_core::config::RunsOn;
use pulse_hub::gate;
use pulse_persona::{phrasebook::Phrasebook, program};
use pulse_twitch::login;
use std::{net::TcpListener, path::Path};

/// What was looked at, and what to do if it is broken.
type Found = (String, Result<(), String>);

pub fn check(setup: &Setup) -> Vec<Found> {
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
        gate::has_page().then_some(()).ok_or("this pulse was built without its `face` folder. Build it again".into()),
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
        ("ambiance", config.ambiance.is_some()),
        ("lens", config.lens.is_some()),
        ("hints", config.hints.is_some()),
        ("reader", config.reader.is_some()),
        ("desk", config.desk.is_some()),
    ] {
        if on {
            add(format!("[{name}]"), Ok(()));
        }
    }
    if let Some(persona) = &config.persona {
        add("[persona]".into(), Ok(()));
        if let Some(media) = &persona.media {
            let dir = home.join(media);
            let is = if dir.is_dir() {
                Ok(())
            } else {
                Err(format!("there is no folder {}. Make it or correct `media`", dir.display()))
            };
            add(format!("[persona] media {media:?}"), is);
            let guests = config.cast.iter().map(|(id, guest)| (format!("[cast.{id}]"), &guest.avatar));
            for (table, avatar) in std::iter::once(("[persona]".to_string(), &persona.avatar)).chain(guests) {
                let mut pictures: Vec<_> = avatar.iter().map(|(mood, file)| (format!("{mood:?}"), file)).collect();
                pictures.sort();
                for (mood, file) in pictures {
                    add(format!("{table} {} picture {file:?}", mood.to_lowercase()), picture(&dir, file));
                }
            }
        }
    }
    let guests =
        config.cast.iter().filter_map(|(id, guest)| Some((format!("[cast.{id}.voice]"), guest.voice.as_ref()?)));
    for (table, voice) in config.voice.iter().map(|voice| ("[voice]".to_string(), voice)).chain(guests) {
        let writes = voice.command.iter().any(|arg| arg.contains("{out}"));
        let command = program::find(&voice.command, home).and_then(|()| {
            writes.then_some(()).ok_or("it needs `{out}` where the program takes the file to write".into())
        });
        add(format!("{table} command"), command);
        if !voice.server.is_empty() {
            add(format!("{table} server"), program::find(&voice.server, home));
        }
    }
    if let Some(mic) = &config.mic {
        add("[mic] record".into(), program::find(&mic.record, home));
        add("[mic] transcribe".into(), program::find(&mic.transcribe, home));
        if let Some(server) = &mic.server {
            add("[mic] server".into(), program::find(server, home));
        }
    }
    if let Some(idle) = &config.idle {
        let lines = phrasebook(setup, &idle.phrasebook, |text| Phrasebook::parse(text, 0)).and_then(|book| {
            if book.is_empty() { Err("it has no lines. Add a [[line]] with a `text`".into()) } else { Ok(()) }
        });
        add(format!("[idle] {:?}", idle.phrasebook), lines);
    }
    if let Some(events) = &config.events {
        let lines = phrasebook(setup, &events.phrasebook, phrasebook::events).map(drop);
        add(format!("[events] {:?}", events.phrasebook), lines);
    }
    // The error may quote the key, so it is not passed on.
    let key = || claude(setup).map(drop).map_err(|_| "`api_key` under [claude] is not a key. Paste it again".into());
    for (name, on) in [
        ("digest", config.digest.is_some()),
        ("responder", config.responder.is_some()),
        ("banter", config.banter.is_some()),
    ] {
        if on {
            add(format!("[{name}] key, not tried"), key());
        }
    }
    if let Some(errand) = &config.errand {
        if errand.uses(RunsOn::Key) {
            add("[errand] key, not tried".into(), key());
        }
        if errand.uses(RunsOn::Subscription) {
            // The config is refused without its id and token.
            add("[errand] routine on your Claude subscription, not tried".into(), Ok(()));
        }
        let token = errand.github_token.reveal().map(drop);
        add(
            "[errand] github_token, not tried".into(),
            token.ok_or("it is empty. docs/features/errand.md says how to make one".into()),
        );
        add("[errand] skills".into(), check_skills(errand, home));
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
