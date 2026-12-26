//! What became of every session and task: a line for each in `cache/memory/jobs.jsonl`, the oldest first. Like the notes
//! of the days it is read for each request, so what the owner changes there holds from then on.
//!
//! It has only what viewers may know. The one thing that changes later is how what a job opened stands on GitHub.

use crate::{
    claude::quoted,
    day::named,
    past::{Past, read, write},
};
use chrono::NaiveDate;
use pulse_settings::system;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const ASKED_CHARS: usize = 160;
const RESULT_CHARS: usize = 300;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Stands {
    #[default]
    Open,
    Merged,
    Closed,
}

/// A pull request or an issue that a job opened, and how it stood when somebody looked last.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct Opened {
    pub number: u64,
    /// Else it is an issue.
    pub pull: bool,
    pub stands: Stands,
}

impl Opened {
    /// "merged PR #12"
    pub fn tag(&self) -> String {
        let what = if self.pull { "PR" } else { "issue" };
        let stands = match (self.stands, self.pull) {
            (Stands::Open, _) => "open",
            (Stands::Merged, _) => "merged",
            (Stands::Closed, true) => "closed, not merged,",
            (Stands::Closed, false) => "closed",
        };
        format!("{stands} {what} #{}", self.number)
    }
}

/// A job that is over.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Entry {
    pub id: String,
    /// `session` or `task`.
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The day of the memory on which it ended, and when.
    pub day: String,
    pub time: String,
    pub asked: String,
    /// How it ended, in a word or two.
    pub ended: String,
    /// As it was told on stream.
    pub result: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opened: Option<Opened>,
    pub minutes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
}

impl Entry {
    fn read(line: &str) -> Option<Self> {
        serde_json::from_str(line.trim_start_matches('\u{feff}')).ok()
    }

    pub fn date(&self) -> Option<NaiveDate> {
        self.day.parse().ok()
    }

    /// What somebody may ask for it by.
    pub fn words(&self) -> String {
        let Self { kind, agent, asked, result, report, .. } = self;
        let of = |text: &Option<String>| text.clone().unwrap_or_default();
        let tag = self.tag();
        format!("job trabajo sesión tarea {kind} {} {asked} {result} {tag} pull request {}", of(agent), of(report))
    }

    /// Where it stands now, in a few words.
    fn tag(&self) -> String {
        self.opened.map_or(self.ended.clone(), |opened| opened.tag())
    }
}

impl Past {
    pub(crate) fn record(&self) -> PathBuf {
        self.always().with_file_name("jobs.jsonl")
    }

    /// All that are written down, the oldest first.
    pub(crate) fn jobs(&self) -> Vec<Entry> {
        read(&self.record()).lines().filter_map(Entry::read).collect()
    }

    /// Writes down how a job ended, in place of an earlier end of the same one. The oldest go when there are too many.
    pub(crate) fn job_ended(&self, entry: Entry) {
        let now = self.now();
        let entry = Entry { day: self.day_at(now).to_string(), time: now.format("%H:%M").to_string(), ..entry };
        let Ok(line) = serde_json::to_string(&entry) else { return };
        self.change_jobs(|lines| {
            lines.retain(|line| Entry::read(line).is_none_or(|other| other.id != entry.id));
            lines.push(line);
            let over = lines.len().saturating_sub(system::get().memory.jobs);
            lines.drain(..over);
        });
    }

    /// What jobs of this kind opened that was not merged or closed when somebody looked last, the newest first.
    pub(crate) fn still_open(&self, kind: &str) -> Vec<Opened> {
        let mut open: Vec<Opened> = vec![];
        for opened in self.jobs().into_iter().rev().filter(|job| job.kind == kind).filter_map(|job| job.opened) {
            if opened.stands == Stands::Open && !open.iter().any(|other| other.number == opened.number) {
                open.push(opened);
            }
        }
        open
    }

