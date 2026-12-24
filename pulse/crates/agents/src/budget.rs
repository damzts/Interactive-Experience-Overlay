//! A spend cap that is checked before the money is spent. Amounts are billionths of a
//! dollar, so a price per million tokens in dollars is a whole number per token.

use crate::session_runner;
use pulse_core::config::Model;
use pulse_link::unix_ms;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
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

/// What one feature spent, and may spend now.
#[derive(Debug, Default)]
pub(crate) struct Book {
    pub spent: Spent,
    /// When a call began and its worst case in dollars, until it is settled. In the file these
    /// count as spent, so a hub that dies during a call has already paid for it.
    pub open: Vec<(u64, f64)>,
    /// What a session that is under way may use up. It counts for as long as that takes, even longer than a day.
    pub running: f64,
}

impl Book {
    fn all(&self) -> Spent {
        Spent([&self.spent.0[..], &self.open].concat())
    }

    fn today(&self, now: u64) -> f64 {
        self.all().today(now) + self.running
    }
}

/// By the name of the file that each is kept in.
type Books = BTreeMap<String, Book>;

/// What all features spent in the last 24 hours, and the limit for all of them together, if there is one. Clones share
/// one count. It is only in memory, because each feature keeps a file of its own.
#[derive(Debug, Clone, Default)]
pub struct Day {
    cap: Option<f64>,
    books: Arc<Mutex<Books>>,
}

impl Day {
    /// `home` is the folder of `pulse.toml`. With a limit it reads what every feature spent, also one that is off now, so
    /// open it before any of them starts.
    pub fn open(max_usd: Option<f64>, home: &Path) -> Self {
        let day = Self { cap: max_usd, books: Default::default() };
        let Some(cap) = max_usd else { return day };
        for file in std::fs::read_dir(home.join("cache")).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let book = if name == session_runner::KEPT {
                session_runner::book(&file.path())
            } else if name.starts_with("spent-") && name.ends_with(".json") {
                load(&file.path()).map(|spent| Book { spent: spent.unwrap_or_default(), ..Book::default() })
            } else {
                continue;
            };
            let book = book.unwrap_or_else(|why| {
                tracing::warn!("{why}");
                Book { spent: Spent(vec![(unix_ms(), cap)]), ..Book::default() }
            });
            day.books().insert(name, book);
        }
        day
    }

    /// The part of one feature. Two features need two names.
    pub fn budget(&self, max_usd: f64, home: &Path, name: &str) -> Budget {
        let cap = max_usd.max(0.0);
        let name = format!("spent-{name}.json");
        let file = home.join("cache").join(&name);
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
        self.books().insert(name.clone(), book);
        Budget { cap, name, file, day: self.clone() }
    }

    fn books(&self) -> MutexGuard<'_, Books> {
        self.books.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn spent(books: &Books, now: u64) -> f64 {
        books.values().map(|book| book.today(now)).sum()
    }

    /// What is left for everybody.
    fn left(&self, books: &Books, now: u64) -> f64 {
        self.cap.map_or(f64::INFINITY, |cap| cap - Self::spent(books, now))
    }

    /// What all of them spent, and the limit. Nothing without one.
    pub(crate) fn usd(&self) -> Option<(f64, f64)> {
        Some((Self::spent(&self.books(), unix_ms()), self.cap?))
    }

    /// What is left for everybody, down to the cent, in which the API takes a limit.
    fn cents(&self, books: &Books) -> f64 {
        (self.left(books, unix_ms()) * 100.0).floor() / 100.0
    }

    pub(crate) fn left_usd(&self) -> f64 {
        self.cents(&self.books())
    }

    /// Lets a feature that keeps its own file use up as much as `most`, until [`Self::put`]. If less is left it gets
    /// that, or nothing if that is less than `least`.
    pub(crate) fn give(&self, name: &str, most: f64, least: f64) -> Option<f64> {
        let mut books = self.books();
        let given = most.min(self.cents(&books));
        if given < least {
            return None;
        }
        books.entry(name.into()).or_default().running = given;
        Some(given)
    }

    /// Replaces what a feature spent that keeps its own file, and what it may still use up.
    pub(crate) fn put(&self, name: &str, spent: &Spent, running: f64) {
        self.books().insert(name.into(), Book { spent: spent.clone(), running, ..Book::default() });
    }
}

