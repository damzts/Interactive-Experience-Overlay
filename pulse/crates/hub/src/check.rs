//! `pulse --check`: whether what the config names is there, before the stream needs it. It reads
//! and looks. It runs no program and no node, and asks nobody but GitHub, where looking is free.

use super::{Setup, claude, fake_github, kit, phrasebook, twitch_login};
use pulse_agents::{DigestNode, ResponderNode, SessionRunner, TaskRunner, check_github};
use pulse_hub::{Pass, gate, host::pass_of};
use pulse_link::{Node, program};
use pulse_persona::{
    CastNode, ChatReaderNode, HostCaption, HostGate, IdleNode, MouthNode, NowNode, Presenter, ThanksNode, ViewerGate,
    VoiceNode, host_mic::HostMic,
};
use pulse_settings::{
    cast::Cast,
    config::{Config, Feature, Need, When},
    effects, own, prompts, system,
};
use pulse_twitch::{TwitchNode, login};
use pulse_wire::{
    host::{Cmd, Command},
    topic,
    world::By,
};
use pulse_world::{
    Backstage, ChatWall, CrowdNode, DeskNode, EveningNode, FlowNode, Herald, HintsNode, RulesNode, ThemeNode, VoteNode,
    WorldKeeper,
};
use std::{collections::BTreeSet, net::TcpListener, path::Path};

/// What was looked at, and what to do if it is broken.
type Found = (String, Result<(), String>);

pub async fn check(setup: &Setup) -> Vec<Found> {
    look(setup, &setup.config.features()).await
}

