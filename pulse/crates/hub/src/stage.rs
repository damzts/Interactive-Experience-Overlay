//! The stage is the only state the hub keeps: what viewers see right now.
//! It is a pure projection of `stage.*` signals, so a late joiner gets
//! `stage + tail` and every face converges on the same picture.

use crate::hub::Refusal;
use pulse_wire::{Code, stage};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

#[derive(Debug, Default)]
struct Prop {
    kind: String,
    props: Map<String, Value>,
}

#[derive(Debug, Default)]
pub struct Stage {
    props: BTreeMap<String, Prop>,
}

impl Stage {
    /// Applies `stage.*`; any other topic is not the stage's business.
    pub fn apply(&mut self, topic: &str, body: &Value) -> Result<(), Refusal> {
        let bad = |e: serde_json::Error| Refusal::new(Code::BadBody, e.to_string());
        match topic {
            stage::PUT => {
                let p: stage::Put = serde_json::from_value(body.clone()).map_err(bad)?;
                let prop = self.props.entry(p.id).or_default();
                prop.kind = p.kind;
                prop.props.extend(p.props);
            }
            stage::REMOVE => {
                let r: stage::Remove = serde_json::from_value(body.clone()).map_err(bad)?;
                self.props.remove(&r.id);
            }
            stage::CLEAR => self.props.clear(),
            _ => {}
        }
        Ok(())
    }

    pub fn snapshot(&self) -> Value {
        Value::Object(
            self.props
                .iter()
                .map(|(id, p)| (id.clone(), json!({ "kind": p.kind, "props": p.props })))
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn put_merges_remove_clears() {
        let mut s = Stage::default();
        s.apply("stage.put", &json!({"id":"a","kind":"text","props":{"x":1}})).unwrap();
        s.apply("stage.put", &json!({"id":"a","kind":"text","props":{"y":2}})).unwrap();
        assert_eq!(s.snapshot()["a"]["props"], json!({"x":1,"y":2}));
        s.apply("stage.remove", &json!({"id":"a"})).unwrap();
        assert_eq!(s.snapshot(), json!({}));
        assert_eq!(s.apply("stage.put", &json!({"nope":1})).unwrap_err().code, Code::BadBody);
    }
}
