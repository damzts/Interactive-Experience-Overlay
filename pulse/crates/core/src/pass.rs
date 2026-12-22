use crate::{rate::Rate, secret::Secret};
use serde::Deserialize;
use subtle::ConstantTimeEq;

/// Decides what happens when a node cannot keep up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    #[default]
    Node,
    /// Only renders the stage, so it can be caught up with a snapshot.
    Face,
}

/// A backstage pass: what one node may say and hear. Nodes are the only
/// principals; there are no special roles.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pass {
    pub who: String,
    #[serde(default)]
    pub role: Role,
    #[serde(default)]
    pub key: Option<Secret>,
    /// How fast this node may publish. Unset means [`crate::Limits::rate`].
    #[serde(default)]
    pub rate: Option<Rate>,
    /// May change or remove props it does not own.
    #[serde(default)]
    pub stage_admin: bool,
    #[serde(default)]
    pub say: Vec<String>,
    #[serde(default)]
    pub hear: Vec<String>,
    /// Topics it may know about without reading: the hub removes the body.
    #[serde(default)]
    pub peek: Vec<String>,
}

impl Pass {
    /// What a fetched face key grants: watching, and nothing else.
    pub fn face() -> Self {
        Self {
            who: "face".into(),
            role: Role::Face,
            key: None,
            rate: None,
            stage_admin: false,
            say: vec![],
            hear: vec!["stage.**".into(), "cue.**".into()],
            peek: vec![],
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Passes {
    passes: Vec<Pass>,
    /// Dev mode: anyone gets a pass for everything. Only `--dev-open` sets it.
    open: bool,
}

impl Passes {
    pub fn open() -> Self {
        Self { passes: vec![], open: true }
    }

    pub fn new(passes: Vec<Pass>) -> Self {
        Self { passes, open: false }
    }

    /// The pass for a node the hub started itself, which needs no key.
    pub fn named(&self, who: &str) -> Option<Pass> {
        if self.open {
            return self.check(who, None);
        }
        self.passes.iter().find(|p| p.who == who).cloned()
    }

    pub fn check(&self, who: &str, key: Option<&str>) -> Option<Pass> {
        if self.open {
            return Some(Pass {
                who: who.into(),
                role: Role::default(),
                key: None,
                rate: None,
                stage_admin: false,
                say: vec!["**".into()],
                hear: vec!["**".into()],
                peek: vec![],
            });
        }
        let key = key?;
        let matches = |p: &&Pass| {
            p.key.as_ref().and_then(Secret::reveal).is_some_and(|k| k.as_bytes().ct_eq(key.as_bytes()).into())
        };
        self.passes.iter().filter(|p| p.who == who).find(matches).cloned()
    }
}
