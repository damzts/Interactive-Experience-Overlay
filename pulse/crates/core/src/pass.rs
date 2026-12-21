use serde::Deserialize;

/// A backstage pass: what one node may say and hear. Nodes are the only
/// principals; there are no special roles.
#[derive(Debug, Clone, Deserialize)]
pub struct Pass {
    pub who: String,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub say: Vec<String>,
    #[serde(default)]
    pub hear: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Passes {
    #[serde(default)]
    passes: Vec<Pass>,
    /// Dev mode: anyone gets a pass for everything. Must be explicit.
    #[serde(default)]
    open: bool,
}

impl Passes {
    pub fn open() -> Self {
        Self { passes: vec![], open: true }
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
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
            return Some(Pass { who: who.into(), key: None, say: vec!["**".into()], hear: vec!["**".into()] });
        }
        let key = key?;
        self.passes.iter().find(|p| p.who == who && p.key.as_deref() == Some(key)).cloned()
    }
}
