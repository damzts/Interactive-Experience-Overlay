//! What a viewer can do here, besides voting while a vote is open.

use crate::{cast::Cast, config::Config, effects};
use pulse_wire::world::By;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Can {
    /// Call the persona with this name, who answers.
    Call(String),
    BeRead,
    /// Leave a question that is put to the host.
    Ask,
    /// Have the world move with each message.
    Stir,
    /// Bring one of these effects, by name.
    Effect(Vec<String>),
}

/// Only what is turned on, and what happens without a command from the host.
pub fn can(config: &Config) -> Vec<Can> {
    // `Config` refuses a cast that cannot work.
    let cast = config.cast().ok().flatten();
    let answering = cast.iter().filter(|_| config.responder.is_some());
    let calls = answering.flat_map(Cast::personas).map(|persona| Can::Call(persona.name.clone()));
    let reader = config.reader.as_ref().filter(|reader| reader.every > 0).zip(cast.as_ref());
    let reads = reader.is_some_and(|(reader, cast)| cast.doing(&reader.who).any(|p| cast.voice(p).is_some()));
    let asks = config.digest.as_ref().is_some_and(|d| d.ask && d.every_minutes > 0);
    let rest = [(reads, Can::BeRead), (asks, Can::Ask), (config.world.shows("crowd"), Can::Stir)];
    let open: Vec<String> = effects::open_to(&config.effects(), By::Viewer).into_iter().map(|e| e.name).collect();
    let brings = (!open.is_empty()).then_some(Can::Effect(open));
    calls.chain(rest.into_iter().filter(|(on, _)| *on).map(|(_, can)| can)).chain(brings).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewers_can_do_only_what_is_turned_on_and_needs_no_host() {
        let with = |text: &str, world: &str| can(&Config::read(text, Some(world)).unwrap());
        let can = |text: &str| with(text, "");
        let voice = "[persona.ene.voice]\ncommand = ['v']\n";
        let cast = "[claude]\napi_key = 'k'\n[cast]\nmain = 'ene'\n[persona.ene]\nname = 'Ene'\ncharacter = 'x'\n\
                    [persona.kaz]\nname = 'Kaz'\ncharacter = 'x'\n";
        assert_eq!(can(&format!("{cast}[responder]")), [Can::Call("Ene".into()), Can::Call("Kaz".into())]);
        assert_eq!(
            with(&format!("{cast}[reader]\n{voice}[digest]"), "[components.wires]"),
            [Can::BeRead, Can::Ask, Can::Stir]
        );
        assert_eq!(can(&format!("{cast}[reader]\n[vote]\n[events]\n[chat]\n[idle]")), [], "nothing is read aloud");
        let his = "[persona.kaz.voice]\ncommand = ['v']\n[reader]\n";
        assert_eq!(can(&format!("{cast}{his}")), [], "she reads, and only he has a voice");
        assert_eq!(can(&format!("{cast}{his}who = ['ene', 'kaz']")), [Can::BeRead]);
        assert_eq!(can(&format!("{cast}{voice}[reader]\nwho = ['kaz']")), [Can::BeRead], "in her voice");
        let by_hand = format!("{cast}{voice}[reader]\nevery = 0\n[digest]\nevery_minutes = 0");
        assert_eq!(can(&by_hand), [], "these wait for the host's command");
        assert_eq!(can(&format!("{cast}[digest]\nask = false")), []);
        assert_eq!(with("[chat]", "[effects.rain]\nby = ['viewer']"), [Can::Effect(vec!["rain".into()])]);
    }
}
