//! Who has just talked, and says nothing unasked for a while.

use crate::cast::Cast;
use pulse_wire::persona::Speak;
use std::collections::HashMap;

/// The rests of all personas. The default is that nobody rests.
#[derive(Debug, Clone, Default)]
pub struct Rests {
    main: String,
    /// How long each rests, by its id.
    lasts_ms: HashMap<String, u64>,
    until: HashMap<String, u64>,
}

impl Rests {
    pub fn new(cast: &Cast) -> Self {
        let lasts = |persona: &crate::cast::Persona| (persona.id.clone(), persona.rest_seconds.saturating_mul(1_000));
        Self {
            main: cast.main().id.clone(),
            lasts_ms: cast.personas().iter().map(lasts).collect(),
            until: HashMap::new(),
        }
    }

    /// A line begins, whatever it is about. The rest follows its end.
    pub fn spoke(&mut self, line: &Speak, now: u64) {
        let lasts = self.lasts_ms.get(&line.persona).copied().unwrap_or(0);
        if lasts > 0 {
            self.until.insert(line.persona.clone(), now.saturating_add(line.est_ms).saturating_add(lasts));
        }
    }

    /// Whether this one may say something unasked. Nobody is the main persona.
    pub fn over(&self, id: Option<&str>, now: u64) -> bool {
        self.until.get(id.unwrap_or(&self.main)).is_none_or(|until| now >= *until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cast::{Persona, Shared};
    use pulse_wire::persona::{Kind, Mood};

    #[test]
    fn each_rests_after_its_own_line_for_as_long_as_the_owner_says() {
        let ene = Persona { rest_seconds: 60, ..Persona::new("ene", "Ene", "a tease") };
        let shared = Shared { main: Some("ene".into()), ..Default::default() };
        let cast = Cast::new(shared, vec![ene, Persona::new("kaz", "Kaz", "a robot")]).unwrap();
        let mut rests = Rests::new(&cast);
        assert!(rests.over(Some("ene"), 0), "it has said nothing yet");
        for persona in ["ene", "kaz"] {
            let (persona, line_id, text) = (persona.into(), "a".into(), "hi".into());
            rests.spoke(&Speak { persona, line_id, text, kind: Kind::Reply, mood: Mood::Neutral, est_ms: 2_000 }, 0);
        }
        assert!(!rests.over(Some("ene"), 61_999) && !rests.over(None, 61_999), "nobody is the main one");
        assert!(rests.over(Some("ene"), 62_000));
        assert!(rests.over(Some("kaz"), 0), "without a rest");
    }
}
