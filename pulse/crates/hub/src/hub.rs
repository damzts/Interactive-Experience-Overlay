//! The async shell around the bus: one lock and the clock.

use parking_lot::Mutex;
use pulse_core::{Bus, By, Limits, Now, Passes, Refusal};
use pulse_wire::Signal;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, OnceLock, Weak},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::time::Instant;

pub fn now() -> Now {
    static BOOT: LazyLock<Instant> = LazyLock::new(Instant::now);
    let unix = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    Now { unix_ms: unix, mono_ms: BOOT.elapsed().as_millis() as u64 }
}

/// 128 random bits, for boot ids and short-lived keys.
pub fn random_hex() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the operating system has randomness");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub struct Hub {
    bus: Mutex<Bus>,
    origins: OnceLock<Vec<String>>,
    components: OnceLock<Value>,
    looks: OnceLock<Value>,
    effects: OnceLock<Value>,
    own: OnceLock<Own>,
    media: OnceLock<PathBuf>,
    cues: OnceLock<PathBuf>,
    /// What was refused so far, by who and why, so that each is told once.
    refused: Mutex<HashSet<(String, String)>>,
}

struct Own {
    dir: PathBuf,
    build: u64,
}

/// Every file below `dir`.
fn list(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            list(&entry.path(), out);
        } else {
            out.push(entry.path());
        }
    }
}

/// So many different refusals are told in one run.
const MOST_REFUSALS: usize = 200;
/// Of who or why, because both can be the words of a program.
const REFUSAL_CHARS: usize = 200;

/// How often the hub looks for props whose time is up.
const EXPIRY_TICK: Duration = Duration::from_millis(50);

impl Hub {
    /// Must be called inside a Tokio runtime: the hub runs its own expiry timer.
    pub fn new(passes: Passes) -> Arc<Self> {
        Self::with_limits(passes, Limits::default())
    }

    pub fn with_limits(mut passes: Passes, limits: Limits) -> Arc<Self> {
        passes.give_keys(random_hex);
        let hub = Arc::new(Self {
            bus: Mutex::new(Bus::new(passes, limits, random_hex())),
            origins: OnceLock::new(),
            components: OnceLock::new(),
            looks: OnceLock::new(),
            effects: OnceLock::new(),
            own: OnceLock::new(),
            media: OnceLock::new(),
            cues: OnceLock::new(),
            refused: Mutex::default(),
        });
        tokio::spawn(expire(Arc::downgrade(&hub)));
        hub
    }

    /// Lets further browser origins connect. Only the first call counts.
    pub fn allow_origins(&self, origins: Vec<String>) {
        let _ = self.origins.set(origins);
    }

    pub fn origins(&self) -> &[String] {
        self.origins.get().map_or(&[], Vec::as_slice)
    }

    /// What a page has on it, for the page alone to understand. Only the first call counts.
    pub fn show(&self, components: &impl serde::Serialize) {
        let _ = self.components.set(json!(components));
    }

    pub fn components(&self) -> &Value {
        static NONE: Value = Value::Array(vec![]);
        self.components.get().unwrap_or(&NONE)
    }

    /// How each persona looks, by its id, for the page alone to understand. Only the first call counts.
    pub fn dress(&self, looks: &impl serde::Serialize) {
        let _ = self.looks.set(json!(looks));
    }

    pub fn looks(&self) -> &Value {
        static NONE: Value = Value::Null;
        self.looks.get().unwrap_or(&NONE)
    }

    /// The effects that the page draws from pictures, by name, for the page alone to understand. Only the first call counts.
    pub fn picture(&self, effects: &impl serde::Serialize) {
        let _ = self.effects.set(json!(effects));
    }

    pub fn effects(&self) -> &Value {
        static NONE: Value = Value::Null;
        self.effects.get().unwrap_or(&NONE)
    }

    /// The owner's own components, effects and themes, served beside those of the page.
    pub fn serve_own(&self, dir: PathBuf) {
        let mut files = vec![];
        list(&dir, &mut files);
        files.sort();
        let files = files.into_iter().filter_map(|file| std::fs::read(&file).ok().map(|text| (file, text)));
        let mut hash = DefaultHasher::new();
        files.for_each(|file| file.hash(&mut hash));
        let _ = self.own.set(Own { dir, build: hash.finish() });
    }

    pub fn own(&self) -> Option<&Path> {
        self.own.get().map(|own| own.dir.as_path())
    }

    /// Another number when a file of it was another at the start.
    pub fn own_build(&self) -> u64 {
        self.own.get().map_or(0, |own| own.build)
    }

    /// The folder served at `/media/`. Without one there is nothing there.
    pub fn serve_media(&self, dir: PathBuf) {
        let _ = self.media.set(dir);
    }

    pub fn media(&self) -> Option<&Path> {
        self.media.get().map(PathBuf::as_path)
    }

    /// The folder of generated clips, served at `/cue/`.
    pub fn serve_cues(&self, dir: PathBuf) {
        let _ = self.cues.set(dir);
    }

    pub fn cues(&self) -> Option<&Path> {
        self.cues.get().map(PathBuf::as_path)
    }

    pub fn bus(&self) -> parking_lot::MutexGuard<'_, Bus> {
        self.bus.lock()
    }

    /// Tells the owner once that a program did not get what it wanted. Never with what it said. True if it was new.
    pub(crate) fn refused(&self, who: &str, why: &str) -> bool {
        let plain = |text: &str| text.chars().filter(|c| !c.is_control()).take(REFUSAL_CHARS).collect::<String>();
        let (who, why) = (plain(who), plain(why));
        let mut told = self.refused.lock();
        // The number of a signal makes it no other reason.
        let alike = why.chars().filter(|c| !c.is_ascii_digit()).collect();
        let is_new = told.len() < MOST_REFUSALS && told.insert((who.clone(), alike));
        if is_new {
            tracing::warn!("`{who}` was refused: {why}");
        }
        is_new
    }

    /// Say something as the hub's owner, without a session.
    pub fn say(&self, from: &str, topic: &str, body: Value, re: Option<u64>) -> Result<Signal, Refusal> {
        self.bus().publish(By { who: from, admin: false }, topic, body, re, now())
    }
}

async fn expire(hub: Weak<Hub>) {
    let mut tick = tokio::time::interval(EXPIRY_TICK);
    loop {
        tick.tick().await;
        let Some(hub) = hub.upgrade() else { return };
        hub.bus().expire(now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn each_refusal_is_told_once_and_only_so_many() {
        let hub = Hub::new(Passes::default());
        assert!(hub.refused("lamp", "re 7 is unknown"));
        assert!(!hub.refused("lamp", "re 8 is unknown"));
        assert!(hub.refused("lamp", "pass does not cover room.heat") && hub.refused("fan", "re 7 is unknown"));
        let told = (0..500).filter(|n| hub.refused(&format!("p{}", "x".repeat(*n)), "no")).count();
        assert!(told < MOST_REFUSALS);
    }
}
