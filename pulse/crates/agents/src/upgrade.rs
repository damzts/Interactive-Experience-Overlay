//! What an older Pulse left in `cache`. Sessions and tasks were one feature, with one file.

use crate::{budget::save, session_runner, task_runner};
use serde_json::{Value, json};
use std::{io, path::Path};

/// Gives what is in `cache/errand.json` to sessions and tasks, so that what was spent today still
/// counts and what is under way is still followed. It does nothing if there is no such file.
pub fn split_errand(home: &Path) -> io::Result<()> {
    let old = home.join("cache/errand.json");
    let (session, task) = (home.join(session_runner::KEPT), home.join(task_runner::KEPT));
    let text = match std::fs::read(&old) {
        Ok(text) => text,
        Err(_) if !old.exists() => return Ok(()),
        Err(e) => return Err(e),
    };
    // A second try after a crash leaves alone what the first one wrote.
    let first = |file: &Path, kept: Value| if file.exists() { Ok(()) } else { save(file, &kept) };
    match serde_json::from_slice::<Value>(&text) {
        Ok(mut kept) if kept.is_object() => {
            let job = kept["job"].take();
            let on_plan = job["runs_on"] == "subscription";
            let (keys, plans) = if on_plan { (Value::Null, job) } else { (job, Value::Null) };
            kept["job"] = keys;
            first(&session, kept)?;
            first(&task, json!({"job": plans}))?;
        }
        // Damaged: it stays so under the new name, where it counts as the whole limit.
        _ if !session.exists() => return std::fs::rename(&old, &session),
        _ => {}
    }
    std::fs::remove_file(&old)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str, errand: &str) -> std::path::PathBuf {
        let home = std::env::temp_dir().join(format!("pulse-upgrade-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("cache")).unwrap();
        std::fs::write(home.join("cache/errand.json"), errand).unwrap();
        home
    }

    fn read(home: &Path, file: &str) -> Value {
        serde_json::from_slice(&std::fs::read(home.join("cache").join(file)).unwrap()).unwrap()
    }

    #[test]
    fn each_gets_its_own_job_and_sessions_what_was_spent() {
        for (runs_on, session, task) in [("key", "1-1", Value::Null), ("subscription", "", json!("1-1"))] {
            let old = json!({"made": {"x": 1}, "spent": [[5, 1.5]], "job": {"id": "1-1", "runs_on": runs_on}});
            let home = home(runs_on, &old.to_string());
            split_errand(&home).unwrap();
            let kept = read(&home, "session.json");
            assert_eq!((&kept["made"], &kept["spent"]), (&old["made"], &old["spent"]));
            assert_eq!(kept["job"]["id"].as_str().unwrap_or_default(), session);
            assert_eq!(read(&home, "task.json")["job"]["id"], task);
            assert!(!home.join("cache/errand.json").exists());
            split_errand(&home).unwrap();
        }
    }

    #[test]
    fn a_second_try_keeps_what_is_there_and_a_damaged_file_stays_damaged() {
        let twice = home("twice", r#"{"spent": [[5, 1.5]]}"#);
        std::fs::write(twice.join("cache/session.json"), r#"{"spent": [[5, 2.5]]}"#).unwrap();
        split_errand(&twice).unwrap();
        assert_eq!(read(&twice, "session.json")["spent"][0][1], 2.5);
        let damaged = home("damaged", "{");
        split_errand(&damaged).unwrap();
        assert_eq!(std::fs::read_to_string(damaged.join("cache/session.json")).unwrap(), "{");
    }
}
