//! The engines that come with Pulse, by name. A name stands for the programs that the owner would otherwise
//! write out, so everything after the config knows only programs, and any other engine fits as well.

use crate::{
    cast::{Persona, Voice},
    config::Mic,
    language::Language,
};
use serde::Deserialize;

/// What hears the host.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hears {
    Nemo,
    Whisper,
}

/// The models of whisper that `setup-whisper.ps1` knows.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hearing {
    Turbo,
    Small,
    Base,
}

/// What speaks for a persona.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaks {
    Nemo,
    /// `natural` was its name before there was another one that sounds like a person.
    #[serde(alias = "natural")]
    Supertonic,
}

/// Where an engine runs.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Device {
    Gpu,
    Cpu,
}

impl Device {
    /// As the scripts know it. They take the card if their setup got the build for it.
    fn arg(device: Option<Self>) -> String {
        match device {
            None => "auto",
            Some(Self::Gpu) => "gpu",
            Some(Self::Cpu) => "cpu",
        }
        .into()
    }
}

/// Which of an engine's voices.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged, expecting = "a number from 0 to 9, or the name of a voice of NeMo")]
pub enum Which {
    Number(u8),
    Name(String),
}

/// How fast Supertonic speaks when nobody says.
pub const SPEED: f64 = 1.05;

/// Where the first Supertonic program answers. Each one after it takes the next port that is free.
const VOICES_FROM: u16 = 7791;

/// A script from the folder of `pulse.toml`.
fn script(name: &str) -> Vec<String> {
    ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", name].map(String::from).to_vec()
}

fn with(mut command: Vec<String>, args: &[(&str, String)]) -> Vec<String> {
    command.extend(args.iter().flat_map(|(name, value)| [name.to_string(), value.clone()]));
    command
}

/// Sends a line to a voice that stays loaded. It waits for one that is still loading.
fn ask(address: String) -> Vec<String> {
    let ask = "curl.exe -sSf -m 14 --retry 8 --retry-connrefused --retry-delay 1 --data-binary @- -o {out}";
    ask.split(' ').map(String::from).chain([address]).collect()
}

/// The NeMo servers. There is one for each device, and whoever has the same one gets the same line, which the
/// hub starts once.
pub struct Nemo {
    /// Of everybody who names one. It also counts for those who do not, so that they share a server.
    named: Option<Device>,
    hears: Option<Option<Device>>,
    speaks: Vec<Option<Device>>,
}

impl Nemo {
    pub fn new(mic: Option<&Mic>, personas: &[Persona]) -> Self {
        let hears = mic.filter(|mic| mic.engine == Some(Hears::Nemo)).map(|mic| mic.device);
        let voices = personas.iter().filter_map(|persona| persona.voice.as_ref());
        let speaks: Vec<_> =
            voices.filter(|voice| voice.engine == Some(Speaks::Nemo)).map(|voice| voice.device).collect();
        let named = hears.into_iter().chain(speaks.iter().copied()).flatten().next();
        Self { named, hears, speaks }
    }

    /// Where NeMo itself answers. The next port is that of our script, which voices ask.
    fn port(&self, device: Option<Device>) -> u16 {
        if device.or(self.named) == Some(Device::Cpu) { 7782 } else { 7780 }
    }

    /// It loads only what somebody uses.
    fn server(&self, device: Option<Device>) -> Vec<String> {
        let device = device.or(self.named);
        let same = |other: &Option<Device>| other.or(self.named) == device;
        let args = [("-Device", Device::arg(device)), ("-Port", self.port(device).to_string())];
        let mut server = with(script("nemo-server.ps1"), &args);
        server.extend(self.hears.iter().any(same).then(|| "-Hear".to_string()));
        server.extend(self.speaks.iter().any(same).then(|| "-Speak".to_string()));
        server
    }
}

/// The Supertonic programs. A line brings its voice along, so all voices share one. Only the threads are settled when it
/// loads, so there is one for each number of them.
struct Supertonic {
    /// Of whoever names a number first. It also counts for those who name none, so that they share a program.
    named: Option<u8>,
    ports: Vec<(Option<u8>, u16)>,
    /// What the owner wrote for other voices, whose ports are taken.
    written: Vec<String>,
}

