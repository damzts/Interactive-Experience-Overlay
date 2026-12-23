//! A spend cap that is checked before the money is spent. Amounts are billionths of a
//! dollar, so a price per million tokens in dollars is a whole number per token.

use pulse_core::config::Model;
use pulse_link::unix_ms;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

#[derive(Debug, Clone, Copy)]
pub struct Price {
    pub input: u64,
    pub output: u64,
}

/// What a fallback may cost: the dearest model that can serve a declined request.
const FALLBACK: Price = Price { input: 5_000, output: 25_000 };

pub fn price(model: Model) -> Price {
    match model {
        Model::Opus => Price { input: 4_000, output: 20_000 },
        Model::Sonnet => Price { input: 2_000, output: 10_000 },
        Model::Haiku => Price { input: 100, output: 500 },
    }
}

/// The price of what one model read and wrote. `None` is a model that this program never asks for.
pub fn cost(model: Option<Model>, input: u64, output: u64) -> u64 {
    let at = model.map_or(FALLBACK, price);
    input * at.input + output * at.output
}

/// The most a request could cost. A token is never shorter than a byte.
pub fn worst_case(model: Model, prompt_bytes: u64, max_tokens: u64) -> u64 {
    let prompt = prompt_bytes + 1_000;
    let asked = cost(Some(model), prompt, max_tokens);
    match model {
        // It has no fallback.
        Model::Haiku => asked,
        // It can write all it may and decline then. One other model reads that too, and answers.
        _ => asked + cost(None, prompt + max_tokens, max_tokens),
    }
}

/// The limits count this far back.
const DAY_MS: u64 = 24 * 60 * 60_000;

/// What was paid and when, in dollars.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Spent(Vec<(u64, f64)>);

impl Spent {
    pub fn add(&mut self, now: u64, usd: f64) {
        self.0.retain(|(at, _)| now.saturating_sub(*at) < DAY_MS);
        self.0.push((now, usd));
    }

    /// In the last 24 hours.
    pub fn today(&self, now: u64) -> f64 {
        self.0.iter().filter(|(at, _)| now.saturating_sub(*at) < DAY_MS).map(|(_, usd)| usd).sum()
    }
}

/// What a file holds, or nothing if there is none yet. An error is a file that cannot be read,
/// so nobody knows what was spent and the caller has to count the whole limit as used.
pub(crate) fn load<T: DeserializeOwned>(file: &Path) -> Result<Option<T>, String> {
    let unknown = |why: String| {
        let file = file.display();
        format!("{file} is damaged ({why}), so its limit counts as used for 24 hours. Delete it to start from zero")
    };
    match std::fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|e| unknown(e.to_string())),
        // Linux says "not a directory" where Windows says "not found". There is no file either way.
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(None),
        Err(e) => Err(unknown(e.to_string())),
    }
}

/// Written aside and renamed, so a hub that is killed leaves the old file and not half a new one.
pub(crate) fn save(file: &Path, kept: &impl Serialize) -> std::io::Result<()> {
    std::fs::create_dir_all(file.parent().unwrap_or(Path::new("")))?;
    let part = file.with_extension("part");
    std::fs::write(&part, serde_json::to_vec_pretty(kept)?)?;
    std::fs::rename(part, file)
}

/// The spending of one feature in the last 24 hours, kept in a file. Clones share one count, so
/// a node that is started again goes on from what the one before it spent.
#[derive(Debug, Clone)]
pub struct Budget {
    cap: f64,
    file: PathBuf,
    book: Arc<Mutex<Book>>,
}

#[derive(Debug, Default)]
struct Book {
    spent: Spent,
    /// When a call began and its worst case in dollars, until it is settled. In the file these
    /// count as spent, so a hub that dies during a call has already paid for it.
    open: Vec<(u64, f64)>,
}

impl Book {
    fn all(&self) -> Spent {
        Spent([&self.spent.0[..], &self.open].concat())
    }
}

fn dollars(amount: u64) -> f64 {
    amount as f64 / 1e9
}

impl Budget {
    /// `home` is the folder of `pulse.toml`. Two features need two names.
    pub fn open(max_usd: f64, home: &Path, name: &str) -> Self {
        let cap = max_usd.max(0.0);
        let file = home.join("cache").join(format!("spent-{name}.json"));
        let mut book = Book::default();
        match load(&file) {
            Ok(spent) => book.spent = spent.unwrap_or_default(),
            Err(why) => {
                tracing::warn!("{why}");
                book.spent.add(unix_ms(), cap);
                // Else each restart would find the damage again, and the 24 hours would never end.
                write(&file, &book);
            }
        }
        Self { cap, file, book: Arc::new(Mutex::new(book)) }
    }