/// The spending of one feature in the last 24 hours, kept in a file. Clones share one count, so
/// a node that is started again goes on from what the one before it spent.
#[derive(Debug, Clone)]
pub struct Budget {
    cap: f64,
    name: String,
    file: PathBuf,
    day: Day,
}

/// Why a call is not made.
const FULL: &str = "the spend cap is reached";
pub(crate) const DAY_FULL: &str = "`max_usd_per_day` under [claude] is reached";

pub(crate) fn dollars(amount: u64) -> f64 {
    amount as f64 / 1e9
}

impl Budget {
    /// One that shares no limit. `home` is the folder of `pulse.toml`. Two features need two names.
    pub fn open(max_usd: f64, home: &Path, name: &str) -> Self {
        Day::default().budget(max_usd, home, name)
    }

    fn room(&self, books: &Books, worst: f64) -> Result<(), &'static str> {
        let now = unix_ms();
        if books.get(&self.name).map_or(0.0, |book| book.today(now)) + worst > self.cap {
            return Err(FULL);
        }
        if worst > self.day.left(books, now) {
            return Err(DAY_FULL);
        }
        Ok(())
    }

    /// Whether so much more may be spent now.
    pub fn has_room(&self, worst: u64) -> bool {
        self.room(&self.day.books(), dollars(worst)).is_ok()
    }

    /// Sets the worst case of a call aside, if it fits under both limits. The error says which one it is. It stays spent
    /// until [`Self::settle`], so a call that nobody hears back from counts in full.
    pub fn reserve(&self, worst: u64) -> Result<(), &'static str> {
        let (worst, mut books) = (dollars(worst), self.day.books());
        self.room(&books, worst)?;
        let book = books.entry(self.name.clone()).or_default();
        book.open.push((unix_ms(), worst));
        // Spending that cannot be written down is not made.
        if !write(&self.file, book) {
            book.open.pop();
            return Err(FULL);
        }
        Ok(())
    }

    /// Replaces the `worst` that was set aside with what the call cost.
    pub fn settle(&self, worst: u64, cost: u64) {
        let mut books = self.day.books();
        let book = books.entry(self.name.clone()).or_default();
        if let Some(i) = book.open.iter().position(|(_, usd)| *usd == dollars(worst)) {
            book.open.remove(i);
        }
        book.spent.add(unix_ms(), dollars(cost));
        write(&self.file, book);
    }

    pub fn spent_usd(&self) -> f64 {
        self.day.books().get(&self.name).map_or(0.0, |book| book.today(unix_ms()))
    }

    /// What all features spent, and the limit for all of them. Nothing without one.
    pub fn day_usd(&self) -> Option<(f64, f64)> {
        self.day.usd()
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
        while budget.clone().reserve(worst).is_ok() {
            calls += 1;
        }
        assert!(calls > 0 && budget.spent_usd() <= 0.5, "{calls} calls, {}", budget.spent_usd());
        budget.settle(worst, 0);
        assert!(budget.reserve(worst).is_ok(), "a call that cost less makes room");
        assert!(Budget::open(0.0, &home, "y").reserve(1).is_err());
    }

    #[test]
    fn a_restart_remembers_and_a_call_it_cut_off_counts_in_full() {
        let home = home("restart");
        let budget = Budget::open(0.5, &home, "x");
        assert!(budget.reserve(20 * CENT).is_ok() && budget.reserve(25 * CENT).is_ok());
        budget.settle(20 * CENT, 3 * CENT);
        // The hub dies here, before it knows what the second call cost.
        drop(budget);
        let budget = Budget::open(0.5, &home, "x");
        assert!((budget.spent_usd() - 0.28).abs() < 1e-9, "{}", budget.spent_usd());
        assert!(budget.reserve(23 * CENT).is_err());
        assert!(budget.reserve(21 * CENT).is_ok());
        assert!(Budget::open(0.5, &home, "other").reserve(50 * CENT).is_ok(), "each feature has its own");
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
        assert!(Budget::open(0.5, &home, "x").reserve(1).is_err());
        let kept: Spent = load(&file).unwrap().expect("it is written again, so that it can grow old");
        assert_eq!(kept.today(unix_ms() + DAY_MS), 0.0);
        std::fs::remove_file(&file).unwrap();
        assert!(Budget::open(0.5, &home, "x").reserve(1).is_ok());
    }

    #[test]
    fn a_call_that_cannot_be_written_down_is_not_made() {
        let home = home("unwritable");
        std::fs::create_dir_all(&home).unwrap();
        // A file where the folder should be.
        std::fs::write(home.join("cache"), "").unwrap();
        assert!(Budget::open(0.5, &home, "x").reserve(1).is_err());
    }

    #[test]
    fn what_all_of_them_spend_fits_under_the_limit_of_the_day_and_each_keeps_its_own() {
        let home = home("together");
        let day = Day::open(Some(0.5), &home);
        let (one, other) = (day.budget(0.4, &home, "one"), day.budget(0.4, &home, "other"));
        assert_eq!(one.reserve(41 * CENT), Err(FULL));
        assert_eq!(one.reserve(30 * CENT), Ok(()));
        assert_eq!(other.reserve(30 * CENT), Err(DAY_FULL), "the call of the other one may cost all that it can");
        assert!(!other.has_room(30 * CENT) && other.has_room(20 * CENT));
        one.settle(30 * CENT, CENT);
        assert_eq!(other.reserve(30 * CENT), Ok(()));
        let (spent, cap) = other.day_usd().unwrap();
        assert!((spent - 0.31).abs() < 1e-9 && cap == 0.5, "{spent}");

        let free = Day::open(None, &home);
        let (one, other) = (free.budget(0.4, &home, "a"), free.budget(0.4, &home, "b"));
        assert_eq!((one.reserve(40 * CENT), other.reserve(40 * CENT), one.day_usd()), (Ok(()), Ok(()), None));
    }

    #[test]
    fn calls_that_begin_at_once_do_not_pass_the_limit_together() {
        let home = home("at-once");
        let day = Day::open(Some(0.5), &home);
        let calls = ["a", "b", "c", "d"].map(|name| {
            let budget = day.budget(0.4, &home, name);
            std::thread::spawn(move || (0..20).filter(|_| budget.reserve(3 * CENT).is_ok()).count())
        });
        let made: usize = calls.into_iter().map(|calls| calls.join().unwrap()).sum();
        assert_eq!(made, 16, "of 3 cents each");
    }

    #[test]
    fn the_day_counts_what_was_spent_before_the_restart_also_by_what_is_off_now() {
        let home = home("day-restart");
        let digest = Budget::open(0.5, &home, "digest");
        assert!(digest.reserve(10 * CENT).is_ok() && digest.reserve(5 * CENT).is_ok());
        digest.settle(10 * CENT, 2 * CENT);
        let hour = 60 * 60_000;
        let sessions = serde_json::json!({"spent": [[unix_ms() - 25 * hour, 3.0], [unix_ms() - hour, 0.2]],
            "job": {"id": "1-2", "max_usd": 0.1, "began": unix_ms() - hour}});
        save(&home.join("cache/session.json"), &sessions).unwrap();
        let spent = Day::open(Some(0.5), &home).usd().unwrap().0;
        assert!((spent - 0.37).abs() < 1e-9, "{spent}");

        std::fs::write(home.join("cache/spent-digest.json"), "[[17").unwrap();
        let day = Day::open(Some(0.5), &home);
        assert_eq!(day.budget(0.4, &home, "huddle").reserve(1), Err(DAY_FULL), "nobody knows what was spent");
        let digest = day.budget(0.1, &home, "digest");
        assert_eq!(digest.reserve(1), Err(FULL), "but it was no more than its own limit");
        assert_eq!(day.budget(0.4, &home, "huddle").reserve(10 * CENT - 1), Ok(()));
    }

    #[test]
    fn a_session_gets_what_is_left_and_that_counts_until_it_is_over() {
        let home = home("give");
        let day = Day::open(Some(1.0), &home);
        let budget = day.budget(1.0, &home, "digest");
        assert_eq!(budget.reserve(33 * CENT + 1), Ok(()));
        assert_eq!((day.left_usd(), day.give("s", 0.5, 0.1)), (0.66, Some(0.5)));
        assert_eq!(budget.reserve(17 * CENT), Err(DAY_FULL));
        day.put("s", &Spent(vec![(unix_ms(), 0.02)]), 0.0);
        assert_eq!(day.give("s", 5.0, 0.1), Some(0.64), "down to the cent");
        day.put("s", &Spent(vec![(unix_ms(), 0.6)]), 0.0);
        assert_eq!(day.give("s", 5.0, 0.1), None);
        assert_eq!(budget.reserve(6 * CENT), Ok(()), "what it did not get is not taken");
        assert_eq!(Day::default().give("s", 5.0, 0.1), Some(5.0));
    }
}