impl Supertonic {
    fn new(personas: &[Persona]) -> Self {
        let voices = || personas.iter().filter_map(|persona| persona.voice.as_ref());
        let ours = voices().filter(|voice| voice.engine == Some(Speaks::Supertonic));
        Self {
            named: ours.filter_map(|voice| voice.threads).next(),
            ports: vec![],
            written: voices().flat_map(|voice| voice.server.iter().chain(&voice.command)).cloned().collect(),
        }
    }

    /// Where it answers, and the line that starts it.
    fn server(&mut self, threads: Option<u8>) -> Result<(u16, Vec<String>), String> {
        let threads = threads.or(self.named);
        let known = self.ports.iter().find(|(other, _)| *other == threads).map(|(_, port)| *port);
        let is_free = |port: &u16| {
            !self.ports.iter().any(|(_, taken)| taken == port)
                && !self.written.iter().any(|arg| arg.contains(&port.to_string()))
        };
        let port = known.or_else(|| (VOICES_FROM..).find(is_free)).ok_or("has no port left")?;
        if known.is_none() {
            self.ports.push((threads, port));
        }
        let mut args = vec![("-Port", port.to_string())];
        args.extend(threads.map(|threads| ("-Threads", threads.to_string())));
        Ok((port, with(script("neural-voice.ps1"), &args)))
    }
}

/// Fills in the programs of the mic. One that the owner wrote stays.
pub fn fit_mic(mic: &mut Mic, personas: &[Persona], nemo: &Nemo) -> Result<(), String> {
    let ours = Mic::default();
    let Some(engine) = mic.engine else {
        let set = [
            ("device", mic.device.is_some()),
            ("model", mic.model.is_some()),
            ("threads", mic.threads.is_some()),
            ("name_boost", mic.name_boost != ours.name_boost),
        ];
        if let Some((name, _)) = set.iter().find(|(_, is)| *is) {
            return Err(format!(
                "[mic] `{name}` needs an `engine`. With programs of your own, put it into their lines"
            ));
        }
        if mic.listen.is_empty() && mic.transcribe.is_empty() {
            return Err("[mic] needs an `engine`, \"nemo\" or \"whisper\", or a program of your own in `listen` \
                        or `transcribe`"
                .into());
        }
        if !(mic.listen.is_empty() && mic.record.is_empty()) {
            for (name, moved) in [
                ("hold_key", mic.hold_key != ours.hold_key),
                ("open_key", mic.open_key != ours.open_key),
                ("open", mic.open != ours.open),
                ("min_level", mic.min_level != ours.min_level),
            ] {
                if moved {
                    return Err(format!("[mic] `{name}` is for our own programs. Put it into the line of yours"));
                }
            }
        }
        if mic.listen.is_empty() && mic.record.is_empty() {
            mic.record = ears(mic, &[]);
        }
        return Ok(());
    };
    let written = [("listen", &mic.listen), ("record", &mic.record), ("transcribe", &mic.transcribe)];
    if let Some((name, _)) = written.iter().find(|(_, program)| !program.is_empty()) {
        return Err(format!("[mic] `engine` brings its own programs, so delete that or `{name}`"));
    }
    if !(0.0..=5.0).contains(&mic.name_boost) {
        return Err("[mic] `name_boost` must be 0 to 5".into());
    }
    let (server, ask) = match engine {
        Hears::Nemo => {
            let set = [("model", mic.model.is_some()), ("threads", mic.threads.is_some())];
            if let Some((name, _)) = set.iter().find(|(_, is)| *is) {
                return Err(format!("[mic] `{name}` needs `engine = \"whisper\"`"));
            }
            let address = format!("http://127.0.0.1:{}/v1/audio/transcriptions", nemo.port(mic.device));
            let mut ask = vec![("-Server", address), ("-Language", locale(&mic.language).into())];
            if mic.name_boost > 0.0 {
                // Only names. Taught whole phrases, it put them into what was said.
                let names: Vec<_> =
                    personas.iter().flat_map(Persona::named).map(|name| name.replace(',', " ")).collect();
                ask.extend([("-Names", names.join(",")), ("-NameBoost", mic.name_boost.to_string())]);
            }
            (nemo.server(mic.device), ask)
        }
        Hears::Whisper => {
            if mic.name_boost != ours.name_boost {
                return Err("[mic] `name_boost` needs `engine = \"nemo\"`. Whisper always learns the names".into());
            }
            let mut args = vec![
                ("-Device", Device::arg(mic.device)),
                ("-Language", mic.language.clone()),
                ("-Prompt", spelling(personas)),
            ];
            let model = |model| match model {
                Hearing::Turbo => "turbo",
                Hearing::Small => "small",
                Hearing::Base => "base",
            };
            args.extend(mic.model.map(|which| ("-Model", model(which).to_string())));
            args.extend(mic.threads.map(|threads| ("-Threads", threads.to_string())));
            let address = "http://127.0.0.1:7790/inference".to_string();
            (with(script("whisper-server.ps1"), &args), vec![("-Server", address)])
        }
    };
    if mic.server.is_empty() {
        mic.server = server;
    }
    mic.listen = ears(mic, &ask);
    Ok(())
}

