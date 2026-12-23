//! What a viewer can do here, besides voting while a vote is open.

use crate::{cast::Cast, config::Config};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Can {
    /// Call the persona with this name, who answers.
    Call(String),
    /// Be read aloud.
    BeRead,
    /// Leave a question that is put to the host.
    Ask,
    /// Light a pulse with each message.
    Pulse,
}

/// Only what is turned on, and what happens without a command from the host.
pub fn can(config: &Config) -> Vec<Can> {
    let answering = config.cast().filter(|_| config.responder.is_some());
    let calls = answering.iter().flat_map(Cast::members).map(|member| Can::Call(member.who.name.clone()));
    let reads = config.voice.is_some() && config.reader.as_ref().is_some_and(|r| r.every > 0);
    let asks = config.digest.as_ref().is_some_and(|d| d.ask && d.every_minutes > 0);
    let rest = [(reads, Can::BeRead), (asks, Can::Ask), (config.lens.is_some(), Can::Pulse)];
    calls.chain(rest.into_iter().filter(|(on, _)| *on).map(|(_, can)| can)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewers_can_do_only_what_is_turned_on_and_needs_no_host() {
        let can = |text: &str| can(&Config::parse(text).unwrap());
        let voice = "[voice]\ncommand = ['v']\n";
        let cast = "[persona]\n[claude]\napi_key = 'k'\n[cast.kaz]\nname = 'Kaz'\ncharacter = 'x'\n";
        assert_eq!(can(&format!("{cast}[responder]")), [Can::Call("Ene".into()), Can::Call("Kaz".into())]);
        assert_eq!(can(&format!("{cast}[reader]\n{voice}[lens]\n[digest]")), [Can::BeRead, Can::Ask, Can::Pulse]);
        assert_eq!(can(&format!("{cast}[reader]\n[vote]\n[events]\n[chat]\n[idle]")), [], "nothing is read aloud");
        let by_hand = format!("{cast}{voice}[reader]\nevery = 0\n[digest]\nevery_minutes = 0");
        assert_eq!(can(&by_hand), [], "these wait for the host's command");
        assert_eq!(can(&format!("{cast}[digest]\nask = false")), []);
    }
}