    /// Writes down how these stand on GitHub now, by their number. Returns the jobs whose pull request was merged
    /// since the last look, the newest one of each.
    pub(crate) fn stands(&self, now: &[(u64, Stands)]) -> Vec<Entry> {
        let mut merged: Vec<Entry> = vec![];
        let mut changed = |line: &str| {
            let mut entry = Entry::read(line)?;
            let opened = entry.opened.as_mut()?;
            let (_, stands) =
                now.iter().find(|(number, stands)| *number == opened.number && *stands != opened.stands)?;
            opened.stands = *stands;
            let (number, is_merged) = (opened.number, opened.pull && *stands == Stands::Merged);
            let line = serde_json::to_string(&entry).ok();
            if is_merged {
                merged.retain(|other| other.opened.is_none_or(|opened| opened.number != number));
                merged.push(entry);
            }
            line
        };
        self.change_jobs(|lines| {
            for line in lines {
                if let Some(new) = changed(line) {
                    *line = new;
                }
            }
        });
        merged
    }

    /// Drops the jobs that ended on this day, or all of them. False if there was none.
    pub(crate) fn forget_jobs(&self, day: Option<NaiveDate>) -> bool {
        let is_meant = |line: &String| day.is_none_or(|day| Entry::read(line).is_some_and(|e| e.date() == Some(day)));
        let mut any = false;
        self.change_jobs(|lines| {
            any = lines.iter().any(is_meant);
            lines.retain(|line| !is_meant(line));
        });
        any
    }

    /// The file is written anew only if something in it changed.
    fn change_jobs(&self, change: impl FnOnce(&mut Vec<String>)) {
        let _alone = self.lock();
        let file = self.record();
        let was: Vec<String> = read(&file).lines().filter(|line| !line.trim().is_empty()).map(String::from).collect();
        let mut lines = was.clone();
        change(&mut lines);
        if lines == was {
            return;
        }
        let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
        if let Err(e) = write(&file, &text) {
            tracing::warn!(%e, "what became of a job is not in {}", file.display());
        }
    }

    /// A job as it goes to a model, or nothing if it has a phrase from `deny`.
    pub(crate) fn told_job(&self, job: &Entry, report: usize) -> Option<String> {
        let (asked, result) = (self.fit(&job.asked, ASKED_CHARS)?, self.fit(&job.result, RESULT_CHARS)?);
        let who = job.agent.as_ref().map_or(String::new(), |agent| format!(" by the {agent}"));
        let day = job.date().map_or(String::new(), named);
        let cost = job.usd.map_or(String::new(), |usd| format!(", ${usd:.2}"));
        let more = job.report.as_deref().filter(|_| report > 0).and_then(|text| self.fit(text, report));
        let more = more.map_or(String::new(), |more| format!(" Report: {more}"));
        let (time, kind, minutes) = (&job.time, &job.kind, job.minutes);
        Some(format!(
            "{day} {time} [{kind}{who}] [{}] Asked: {asked} | Result: {result} ({minutes} min{cost}){more}",
            job.tag()
        ))
    }

    /// The last ones, the newest first, without those that are told elsewhere.
    pub(crate) fn last_jobs(&self, without: &[String]) -> Vec<String> {
        let mut left = system::get().memory.jobs_letters;
        let jobs = self.jobs().into_iter().rev().filter(|job| !without.contains(&job.id));
        jobs.filter_map(|job| self.told_job(&job, 0))
            .take_while(|line| {
                let size = quoted(line.as_str()).chars().count() + 1;
                let fits = size <= left;
                left = left.saturating_sub(size);
                fits
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_takes_its_jobs_with_it_and_what_is_no_job_stays() {
        let home = std::env::temp_dir().join(format!("pulse-record-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let past = |now| Past::open(&home, &[]).at(now);
        let entry = |id: &str| Entry { id: id.into(), asked: "a".into(), result: "b".into(), ..Entry::default() };
        past("2026-12-20 21:00").job_ended(entry("1"));
        std::fs::write(past("2026-12-20 21:00").record(), read(&past("2026-12-20 21:00").record()) + "mine\n").unwrap();
        past("2026-12-21 21:00").job_ended(entry("2"));
        let past = past("2026-12-22 21:00");
        let ids = || past.jobs().into_iter().map(|job| job.id).collect::<String>();
        assert_eq!((ids(), past.last_jobs(&["2".into()]).len()), ("12".into(), 1));
        let day = "2026-12-20".parse().unwrap();
        assert_eq!((past.forget_day(day), past.forget_day(day)), (true, false));
        assert_eq!((ids(), read(&past.record()).contains("mine")), ("2".into(), true));
        past.forget();
        assert_eq!(read(&past.record()), "");
    }
}
