//! Start-up checks on the passes: mistakes here are security holes at run time.

use crate::pass::Pass;
use pulse_wire::topic;

/// At most one pass may say each topic of `reserved`, and each that a pass has for itself.
pub fn lint(passes: &[Pass], reserved: &[&str]) -> Result<(), String> {
    for pass in passes {
        if let Some(sole) = pass.sole.iter().find(|sole| !topic::valid(sole) || !topic::matches_any(&pass.say, sole)) {
            return Err(format!(
                "{} has {sole:?} in `sole`. Write whole topics there, and only what is in its `say`",
                pass.who
            ));
        }
    }
    let own = passes.iter().flat_map(|pass| &pass.sole).map(String::as_str);
    for topic in reserved.iter().copied().chain(own) {
        let sayers: Vec<&str> =
            passes.iter().filter(|p| topic::matches_any(&p.say, topic)).map(|p| p.who.as_str()).collect();
        if sayers.len() > 1 {
            return Err(format!("only one pass may say {topic}, but these do: {}", sayers.join(", ")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pass(who: &str, say: &str, sole: &[&str]) -> Pass {
        let sole = sole.iter().map(|topic| topic.to_string()).collect();
        Pass { who: who.into(), say: vec![say.into()], sole, ..Pass::default() }
    }

    #[test]
    fn a_topic_that_a_node_has_for_itself_is_said_by_nobody_else() {
        let door = pass("door", "house.*", &["house.locked"]);
        lint(&[door.clone(), pass("lamp", "lamp.*", &[])], &[]).unwrap();
        for also in ["house.locked", "house.*", "**"] {
            let why = lint(&[door.clone(), pass("guest", also, &[])], &[]).unwrap_err();
            assert_eq!(why, "only one pass may say house.locked, but these do: door, guest");
        }
        for wrong in ["house.*", "lamp.lit"] {
            assert!(lint(&[pass("door", "house.*", &[wrong])], &[]).unwrap_err().contains("whole topics"), "{wrong}");
        }
    }
}
