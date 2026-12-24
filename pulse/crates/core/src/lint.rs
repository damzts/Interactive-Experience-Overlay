//! Start-up checks on the passes: mistakes here are security holes at run time.

use crate::pass::Pass;
use pulse_wire::topic;

/// Topics whose meaning depends on who said them, so only one node may say each.
pub const RESERVED: [&str; 14] = [
    "twitch.chat",
    "twitch.ignored",
    "twitch.event",
    "twitch.removed",
    "host.heard",
    "host.hearing",
    "host.cmd",
    "host.now",
    "persona.speak",
    "persona.done",
    "cue.audio",
    "vote.open",
    "vote.result",
    "vote.soon",
];

pub fn lint(passes: &[Pass]) -> Result<(), String> {
    for reserved in RESERVED {
        let sayers: Vec<&str> =
            passes.iter().filter(|p| topic::matches_any(&p.say, reserved)).map(|p| p.who.as_str()).collect();
        if sayers.len() > 1 {
            return Err(format!("only one pass may say {reserved}, but these do: {}", sayers.join(", ")));
        }
    }
    Ok(())
}
