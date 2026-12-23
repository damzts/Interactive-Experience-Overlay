//! The stage is the only state the hub keeps: what viewers see right now.
//! It is a projection of `stage.*` signals, so a late joiner gets `stage + tail`
//! and every page converges on the same picture.

use crate::{clock::Now, refusal::Refusal};
use pulse_wire::{Code, stage};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

pub const MAX_PROPS: usize = 256;
pub const MAX_PROP_BYTES: usize = 16 * 1024;
const MAX_ID_BYTES: usize = 128;

#[derive(Debug, Clone)]
struct Prop {
    kind: String,
    area: stage::Area,
    props: Map<String, Value>,
    z: i32,
    owner: String,
    /// Monotonic millis.
    deadline: Option<u64>,
    /// `n` of the put that created it, the tie-breaker within one `z`.
    first: u64,
}

/// Who is changing the stage.
pub struct By<'a> {
    pub who: &'a str,
    /// May change props it does not own.
    pub admin: bool,
}

impl By<'_> {
    fn may_touch(&self, prop: &Prop) -> bool {
        self.admin || prop.owner == self.who
    }
}

#[derive(Debug, Default)]
pub struct Stage {
    props: HashMap<String, Prop>,
}

fn bad(why: impl Into<String>) -> Refusal {
    Refusal::new(Code::BadBody, why)
}

fn parse<T: DeserializeOwned>(body: &Value) -> Result<T, Refusal> {
    serde_json::from_value(body.clone()).map_err(|e| bad(e.to_string()))
}

/// Pages load images from the hub only, never from a third party.
fn hub_path(src: &str) -> bool {
    (src.starts_with("/media/") || src.starts_with("/cue/"))
        && !src.contains("..")
        && !src.contains(['\\', '%', '"', '\'', ')', '('])
}

impl Stage {
    /// Applies `stage.*`, returning the body to publish. Refusals change nothing.
    /// Any other topic is not the stage's business.
    pub fn apply(&mut self, topic: &str, body: Value, by: By, now: Now, n: u64) -> Result<Value, Refusal> {
        match topic {
            stage::PUT => self.put(&body, by, now, n)?,
            stage::REMOVE => {
                let r: stage::Remove = parse(&body)?;
                if let Some(prop) = self.props.get(&r.id) {
                    if !by.may_touch(prop) {
                        return Err(Refusal::new(Code::Denied, format!("{} is owned by {}", r.id, prop.owner)));
                    }
                    self.props.remove(&r.id);
                }
            }
            stage::CLEAR => {
                let mut ids: Vec<String> =
                    self.props.iter().filter(|(_, p)| by.may_touch(p)).map(|(id, _)| id.clone()).collect();
                ids.sort();
                for id in &ids {
                    self.props.remove(id);
                }
                return Ok(json!(stage::Clear { ids }));
            }
            _ => {}
        }
        Ok(body)
    }

    fn put(&mut self, body: &Value, by: By, now: Now, n: u64) -> Result<(), Refusal> {
        let put: stage::Put = parse(body)?;
        if put.id.is_empty() || put.id.len() > MAX_ID_BYTES {
            return Err(bad("prop id must be 1 to 128 bytes"));
        }
        let old = self.props.get(&put.id);
        match old {
            Some(prop) if !by.may_touch(prop) => {
                return Err(Refusal::new(Code::Denied, format!("{} is owned by {}", put.id, prop.owner)));
            }
            None if self.props.len() >= MAX_PROPS => return Err(bad(format!("the stage holds {MAX_PROPS} props"))),
            _ => {}
        }
        let mut next = old.cloned().unwrap_or_else(|| Prop {
            kind: String::new(),
            area: Default::default(),
            props: Map::new(),
            z: 0,
            owner: by.who.into(),
            deadline: None,
            first: n,
        });
        next.kind = put.kind;
        next.area = put.area.unwrap_or(next.area);
        for (key, value) in put.props {
            match value {
                Value::Null => next.props.remove(&key),
                value => next.props.insert(key, value),
            };
        }
        next.z = put.z.unwrap_or(next.z);
        if let Some(ttl) = put.ttl_ms {
            next.deadline = ttl.map(|ms| now.mono_ms.saturating_add(ms));
        }
        if Value::Object(next.props.clone()).to_string().len() + next.kind.len() > MAX_PROP_BYTES {
            return Err(bad(format!("a prop is limited to {MAX_PROP_BYTES} bytes")));
        }
        if matches!(next.kind.as_str(), "image" | "avatar")
            && let Some(src) = next.props.get("src")
            && !src.as_str().is_some_and(hub_path)
        {
            return Err(bad("src must be a path under /media/ or /cue/"));
        }
        if next.kind == "theme" {
            parse::<stage::ThemeProps>(&Value::Object(next.props.clone()))?;
        }
        self.props.insert(put.id, next);
        Ok(())
    }

    /// Removes and names every prop whose time is up.
    pub fn expire(&mut self, now: Now) -> Vec<String> {
        let mut due: Vec<String> = self
            .props
            .iter()
            .filter(|(_, p)| p.deadline.is_some_and(|d| d <= now.mono_ms))
            .map(|(id, _)| id.clone())
            .collect();
        due.sort();
        for id in &due {
            self.props.remove(id);
        }
        due
    }

    /// Bottom to top: by `z`, then by when each prop first appeared.
    pub fn snapshot(&self, now: Now) -> Value {
        let mut props: Vec<_> = self.props.iter().collect();
        props.sort_by_key(|(_, p)| (p.z, p.first));
        let wire = props.into_iter().map(|(id, p)| stage::Prop {
            id: id.clone(),
            kind: p.kind.clone(),
            area: p.area,
            props: p.props.clone(),
            z: p.z,
            owner: p.owner.clone(),
            expires_at: p.deadline.map(|d| now.unix_ms.saturating_add(d.saturating_sub(now.mono_ms))),
        });
        json!(wire.collect::<Vec<_>>())
    }
}
