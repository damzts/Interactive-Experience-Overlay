//! The engines that come with Pulse, by name. A name stands for the programs that the owner would otherwise
//! write out, so everything after the config knows only programs, and any other engine fits as well.

use crate::{
    cast::{Persona, Voice},
    config::Mic,
    language::Language,
};
use serde::Deserialize;

/// What hears the host.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hears {
    #[default]
    Windows,
    Whisper,
}

/// What speaks for a persona.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaks {
    Windows,
    Natural,
}

/// Which of an engine's voices.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged, expecting = "a number from 0 to 9, or the name of a voice of Windows")]
pub enum Which {
    Number(u8),
    Name(String),
}

/// How fast the natural voice speaks when nobody says.
pub const SPEED: f64 = 1.05;

/// Where the first natural voice answers. Each one after it takes the next that is free.
const VOICES_FROM: u16 = 7791;

/// A script from the folder of `pulse.toml`.
fn script(name: &str) -> Vec<String> {
    ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", name].map(String::from).to_vec()
}

fn with(mut command: Vec<String>, args: &[(&str, String)]) -> Vec<String> {
    command.extend(args.iter().flat_map(|(name, value)| [name.to_string(), value.clone()]));
    command
}

/// Fills in the programs of the mic. One that the owner wrote stays.
pub fn fit_mic(mic: &mut Mic, personas: &[Persona]) -> Result<(), String> {
    let ours = Mic::default();
    let written = [("listen", &mic.listen), ("record", &mic.record), ("transcribe", &mic.transcribe)];
    let written = written.iter().find(|(_, program)| !program.is_empty()).map(|(name, _)| *name);
    if let (Hears::Whisper, Some(name)) = (mic.engine, written) {
        return Err(format!("[mic] `engine = \"whisper\"` brings its own programs, so delete that or `{name}`"));
    }
    if !(mic.listen.is_empty() && mic.record.is_empty()) {
        for (name, moved) in [("hold_key", mic.hold_key != ours.hold_key), ("open_key", mic.open_key != ours.open_key)]
        {
            if moved {
                return Err(format!("[mic] `{name}` is for our own programs. Put the key into the line of yours"));
            }
        }
    }
    let keys = [("-HoldKey", mic.hold_key.clone()), ("-OpenKey", mic.open_key.clone())];
    let fill = |program: &mut Vec<String>, ours: Vec<String>| {
        if program.is_empty() {
            *program = ours;
        }
    };
    if mic.engine == Hears::Whisper {
        let words = [("-Language", mic.language.clone()), ("-Prompt", spelling(personas))];
        fill(&mut mic.server, with(script("whisper-server.ps1"), &words));
        let server = [("-Server", "http://127.0.0.1:7790/inference".to_string())];
        mic.listen = with(with(script("listen.ps1"), &server), &keys);
    } else if mic.listen.is_empty() {
        fill(&mut mic.record, with(script("listen.ps1"), &keys));
        fill(&mut mic.transcribe, script("transcribe.ps1"));
    }
    Ok(())
}

/// Phrases that teach whisper how the names are written.
fn spelling(personas: &[Persona]) -> String {
    let greet = personas.iter().map(|persona| format!("Hey {}, how are you?", persona.name));
    let command = personas.first().map(|persona| format!("{}, clear chat.", persona.name));
    greet.chain(command).collect::<Vec<_>>().join(" ")
}

/// Fills in the programs of every voice.
pub fn fit_voices(personas: &mut [Persona]) -> Result<(), String> {
    let written: Vec<String> = personas
        .iter()
        .filter_map(|p| p.voice.as_ref())
        .flat_map(|v| v.server.iter().chain(&v.command))
        .cloned()
        .collect();
    let mut free = (VOICES_FROM..).filter(|port| !written.iter().any(|arg| arg.contains(&port.to_string())));
    for persona in personas {
        let language = persona.languages.iter().find_map(|name| Language::named(name));
        let Some(voice) = &mut persona.voice else { continue };
        fit_voice(voice, language.map(Language::code), &mut free)
            .map_err(|why| format!("[persona.{}.voice] {why}", persona.id))?;
    }
    Ok(())
}