/// Our program that listens, with whom it asks.
fn ears(mic: &Mic, ask: &[(&str, String)]) -> Vec<String> {
    let mut args = vec![("-HoldKey", mic.hold_key.clone()), ("-OpenKey", mic.open_key.clone())];
    args.extend((mic.min_level != Mic::default().min_level).then(|| ("-MinLevel", mic.min_level.to_string())));
    let mut line = with(with(script("listen.ps1"), ask), &args);
    line.extend((!mic.open).then(|| "-Closed".to_string()));
    line
}

/// NeMo names a language with its country. Its two kinds of Spanish and of English are measured as one.
fn locale(language: &str) -> &str {
    match language {
        "es" => "es-ES",
        "en" => "en-US",
        other => other,
    }
}

/// Phrases that teach whisper how the names are written.
fn spelling(personas: &[Persona]) -> String {
    let greet = personas.iter().flat_map(Persona::named).map(|name| format!("Hey {name}, how are you?"));
    let command = personas.first().map(|persona| format!("{}, clear chat.", persona.name));
    greet.chain(command).collect::<Vec<_>>().join(" ")
}

/// Fills in the programs of every voice.
pub fn fit_voices(personas: &mut [Persona], nemo: &Nemo) -> Result<(), String> {
    let mut supertonic = Supertonic::new(personas);
    for persona in personas {
        let language = persona.languages.iter().find_map(|name| Language::named(name));
        let Some(voice) = &mut persona.voice else { continue };
        fit_voice(voice, language.map(Language::code), &mut supertonic, nemo)
            .map_err(|why| format!("[persona.{}.voice] {why}", persona.id))?;
    }
    Ok(())
}

