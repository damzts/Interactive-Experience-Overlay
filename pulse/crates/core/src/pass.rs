use crate::{lint::lint, rate::Rate, secret::Secret};
use serde::Deserialize;
use subtle::ConstantTimeEq;

/// Decides what happens when a node cannot keep up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    #[default]
    Node,
    /// Only renders the stage, so it can be caught up with a snapshot.
    World,
}

/// A backstage pass: what one node may say and hear. Nodes are the only
/// principals; there are no special roles.
#[derive(Debug, Clone, Default, Deserialize)]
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
    /// The program and its arguments, for the hub to start and keep up. The hub makes its key.
    #[serde(default)]
    pub run: Vec<String>,
    /// What it put on stage stays when it leaves.
    #[serde(default)]
    pub keeps: bool,
    #[serde(default)]
    pub say: Vec<String>,
    #[serde(default)]
    pub hear: Vec<String>,
    /// Topics that no other node may say, because what they mean depends on who said them.
    #[serde(default)]
    pub sole: Vec<String>,
    /// Topics it may know about without reading: the hub removes the body.
    #[serde(default)]
    pub peek: Vec<String>,
}

impl Pass {
    /// What a fetched world key grants: watching, and nothing else.
    pub fn world() -> Self {
        Self {
            who: "world".into(),
            role: Role::World,
            hear: vec!["stage.**".into(), "cue.**".into()],
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Passes {
    passes: Vec<Pass>,
    /// Topics that at most one node may say, whoever that is.
    reserved: &'static [&'static str],
    /// Dev mode: anyone gets a pass for everything. Only `--dev-open` sets it.
    open: bool,
}

impl Passes {
    pub fn open() -> Self {
        Self { open: true, ..Self::default() }
    }

    pub fn new(passes: Vec<Pass>) -> Self {
        Self { passes, ..Self::default() }
    }

    /// Has at most one node say each of these.
    pub fn reserving(mut self, topics: &'static [&'static str]) -> Self {
        self.reserved = topics;
        self
    }

    /// A new key for each program that the hub starts, so that only that one can join under its name.
    pub fn give_keys(&mut self, mut make: impl FnMut() -> String) {
        for pass in self.passes.iter_mut().filter(|pass| !pass.run.is_empty()) {
            pass.key = Some(make().into());
        }
    }

    /// Adds the pass a built-in node brings with it.
    pub fn admit(&mut self, pass: Pass) -> Result<(), String> {
        if self.passes.iter().any(|p| p.who == pass.who) {
            return Err(format!(
                "{0} runs inside the hub and brings its own pass: delete the [[pass]] for {0}",
                pass.who
            ));
        }
        self.passes.push(pass);
        lint(&self.passes, self.reserved).inspect_err(|_| {
            self.passes.pop();
        })
    }

    /// Whether the file has a pass for a built-in node, which then runs elsewhere. One that says nothing of what it may say
    /// and hear gets what `built_in` has.
    pub fn runs_elsewhere(&mut self, built_in: Pass) -> Result<bool, String> {
        let Some(at) = self.passes.iter().position(|pass| pass.who == built_in.who) else { return Ok(false) };
        let pass = &mut self.passes[at];
        if pass.say.is_empty() && pass.hear.is_empty() && pass.peek.is_empty() {
            let Pass { say, hear, peek, .. } = built_in;
            (pass.say, pass.hear, pass.peek, pass.rate) = (say, hear, peek, pass.rate.or(built_in.rate));
        }
        lint(&self.passes, self.reserved).map(|()| true)
    }

    /// The pass for a node the hub started itself, which needs no key.
    pub fn named(&self, who: &str) -> Option<Pass> {
        self.passes.iter().find(|p| p.who == who).cloned()
    }

    pub fn all(&self) -> &[Pass] {
        &self.passes
    }

    pub fn check(&self, who: &str, key: Option<&str>) -> Option<Pass> {
        if self.open {
            return Some(Pass { who: who.into(), say: vec!["**".into()], hear: vec!["**".into()], ..Pass::default() });
        }
        let key = key?;
        let matches = |p: &&Pass| {
            p.key.as_ref().and_then(Secret::reveal).is_some_and(|k| k.as_bytes().ct_eq(key.as_bytes()).into())
        };
        self.passes.iter().filter(|p| p.who == who).find(matches).cloned()
    }
}