fn fit_voice(voice: &mut Voice, language: Option<&str>, free: &mut impl Iterator<Item = u16>) -> Result<(), String> {
    let sound = [("pitch", voice.pitch, 0.0), ("robot", voice.robot, 0.0), ("speed", voice.speed, SPEED)];
    let natural_only = || {
        let set = sound.iter().find(|(_, value, usual)| value != usual).map(|(name, ..)| *name);
        set.map_or(Ok(()), |name| Err(format!("`{name}` needs `engine = \"natural\"`")))
    };
    let Some(engine) = voice.engine else {
        if voice.command.is_empty() {
            return Err("needs an `engine`, \"windows\" or \"natural\", or a `command` of your own".into());
        }
        if voice.voice.is_some() {
            return Err("`voice` needs an `engine`. With a `command`, put it into that line".into());
        }
        return natural_only();
    };
    if !(voice.command.is_empty() && voice.server.is_empty()) {
        return Err("`engine` brings its own programs, so delete either that or `command` and `server`".into());
    }
    match engine {
        Speaks::Windows => {
            natural_only()?;
            let mut args = vec![("-Out", "{out}".to_string())];
            match &voice.voice {
                Some(Which::Name(name)) => args.push(("-Voice", name.clone())),
                Some(Which::Number(_)) => return Err("`voice` must be the name of a voice of Windows".into()),
                None => {}
            }
            voice.command = with(script("voice.ps1"), &args);
        }
        Speaks::Natural => {
            let number = match voice.voice {
                Some(Which::Number(number @ 0..=9)) => number,
                None => 0,
                Some(_) => return Err("`voice` must be a number from 0 to 9".into()),
            };
            let mut args = vec![("-Voice", number.to_string())];
            let ranges = [("-Pitch", -12.0, 12.0), ("-Robot", 0.0, 1.0), ("-Speed", 0.5, 2.0)];
            for ((name, value, _), (arg, least, most)) in sound.into_iter().zip(ranges) {
                if !(least..=most).contains(&value) {
                    return Err(format!("`{name}` must be {least} to {most}"));
                }
                args.push((arg, value.to_string()));
            }
            args.extend(language.map(|code| ("-Language", code.to_string())));
            let port = free.next().ok_or("has no port left")?;
            args.push(("-Port", port.to_string()));
            voice.server = with(script("neural-voice.ps1"), &args);
            // It waits for a server that is still loading.
            let ask = "curl.exe -sSf -m 14 --retry 8 --retry-connrefused --retry-delay 1 --data-binary @- -o {out}";
            voice.command = ask.split(' ').map(String::from).chain([format!("http://localhost:{port}/")]).collect();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::config::Config;

    const ENE: &str = "[cast]\nmain = 'ene'\n[persona.ene]\nname = 'Ene'\ncharacter = 'a tease'\n";
    const KAZ: &str = "[persona.kaz]\nname = 'Kaz'\ncharacter = 'a grump'\nlanguages = ['English']\n";

    fn mic(more: &str) -> Result<[String; 4], String> {
        let mic = Config::parse(&format!("{ENE}{KAZ}[mic]\n{more}"))?.mic.unwrap();
        Ok([mic.listen, mic.record, mic.transcribe, mic.server].map(|program| program.join(" ")))
    }

    /// The command and the server of each voice.
    fn voices(ene: &str, kaz: &str) -> Result<Vec<(String, String)>, String> {
        let config = Config::parse(&format!("{ENE}voice = {{ {ene} }}\n{KAZ}voice = {{ {kaz} }}\n"))?;
        let cast = config.cast()?.unwrap();
        let voices = cast.personas().iter().filter_map(|persona| persona.voice.as_ref());
        Ok(voices.map(|voice| (voice.command.join(" "), voice.server.join(" "))).collect())
    }

    #[test]
    fn whisper_listens_with_one_program_and_knows_every_name() {
        let [listen, record, transcribe, server] =
            mic("engine = 'whisper'\nhold_key = 'Mouse4'\nopen_key = ''").unwrap();
        assert!(listen.ends_with("listen.ps1 -Server http://127.0.0.1:7790/inference -HoldKey Mouse4 -OpenKey "));
        assert!(record.is_empty() && transcribe.is_empty());
        let names = "Hey Ene, how are you? Hey Kaz, how are you? Ene, clear chat.";
        assert!(server.ends_with(&format!("whisper-server.ps1 -Language auto -Prompt {names}")), "{server}");
    }

    #[test]
    fn without_a_name_the_mic_is_as_it_was_and_a_written_program_stays() {
        let [listen, record, transcribe, server] = mic("").unwrap();
        assert!(record.ends_with("listen.ps1 -HoldKey F9 -OpenKey F10") && transcribe.ends_with("transcribe.ps1"));
        assert!(listen.is_empty() && server.is_empty());
        let [_, record, transcribe, server] = mic("transcribe = ['curl']\nserver = ['serve']").unwrap();
        assert!(record.ends_with("-OpenKey F10"));
        assert_eq!([transcribe, server], ["curl", "serve"]);
        let [listen, record, ..] = mic("listen = ['hear']").unwrap();
        assert_eq!([listen, record], ["hear", ""]);
        // An engine that is slow on this PC can be changed without the rest.
        assert_eq!(mic("engine = 'whisper'\nserver = ['mine']").unwrap()[3], "mine");
    }

    #[test]
    fn a_mic_that_says_two_things_is_refused() {
        for (wrong, says) in [
            ("engine = 'whisper'\nrecord = ['x']", "delete that or `record`"),
            ("record = ['x']\nhold_key = 'F8'", "`hold_key` is for our own programs"),
            ("engine = 'vosk'", "expected `windows` or `whisper`"),
        ] {
            let why = mic(wrong).unwrap_err();
            assert!(why.contains(says), "{wrong}: {why}");
        }
    }

    #[test]
    fn each_natural_voice_has_its_own_server() {
        let two = voices("engine = 'natural', voice = 1, pitch = 3, robot = 0.6", "engine = 'natural'").unwrap();
        let [(ene, enes), (kaz, kazs)] = two.as_slice() else { panic!("{two:?}") };
        assert!(enes.ends_with("neural-voice.ps1 -Voice 1 -Pitch 3 -Robot 0.6 -Speed 1.05 -Port 7791"), "{enes}");
        assert!(kazs.ends_with("-Voice 0 -Pitch 0 -Robot 0 -Speed 1.05 -Language en -Port 7792"), "{kazs}");
        assert!(ene.contains("-o {out}") && ene.ends_with("http://localhost:7791/"));
        assert!(kaz.ends_with("http://localhost:7792/"));
        let written = "command = ['curl', 'http://localhost:7791/']";
        assert!(voices(written, "engine = 'natural'").unwrap()[1].0.ends_with(":7792/"), "that port is taken");
    }

    #[test]
    fn a_voice_of_windows_needs_only_its_name() {
        let two = voices("engine = 'windows', voice = 'Microsoft Sabina Desktop'", "engine = 'windows'").unwrap();
        assert!(two[0].0.ends_with("voice.ps1 -Out {out} -Voice Microsoft Sabina Desktop"));
        assert!(two[1].0.ends_with("voice.ps1 -Out {out}") && two[1].1.is_empty());
    }

    #[test]
    fn a_voice_that_cannot_work_is_refused() {
        for (wrong, says) in [
            ("volume = 1", "[persona.ene.voice] needs an `engine`"),
            ("command = ['x'], pitch = 2", "`pitch` needs `engine"),
            ("command = ['x'], voice = 2", "`voice` needs an `engine`"),
            ("engine = 'natural', command = ['x']", "delete either"),
            ("engine = 'natural', voice = 10", "a number from 0 to 9"),
            ("engine = 'natural', voice = 'Ana'", "a number from 0 to 9"),
            ("engine = 'natural', pitch = 13", "`pitch` must be -12 to 12"),
            ("engine = 'natural', speed = nan", "`speed` must be 0.5 to 2"),
            ("engine = 'windows', voice = 1", "the name of a voice of Windows"),
            ("engine = 'windows', robot = 0.5", "`robot` needs `engine"),
        ] {
            let why = voices(wrong, "engine = 'windows'").unwrap_err();
            assert!(why.contains(says), "{wrong}: {why}");
        }
    }
}