fn fit_voice(
    voice: &mut Voice,
    language: Option<&str>,
    supertonic: &mut Supertonic,
    nemo: &Nemo,
) -> Result<(), String> {
    let sound = [
        ("pitch", voice.pitch, 0.0, -12.0, 12.0),
        ("robot", voice.robot, 0.0, 0.0, 1.0),
        ("speed", voice.speed, SPEED, 0.5, 2.0),
    ];
    let changed = |name: &str| sound.iter().any(|(other, value, usual, ..)| *other == name && value != usual);
    let Some(engine) = voice.engine else {
        if voice.command.is_empty() {
            return Err("needs an `engine`, \"nemo\" or \"supertonic\", or a `command` of your own".into());
        }
        let set = [
            ("voice", voice.voice.is_some()),
            ("device", voice.device.is_some()),
            ("steps", voice.steps.is_some()),
            ("threads", voice.threads.is_some()),
        ];
        if let Some((name, _)) = set.iter().find(|(_, is)| *is) {
            return Err(format!("`{name}` needs an `engine`. With a `command`, put it into that line"));
        }
        let set = sound.iter().find(|(name, ..)| changed(name));
        return set.map_or(Ok(()), |(name, ..)| Err(format!("`{name}` needs an `engine`")));
    };
    if !(voice.command.is_empty() && voice.server.is_empty()) {
        return Err("`engine` brings its own programs, so delete either that or `command` and `server`".into());
    }
    for (name, value, _, least, most) in sound {
        if !(least..=most).contains(&value) {
            return Err(format!("`{name}` must be {least} to {most}"));
        }
    }
    match engine {
        Speaks::Nemo => {
            // Its server takes no speed, and our way to a higher voice needs one.
            let set = [
                ("pitch", changed("pitch")),
                ("speed", changed("speed")),
                ("steps", voice.steps.is_some()),
                ("threads", voice.threads.is_some()),
            ];
            if let Some((name, _)) = set.iter().find(|(_, is)| *is) {
                return Err(format!("`{name}` needs `engine = \"supertonic\"`"));
            }
            let mut address = format!("http://localhost:{}/?robot={}", nemo.port(voice.device) + 1, voice.robot);
            match &voice.voice {
                // Which ones there are, only its model knows. It goes into an address.
                Some(Which::Name(name))
                    if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) =>
                {
                    address += &format!("&voice={name}");
                }
                Some(_) => return Err("`voice` must be the name of a voice of NeMo, like \"Sofia\"".into()),
                None => {}
            }
            address.extend(language.map(|code| format!("&language={code}")));
            voice.server = nemo.server(voice.device);
            voice.command = ask(address);
        }
        Speaks::Supertonic => {
            if voice.device == Some(Device::Gpu) {
                return Err(
                    "`engine = \"supertonic\"` runs only on the processor. Delete `device`, or use \"nemo\"".into()
                );
            }
            let number = match voice.voice {
                Some(Which::Number(number @ 0..=9)) => number,
                None => 0,
                Some(_) => return Err("`voice` must be a number from 0 to 9".into()),
            };
            for (name, value, most) in [("steps", voice.steps, 50), ("threads", voice.threads, 64)] {
                if value.is_some_and(|value| !(1..=most).contains(&value)) {
                    return Err(format!("`{name}` must be 1 to {most}"));
                }
            }
            let (port, server) = supertonic.server(voice.threads)?;
            let mut address = format!(
                "http://localhost:{port}/?voice={number}&pitch={}&robot={}&speed={}",
                voice.pitch, voice.robot, voice.speed
            );
            address.extend(voice.steps.map(|steps| format!("&steps={steps}")));
            address.extend(language.map(|code| format!("&language={code}")));
            voice.server = server;
            voice.command = ask(address);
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
        assert!(
            server.ends_with(&format!("whisper-server.ps1 -Device auto -Language auto -Prompt {names}")),
            "{server}"
        );
    }

    #[test]
    fn a_written_program_stays_and_a_recording_is_ours_unless_written() {
        let [listen, record, transcribe, server] = mic("transcribe = ['curl']\nserver = ['serve']").unwrap();
        assert!(record.ends_with("listen.ps1 -HoldKey F9 -OpenKey F10") && listen.is_empty());
        assert_eq!([transcribe, server], ["curl", "serve"]);
        let [listen, record, ..] = mic("listen = ['hear']").unwrap();
        assert_eq!([listen, record], ["hear", ""]);
        // An engine that is slow on this PC can be changed without the rest.
        assert_eq!(mic("engine = 'whisper'\nserver = ['mine']").unwrap()[3], "mine");
    }

    #[test]
    fn the_names_are_taught_and_what_is_misheard_is_not() {
        let mic = |more: &str| {
            let ene = ENE.replace("name = 'Ene'", "name = 'Ene'\nnicknames = ['Enecita']\nheard_as = ['yeni']");
            Config::parse(&format!("{ene}[mic]\n{more}")).unwrap().mic.unwrap()
        };
        let listen = mic("engine = 'nemo'\nname_boost = 1.5").listen.join(" ");
        assert!(listen.contains("-Names Ene,Enecita -NameBoost 1.5 "), "{listen}");
        assert!(!mic("engine = 'nemo'\nname_boost = 0").listen.join(" ").contains("-Names"));
        let server = mic("engine = 'whisper'").server.join(" ");
        assert!(server.contains("Hey Enecita, how are you?") && !server.contains("yeni"), "{server}");
    }

    #[test]
    fn the_mic_can_start_closed_and_whisper_has_its_model() {
        let more = "engine = 'whisper'\nmodel = 'small'\nthreads = 8\nopen = false\nmin_level = 500";
        let [listen, .., server] = mic(more).unwrap();
        assert!(listen.ends_with("-OpenKey F10 -MinLevel 500 -Closed"), "{listen}");
        assert!(server.ends_with("-Model small -Threads 8"), "{server}");
    }

    #[test]
    fn a_device_reaches_the_engine() {
        for (device, arg) in [("gpu", "-Device gpu"), ("cpu", "-Device cpu")] {
            for engine in ["whisper", "nemo"] {
                let [.., server] = mic(&format!("engine = '{engine}'\ndevice = '{device}'")).unwrap();
                assert!(server.contains(arg), "{server}");
            }
        }
    }

    #[test]
    fn nemo_hears_in_a_language_with_its_country() {
        let [listen, .., server] = mic("engine = 'nemo'\nlanguage = 'es'").unwrap();
        let asks = "listen.ps1 -Server http://127.0.0.1:7780/v1/audio/transcriptions -Language es-ES -Names Ene,Kaz \
                    -NameBoost 2 -HoldKey F9";
        assert!(listen.contains(asks), "{listen}");
        assert!(server.ends_with("nemo-server.ps1 -Device auto -Port 7780 -Hear"), "{server}");
        assert!(mic("engine = 'nemo'").unwrap()[0].contains("-Language auto "));
        assert!(mic("engine = 'nemo'\nlanguage = 'es-US'").unwrap()[0].contains("-Language es-US "));
    }

    /// The servers of the mic, Ene and Kaz, all with NeMo.
    fn nemo(mic: &str, ene: &str, kaz: &str) -> [String; 3] {
        let voice = |more: &str| format!("voice = {{ engine = 'nemo'{more} }}\n");
        let text = format!("{ENE}{}{KAZ}{}[mic]\nengine = 'nemo'\n{mic}", voice(ene), voice(kaz));
        let config = Config::parse(&text).unwrap();
        let voices: Vec<_> = config
            .cast()
            .unwrap()
            .unwrap()
            .personas()
            .iter()
            .map(|p| p.voice.as_ref().unwrap().server.join(" "))
            .collect();
        [config.mic.unwrap().server.join(" "), voices[0].clone(), voices[1].clone()]
    }

    #[test]
    fn one_nemo_does_every_job_on_a_device() {
        let [mic, ene, kaz] = nemo("", ", voice = 'Sofia'", "");
        assert!(mic.ends_with("-Device auto -Port 7780 -Hear -Speak"), "{mic}");
        assert!(ene == mic && kaz == mic);
        // Whoever names no device goes where the others are.
        let [mic, ene, kaz] = nemo("", "", ", device = 'gpu'");
        assert!(mic.ends_with("-Device gpu -Port 7780 -Hear -Speak"), "{mic}");
        assert!(ene == mic && kaz == mic);
        let [mic, ene, kaz] = nemo("device = 'cpu'", ", device = 'gpu'", ", device = 'gpu'");
        assert!(mic.ends_with("-Device cpu -Port 7782 -Hear"), "{mic}");
        assert!(ene.ends_with("-Device gpu -Port 7780 -Speak") && kaz == ene, "{ene}");
    }

    #[test]
    fn a_voice_of_nemo_is_chosen_with_each_line() {
        let two = voices("engine = 'nemo', voice = 'Sofia', robot = 0.6", "engine = 'nemo', device = 'cpu'").unwrap();
        assert!(two[0].0.ends_with("http://localhost:7783/?robot=0.6&voice=Sofia"), "{}", two[0].0);
        assert!(two[1].0.ends_with("http://localhost:7783/?robot=0&language=en"), "{}", two[1].0);
    }

    #[test]
    fn a_mic_that_says_two_things_is_refused() {
        for (wrong, says) in [
            ("engine = 'whisper'\nrecord = ['x']", "delete that or `record`"),
            ("record = ['x']\ntranscribe = ['x']\nhold_key = 'F8'", "`hold_key` is for our own programs"),
            ("engine = 'windows'", "expected `nemo` or `whisper`"),
            ("", "[mic] needs an `engine`, \"nemo\" or \"whisper\""),
            ("record = ['x']", "[mic] needs an `engine`"),
            ("listen = ['x']\ndevice = 'gpu'", "`device` needs an `engine`"),
            ("engine = 'nemo'\nmodel = 'turbo'", "`model` needs `engine = \"whisper\"`"),
            ("engine = 'nemo'\nname_boost = 9", "`name_boost` must be 0 to 5"),
            ("engine = 'whisper'\nname_boost = 3", "`name_boost` needs `engine = \"nemo\"`"),
            ("listen = ['x']\nopen = false", "`open` is for our own programs"),
            ("engine = 'nemo'\ndevice = 'npu'", "expected `gpu` or `cpu`"),
            ("engine = 'vosk'", "expected `nemo` or `whisper`"),
        ] {
            let why = mic(wrong).unwrap_err();
            assert!(why.contains(says), "{wrong}: {why}");
        }
    }

    #[test]
    fn all_supertonic_voices_share_a_program_and_each_line_says_which_it_is() {
        let two = |ene: &str, kaz: &str| {
            let voice = |more: &str| format!("engine = 'supertonic'{more}");
            <[_; 2]>::try_from(voices(&voice(ene), &voice(kaz)).unwrap()).unwrap()
        };
        let [(ene, enes), (kaz, kazs)] = two(", voice = 1, pitch = 3, robot = 0.6, steps = 5", "");
        assert!(enes.ends_with("neural-voice.ps1 -Port 7791") && kazs == enes, "{enes} {kazs}");
        let asks = "-o {out} http://localhost:7791/?voice=1&pitch=3&robot=0.6&speed=1.05&steps=5";
        assert!(ene.ends_with(asks), "{ene}");
        assert!(kaz.ends_with("7791/?voice=0&pitch=0&robot=0&speed=1.05&language=en"), "{kaz}");
        // Whoever names no threads goes where the others are.
        let [(_, enes), (_, kazs)] = two("", ", threads = 2");
        assert!(enes.ends_with("-Port 7791 -Threads 2") && kazs == enes, "{enes} {kazs}");
        let [(_, enes), (kaz, kazs)] = two(", threads = 6", ", threads = 2");
        assert!(enes.ends_with("-Port 7791 -Threads 6") && kazs.ends_with("-Port 7792 -Threads 2"), "{enes} {kazs}");
        assert!(kaz.contains("localhost:7792/?voice=0"), "{kaz}");
        let written = "command = ['curl', 'http://localhost:7791/']";
        assert!(
            voices(written, "engine = 'supertonic', device = 'cpu'").unwrap()[1].0.contains(":7792/"),
            "that port is taken"
        );
    }

    #[test]
    fn supertonic_still_answers_to_its_old_name() {
        let [old, new] = ["natural", "supertonic"].map(|name| voices(&format!("engine = '{name}'"), "command = ['x']"));
        assert_eq!(old.unwrap(), new.unwrap());
    }

    #[test]
    fn a_voice_that_cannot_work_is_refused() {
        for (wrong, says) in [
            ("volume = 1", "[persona.ene.voice] needs an `engine`"),
            ("command = ['x'], pitch = 2", "`pitch` needs an `engine`"),
            ("command = ['x'], voice = 2", "`voice` needs an `engine`"),
            ("engine = 'supertonic', command = ['x']", "delete either"),
            ("engine = 'supertonic', voice = 10", "a number from 0 to 9"),
            ("engine = 'supertonic', voice = 'Ana'", "a number from 0 to 9"),
            ("engine = 'supertonic', pitch = 13", "`pitch` must be -12 to 12"),
            ("engine = 'supertonic', speed = nan", "`speed` must be 0.5 to 2"),
            ("engine = 'windows'", "expected one of `nemo`"),
            ("engine = 'supertonic', device = 'gpu'", "only on the processor"),
            ("command = ['x'], device = 'cpu'", "`device` needs an `engine`"),
            ("engine = 'nemo', speed = 1.2", "`speed` needs `engine = \"supertonic\"`"),
            ("engine = 'nemo', pitch = 2", "`pitch` needs `engine = \"supertonic\"`"),
            ("engine = 'nemo', steps = 5", "`steps` needs `engine = \"supertonic\"`"),
            ("engine = 'supertonic', steps = 0", "`steps` must be 1 to 50"),
            ("command = ['x'], threads = 2", "`threads` needs an `engine`"),
            ("engine = 'nemo', robot = 2", "`robot` must be 0 to 1"),
            ("engine = 'nemo', voice = 1", "the name of a voice of NeMo"),
            ("engine = 'nemo', voice = 'a&b'", "the name of a voice of NeMo"),
        ] {
            let why = voices(wrong, "engine = 'supertonic'").unwrap_err();
            assert!(why.contains(says), "{wrong}: {why}");
        }
    }
}
