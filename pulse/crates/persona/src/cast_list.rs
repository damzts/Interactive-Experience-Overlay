//! Says who can be called, so that viewers see it also while nobody talks.

use pulse_link::{Grant, Node, Out};
use pulse_settings::cast::Cast;
use pulse_wire::{
    Signal,
    stage::{self, CastProps, Member},
};
use serde_json::json;
use std::time::Duration;

pub struct CastNode {
    /// Until it is on stage.
    untold: Option<CastProps>,
}

impl CastNode {
    pub fn new(cast: &Cast) -> Self {
        let member = |one: &pulse_settings::cast::Persona| Member {
            id: one.id.clone(),
            name: one.name.clone(),
            src: one.avatar.first().map(|file| format!("/media/{file}")),
        };
        Self { untold: Some(CastProps { personas: cast.in_order().map(member).collect() }) }
    }
}

impl Node for CastNode {
    const WHO: &str = "cast";
    const MAY: Grant = Grant { say: &[stage::PUT], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }

    fn on_signal(&mut self, _sig: &Signal, _out: &mut Out) {}

    fn on_tick(&mut self, _now: u64, out: &mut Out) {
        if let Some(props) = self.untold.take() {
            out.say(stage::PUT, json!({"id": "cast", "kind": "cast", "props": props}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_settings::cast::{Files, Persona, Shared};

    #[test]
    fn everybody_is_told_once_with_a_picture_and_the_main_one_is_first() {
        let mut personas = vec![Persona::new("ana", "Ana", "x"), Persona::new("ene", "Ene", "x")];
        personas[1].avatar.happy = Files(vec!["ene/happy.webp".into(), "b.webp".into()]);
        let shared = Shared { main: Some("ene".into()), media: Some("pics".into()), ..Shared::default() };
        let mut node = CastNode::new(&Cast::new(shared, personas).unwrap());
        let mut out = Out::new(None);
        node.on_tick(0, &mut out);
        node.on_tick(1, &mut out);
        let said: Vec<_> = out.drain().into_iter().map(|(topic, body, _)| (topic, body)).collect();
        let personas = json!([{"id": "ene", "name": "Ene", "src": "/media/ene/happy.webp"}, {"id": "ana", "name": "Ana", "src": null}]);
        assert_eq!(said, [(stage::PUT.into(), json!({"id": "cast", "kind": "cast", "props": {"personas": personas}}))]);
    }
}