/// Each of `features` that is on has a line, whatever else there is to say about it.
async fn look(setup: &Setup, features: &[Feature<'_>]) -> Vec<Found> {
    let on: Vec<_> = features.iter().filter(|feature| feature.table.is_some()).collect();
    // `Config` refuses a cast that cannot work.
    let cast = setup.config.cast().ok().flatten();
    let mut found = address_and_page(setup);
    found.extend([system::FILE, prompts::FILE].map(|file| (shipped(setup, file), Ok(()))));
    found.push((world(setup), Ok(())));
    found.extend(own().map(|told| (told, Ok(()))));
    found.extend(pictures(setup));
    found.extend(twitch(setup));
    // Comes after the features with nothing more to say.
    let mut more: Vec<Found> = {
        let told = setup.config.waiting().into_iter().chain(setup.config.unasked()).chain(setup.config.off_but_seen());
        told.map(|told| (told, Ok(()))).collect()
    };
    let media = setup.config.media().map(|media| (media, setup.home.join(media)));
    if let Some((media, dir)) = &media {
        let is = dir.is_dir().then_some(());
        let why = || format!("there is no folder {}. Make it or correct `media`", dir.display());
        more.push((format!("[cast] media {media:?}"), is.ok_or_else(why)));
    }
    if let Some(cast) = &cast {
        more.extend(on_stage(cast, &setup.home, &media.map(|(_, dir)| dir).unwrap_or_default()));
    }
    more.extend(mic(setup));
    if let Some(cast) = &cast {
        more.extend(lines(setup, cast));
    }
    // The error may quote the key, so it is not passed on.
    let key = || claude(setup).map(drop).map_err(|_| "`api_key` under [claude] is not a key. Paste it again".into());
    let with_key = on.iter().filter(|feature| feature.needs.contains(&Need::Key));
    more.extend(with_key.map(|feature| (format!("[{}] key, not tried", feature.name), key())));
    more.extend(clashes(setup));
    more.extend(unheard(setup));
    let programs = setup.passes.all().iter().filter(|pass| !pass.run.is_empty());
    more.extend(
        programs.map(|pass| (format!("[[pass]] {}, its `run`", pass.who), program::find(&pass.run, &setup.home))),
    );
    more.extend(jobs(setup).await);

    let about = |what: &str, name: &str| {
        let rest = what.strip_prefix('[').and_then(|what| what.strip_prefix(name));
        rest.is_some_and(|rest| rest.starts_with([']', '.']))
    };
    let told = |name: &str| found.iter().chain(&more).any(|(what, _)| about(what, name));
    let plain = on.iter().filter(|feature| !told(feature.name));
    let plain: Vec<Found> = plain.map(|feature| (format!("[{}]", feature.name), Ok(()))).collect();
    found.into_iter().chain(plain).chain(more).collect()
}

/// The pass of the owner's rules, which is all that they name.
pub fn rules(config: &Config) -> Pass {
    let say = config.when.iter().flat_map(When::says).collect();
    let mut hear: Vec<String> = config.when.iter().filter_map(|rule| rule.hear.clone()).collect();
    if config.when.iter().any(When::looks_at_the_stage) {
        hear.push("stage.**".into());
    }
    Pass { say, hear, ..pass_of::<RulesNode>() }
}

/// The passes of all that is on, built in or the owner's.
pub fn everybody(setup: &Setup) -> Vec<Pass> {
    [built_in(&setup.config), setup.passes.all().to_vec()].concat()
}

/// Whether one of these does the command, other than a rule.
pub fn is_done(cmd: &Cmd, nodes: &[Pass]) -> bool {
    let does = |node: &Pass| {
        // The mouth hears every command, to know the answers to them.
        let own = node.who != MouthNode::WHO || matches!(cmd.cmd, Command::Say | Command::Shush);
        own && node.who != RulesNode::WHO && topic::matches_any(&node.hear, &cmd.topic())
    };
    nodes.iter().any(does)
}

/// The commands of rules that nobody would hear, and the topics that they hear and nobody says, each with what to do.
pub fn unheard(setup: &Setup) -> Vec<Found> {
    let nodes = everybody(setup);
    let cmds = setup.config.when.iter().flat_map(When::commands).filter(|cmd| cmd.cmd != Command::Effect);
    let words: BTreeSet<_> = cmds.filter(|cmd| !is_done(cmd, &nodes)).map(|cmd| cmd.cmd.word()).collect();
    let why = "nothing that is on does it. Turn its table on, or let a program hear it";
    let lost = words.into_iter().map(|word| (format!("[[when]] does !{word}"), Err(why.into())));

    let is_said = |hear: &str| nodes.iter().flat_map(|node| &node.say).any(|say| topic::meet(say, hear));
    let hears: BTreeSet<_> = setup.config.when.iter().filter_map(|rule| rule.hear.as_deref()).collect();
    let why = "nothing that is on says that. Correct the topic, turn on what says it, or let a program say it";
    let silent = hears.into_iter().filter(|hear| !is_said(hear));
    lost.chain(silent.map(|hear| (format!("[[when]] hears {hear:?}"), Err(why.into())))).collect()
}

/// The passes of the nodes that the hub starts with these settings. A test compares them with a real start.
pub fn built_in(config: &Config) -> Vec<Pass> {
    let cast = config.cast().ok().flatten();
    let on_stage = cast.is_some();
    let voices = cast.iter().flat_map(Cast::personas).any(|persona| persona.voice.is_some());
    let viewers = !effects::open_to(&config.effects(), By::Viewer).is_empty();
    let nodes = [
        (true, pass_of::<ThemeNode>()),
        (true, pass_of::<WorldKeeper>()),
        (true, pass_of::<Herald>()),
        (true, pass_of::<CrowdNode>()),
        (true, pass_of::<FlowNode>()),
        (true, pass_of::<EveningNode>()),
        (!config.when.is_empty(), rules(config)),
        (config.chat.is_some(), pass_of::<ChatWall>()),
        (viewers, pass_of::<ViewerGate>()),
        (config.hints.is_some(), pass_of::<HintsNode>()),
        (config.vote.is_some(), pass_of::<VoteNode>()),
        (config.backstage.is_some(), pass_of::<Backstage>()),
        (config.desk.is_some(), pass_of::<DeskNode>()),
        (on_stage, pass_of::<CastNode>()),
        (on_stage, pass_of::<Presenter>()),
        (on_stage, pass_of::<MouthNode>()),
        (on_stage, pass_of::<NowNode>()),
        (on_stage, pass_of::<HostGate>()),
        (voices, pass_of::<VoiceNode>()),
        (config.reader.is_some(), pass_of::<ChatReaderNode>()),
        (config.idle.is_some(), pass_of::<IdleNode>()),
        (config.events.is_some(), pass_of::<ThanksNode>()),
        (config.digest.is_some(), pass_of::<DigestNode>()),
        (config.responder.is_some(), pass_of::<ResponderNode>()),
        (config.session.is_some(), pass_of::<SessionRunner>()),
        (config.task.is_some(), pass_of::<TaskRunner>()),
        (config.mic.is_some(), pass_of::<HostMic>()),
        (config.mic.as_ref().is_some_and(|mic| mic.captions), pass_of::<HostCaption>()),
        (config.twitch.is_some(), pass_of::<TwitchNode>()),
    ];
    nodes.into_iter().filter_map(|(on, pass)| on.then_some(pass)).collect()
}

/// What the start refuses, because a pass of the owner gets in the way of a node that is on.
fn clashes(setup: &Setup) -> Vec<Found> {
    let mut passes = setup.passes.clone();
    let refused = built_in(&setup.config).into_iter().filter_map(|pass| {
        let what = format!("[[pass]] or [[when]] and `{}`, which comes with Pulse", pass.who);
        Some((what, Err(passes.admit(pass).err()?)))
    });
    refused.collect()
}

fn address_and_page(setup: &Setup) -> Vec<Found> {
    let free = TcpListener::bind(setup.bind)
        .map(drop)
        .map_err(|e| format!("{e}. Close the other Pulse or program that uses it, or change `bind`"));
    let page = gate::has_page();
    let page = page.then_some(()).ok_or("this pulse was built without its `world` folder. Build it again".into());
    vec![(format!("address {}", setup.bind), free), ("overlay page".into(), page)]
}

/// `setup` refuses a file that cannot work.
fn shipped(setup: &Setup, file: &str) -> String {
    let there = setup.home.join(file).exists();
    let which = if there { "" } else { " is not there, so what Pulse was built with counts" };
    format!("{file}{which}")
}

/// What the owner's folder adds, if there is one.
fn own() -> Option<String> {
    let own = own::get();
    let components = own.components.iter().map(|one| format!("component {}", one.name));
    let effects = own.effects.iter().map(|one| format!("effect {}", one.name));
    let themes = own.themes.iter().map(|one| format!("theme {}", one.name()));
    let all: Vec<_> = components.chain(effects).chain(themes).collect();
    (!all.is_empty()).then(|| format!("{}, with {}", own::FOLDER, all.join(", ")))
}

/// Those that effects are made of. The start refuses what is broken here, as it does an effect without its file.
pub fn pictures(setup: &Setup) -> Vec<Found> {
    let media = setup.config.media();
    let is = |file: &str| {
        let media = media.ok_or("it needs `media` under [cast], the folder the pictures are in")?;
        picture(&setup.home.join(media), file, "`pictures`")
    };
    let effects = setup.config.effects();
    let all = effects.iter().flat_map(|effect| effect.pictures.iter().map(|file| (&effect.name, file)));
    all.map(|(name, file)| (format!("effect {name}, picture {file:?}"), is(file))).collect()
}

/// `Config` refuses a file that cannot work.
fn world(setup: &Setup) -> String {
    let on = setup.config.world.names();
    let on = if on.is_empty() { "no component".into() } else { on.join(", ") };
    format!("world, with {on}")
}

fn twitch(setup: &Setup) -> Vec<Found> {
    let Some(twitch) = &setup.config.twitch else { return vec![] };
    let follows = match twitch.client_id() {
        Some(id) => ("[twitch] login for follows, not tried".into(), login::missing(&twitch_login(setup), id)),
        None => ("[twitch] no news of follows, because there is no `client_id`".into(), Ok(())),
    };
    vec![(format!("[twitch] {}, not looked up on Twitch", twitch.channel), Ok(())), follows]
}

/// The pictures and voices of the personas.
fn on_stage(cast: &Cast, home: &Path, media: &Path) -> Vec<Found> {
    let mut found: Vec<Found> = vec![];
    let mut add = |what: String, is: Result<(), String>| found.push((what, is));
    add(format!("[cast] main is {}", cast.main().id), Ok(()));
    for persona in cast.personas() {
        let table = format!("persona.{}", persona.id);
        add(format!("[{table}]"), Ok(()));
        if persona.avatar.all().next().is_none() {
            add(format!("[{table}] has no `avatar`, so only its words are on screen"), Ok(()));
        }
        for (what, file) in persona.avatar.all() {
            add(format!("[{table}] {what} picture {file:?}"), picture(media, file, "`avatar`"));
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
    found
}

fn mic(setup: &Setup) -> Vec<Found> {
    let Some(mic) = &setup.config.mic else { return vec![] };
    let mut programs = vec![("listen", &mic.listen)];
    if !mic.server.is_empty() {
        programs.push(("server", &mic.server));
    }
    let found = |(what, command): (_, &Vec<_>)| (format!("[mic] {what}"), program::find(command, &setup.home));
    programs.into_iter().map(found).collect()
}

/// The phrasebooks, and whether everybody who fills the quiet has a line.
fn lines(setup: &Setup, cast: &Cast) -> Vec<Found> {
    let config = &setup.config;
    let mut found = vec![];
    let book = |file: &str| phrasebook(setup, file, cast, 0);
    for (table, file) in [
        ("idle", config.idle.as_ref().map(|t| &t.phrasebook)),
        ("events", config.events.as_ref().map(|t| &t.phrasebook)),
    ] {
        let Some(file) = file else { continue };
        let book = book(file);
        let absent: Vec<_> = book.iter().flat_map(|book| book.absent()).collect();
        let absent = match absent.as_slice() {
            [] => String::new(),
            ids => format!(", which also has lines for somebody who is not on stream: {}", ids.join(", ")),
        };
        found.push((format!("[{table}] {file:?}{absent}"), book.map(drop)));
    }
    if let Some(idle) = &config.idle
        && let Ok(book) = book(&idle.phrasebook)
    {
        for persona in cast.doing(&idle.who) {
            let why = "has no line that it may say. Add a [[line]] without `event`, in one of its `languages`, \
                       and with nobody or with this id in `who`";
            let is = book.is_for(persona).then_some(()).ok_or(format!("{:?} {why}", idle.phrasebook));
            found.push((format!("[idle] lines for {}", persona.id), is));
        }
    }
    found
}

async fn jobs(setup: &Setup) -> Vec<Found> {
    let config = &setup.config;
    let mut found = vec![];
    let kit = kit(setup).check().into_iter();
    found.extend(kit.map(|(what, is)| (format!("{what}, what it gives to Claude"), is)));
    if config.task.is_some() {
        // The config is refused without its id and token.
        found.push(("[task] routine on your Claude subscription, not tried".into(), Ok(())));
    }
    if let Some(github) = &config.github {
        let is = match github.github_token.reveal() {
            None => Err("`github_token` is empty. docs/claude/jobs.md says how to make one".into()),
            Some(_) => check_github(github, fake_github().as_deref()).await,
        };
        found.push(("[github] token, repo and base, looked up on GitHub".into(), is));
    }
    found
}

fn picture(dir: &Path, file: &str, setting: &str) -> Result<(), String> {
    if gate::picture(file).is_none() {
        return Err("the overlay shows only webp, png, jpg and gif, by a path inside `media` with `/`".into());
    }
    let path = dir.join(file);
    if path.is_file() {
        Ok(())
    } else {
        Err(format!("there is no file {}. Put it there or correct {setting}", path.display()))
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

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_settings::config::Plain;

    #[tokio::test]
    async fn a_feature_that_is_only_on_the_list_has_a_line() {
        let home = std::env::temp_dir().join(format!("pulse-check-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let file = home.join("pulse.toml");
        std::fs::write(&file, "[chat]\n[twitch]\nchannel = 'c'\n").unwrap();
        std::fs::write(home.join("world.toml"), "[views.wide]\ncaption = {}\npersona = {}").unwrap();
        let args = ["--check", "--bind", "127.0.0.1:0", "--config", file.to_str().unwrap()].map(String::from);
        let setup = crate::setup(args.into_iter()).unwrap_or_else(|why| panic!("{why}"));
        std::fs::remove_dir_all(&home).unwrap();

        let mut features = setup.config.features();
        features.push(Feature { name: "doorman", needs: &[], table: Some(&Plain {}) });
        features.push(Feature { name: "butler", needs: &[], table: None });
        let found: Vec<_> = look(&setup, &features).await.into_iter().map(|(what, _)| what).skip(5).collect();
        let waits = |name: &str| format!("the component {name} has nothing to show without [persona] in pulse.toml");
        let (caption, persona) = (waits("caption"), waits("persona"));
        let twitch =
            ["[twitch] c, not looked up on Twitch", "[twitch] no news of follows, because there is no `client_id`"];
        assert_eq!(found, [&twitch[..], &["[chat]", "[doorman]", &caption, &persona]].concat());
    }
}