    fn book(&self) -> MutexGuard<'_, Book> {
        self.book.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether so much more may be spent now.
    pub fn has_room(&self, worst: u64) -> bool {
        self.book().all().today(unix_ms()) + dollars(worst) <= self.cap
    }

    /// Sets the worst case of a call aside, if it fits under the cap. It stays spent until
    /// [`Self::settle`], so a call that nobody hears back from counts in full.
    #[must_use]
    pub fn reserve(&self, worst: u64) -> bool {
        let (now, worst, mut book) = (unix_ms(), dollars(worst), self.book());
        if book.all().today(now) + worst > self.cap {
            return false;
        }
        book.open.push((now, worst));
        // Spending that cannot be written down is not made.
        let written = write(&self.file, &book);
        if !written {
            book.open.pop();
        }
        written
    }

    /// Replaces the `worst` that was set aside with what the call cost.
    pub fn settle(&self, worst: u64, cost: u64) {
        let mut book = self.book();
        if let Some(i) = book.open.iter().position(|(_, usd)| *usd == dollars(worst)) {
            book.open.remove(i);
        }
        book.spent.add(unix_ms(), dollars(cost));
        write(&self.file, &book);
    }

    pub fn spent_usd(&self) -> f64 {
        self.book().all().today(unix_ms())
    }
}

fn write(file: &Path, book: &Book) -> bool {
    let written = save(file, &book.all());
    if let Err(e) = &written {
        tracing::warn!(%e, "cannot write {}", file.display());
    }
    written.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("pulse-budget-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        home
    }

    const CENT: u64 = 10_000_000;

    #[test]
    fn nothing_is_started_that_could_pass_the_cap() {
        let home = home("cap");
        let budget = Budget::open(0.5, &home, "x");
        let worst = worst_case(Model::Opus, 5_000, 4_000);
        assert_eq!(worst, 6_000 * 4_000 + 4_000 * 20_000 + 10_000 * 5_000 + 4_000 * 25_000);
        let mut calls = 0;
        // Each time by a new node, as after a crash.
        while budget.clone().reserve(worst) {
            calls += 1;
        }
        assert!(calls > 0 && budget.spent_usd() <= 0.5, "{calls} calls, {}", budget.spent_usd());
        budget.settle(worst, 0);
        assert!(budget.reserve(worst), "a call that cost less makes room");
        assert!(!Budget::open(0.0, &home, "y").reserve(1));
    }

    #[test]
    fn a_restart_remembers_and_a_call_it_cut_off_counts_in_full() {
        let home = home("restart");
        let budget = Budget::open(0.5, &home, "x");
        assert!(budget.reserve(20 * CENT) && budget.reserve(25 * CENT));
        budget.settle(20 * CENT, 3 * CENT);
        // The hub dies here, before it knows what the second call cost.
        drop(budget);
        let budget = Budget::open(0.5, &home, "x");
        assert!((budget.spent_usd() - 0.28).abs() < 1e-9, "{}", budget.spent_usd());
        assert!(!budget.reserve(23 * CENT));
        assert!(budget.reserve(21 * CENT));
        assert!(Budget::open(0.5, &home, "other").reserve(50 * CENT), "each feature has its own");
    }

    #[test]
    fn spending_is_forgotten_after_a_day() {
        let home = home("day");
        let hour = 60 * 60_000;
        let old = Spent(vec![(unix_ms() - 25 * hour, 0.4), (unix_ms() - 23 * hour, 0.1)]);
        save(&home.join("cache/spent-x.json"), &old).unwrap();
        assert_eq!(Budget::open(0.5, &home, "x").spent_usd(), 0.1);
    }

    #[test]
    fn a_damaged_file_uses_up_the_limit_until_it_is_deleted() {
        let home = home("damaged");
        let file = home.join("cache/spent-x.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "[[17").unwrap();
        assert!(!Budget::open(0.5, &home, "x").reserve(1));
        let kept: Spent = load(&file).unwrap().expect("it is written again, so that it can grow old");
        assert_eq!(kept.today(unix_ms() + DAY_MS), 0.0);
        std::fs::remove_file(&file).unwrap();
        assert!(Budget::open(0.5, &home, "x").reserve(1));
    }

    #[test]
    fn a_call_that_cannot_be_written_down_is_not_made() {
        let home = home("unwritable");
        std::fs::create_dir_all(&home).unwrap();
        // A file where the folder should be.
        std::fs::write(home.join("cache"), "").unwrap();
        assert!(!Budget::open(0.5, &home, "x").reserve(1));
    }
}
