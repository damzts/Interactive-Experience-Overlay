//! Programs the host chose in the config, for hearing and for speaking.

use crate::steady_ms;
use std::{
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

/// How long a program may take to end by itself.
const GRACE: Duration = Duration::from_secs(5);

/// A program that runs for as long as this is held. It ends itself when its input closes.
/// Dropping this blocks until it is gone, so that the next one finds the port and the mic free.
pub struct Running(pub Child);

impl Running {
    pub fn ended(&mut self) -> Option<String> {
        match self.0.try_wait() {
            Ok(None) => None,
            Ok(Some(status)) => Some(status.to_string()),
            Err(why) => Some(why.to_string()),
        }
    }
}

/// So many lines in a row without a clip, and the server hangs.
const MISSES: u32 = 3;

/// Whether the server of a voice still answers, which only the lines that need it can tell.
#[derive(Debug, Default)]
pub struct Answers(Mutex<Heard>);

#[derive(Debug, Default)]
struct Heard {
    /// Lines from before this do not count, in `steady_ms`.
    from: u64,
    /// Lines in a row without a clip.
    missed: u32,
    clip: bool,
}

impl Answers {
    fn heard(&self) -> MutexGuard<'_, Heard> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A new server is there. The lines of its first `loading` may fail.
    pub fn started(&self, loading: Duration) {
        *self.heard() = Heard { from: steady_ms() + loading.as_millis() as u64, ..Heard::default() };
    }

    /// A clip was made now. One from the cache proves nothing about the server.
    pub fn clip(&self) {
        let mut heard = self.heard();
        (heard.missed, heard.clip) = (0, true);
    }

    /// A line that was said at `at` got no clip.
    pub fn no_clip(&self, at: u64) {
        let mut heard = self.heard();
        heard.missed += u32::from(at >= heard.from);
    }

    /// Whether a clip was made since the server started.
    pub fn any(&self) -> bool {
        self.heard().clip
    }

    /// Why the server has to be started again although it runs.
    pub fn hung(&self) -> Option<String> {
        (self.heard().missed >= MISSES).then(|| format!("it runs, but {MISSES} lines in a row got no clip"))
    }
}

/// Waits for a program to end. One that takes longer than `limit` is stopped, and gives nothing.
pub fn finish(child: &mut Child, limit: Duration) -> std::io::Result<Option<ExitStatus>> {
    let started = Instant::now();
    while started.elapsed() < limit {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill()?;
    child.wait()?;
    Ok(None)
}

impl Drop for Running {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let asked = Instant::now();
        while asked.elapsed() < GRACE {
            if !matches!(self.0.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        tracing::warn!(id = self.0.id(), "a program did not end by itself");
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A program and its arguments as the config names them, to run in `home`.
pub fn program(command: &[String], home: &Path) -> std::io::Result<Command> {
    let [name, args @ ..] = command else {
        return Err(std::io::Error::other("a command in the config is empty"));
    };
    // A path, unlike a bare name, is relative to the config's folder on every system.
    let local = home.join(name);
    let mut command =
        Command::new(if name.contains(['/', '\\']) && local.is_file() { local.as_path() } else { Path::new(name) });
    command.args(args);
    if !home.as_os_str().is_empty() {
        command.current_dir(home);
    }
    Ok(command)
}

/// What a script of ours needs beside it, and what puts it there.
const NEEDS: [(&str, &str, &str); 2] =
    [("neural-voice.ps1", "supertonic", "setup-voice.ps1"), ("whisper-server.ps1", "whisper", "setup-whisper.ps1")];

/// Whether `program` would find the program, and the script it is given, without running it.
/// An error names no other argument, because one may hold a key.
pub fn find(command: &[String], home: &Path) -> Result<(), String> {
    let name = program(command, home).map_err(|e| e.to_string())?.get_program().to_owned();
    // Windows looks for `powershell.exe` when asked for `powershell`. A link to a program counts.
    let there = |path: &Path| {
        let there = |path: &Path| path.symlink_metadata().is_ok_and(|m| !m.is_dir());
        there(path) || cfg!(windows) && path.extension().is_none() && there(&path.with_extension("exe"))
    };
    let folders = std::env::var_os("PATH").unwrap_or_default();
    let on_path = Path::new(&name).components().count() == 1
        && std::env::split_paths(&folders).any(|folder| there(&folder.join(&name)));
    if !on_path && !there(&home.join(&name)) && !there(Path::new(&name)) {
        // It may be a default, so the owner has no name to correct.
        let what_to_do = if name == "powershell" {
            "It runs the scripts that come with Pulse, which need Windows. Elsewhere, set a program of your own"
        } else {
            "Install it or correct its name"
        };
        return Err(format!("there is no program {}. {what_to_do}", name.to_string_lossy()));
    }
    let script = |arg: &&String| [".ps1", ".py", ".sh", ".bat", ".cmd", ".js"].iter().any(|end| arg.ends_with(end));
    let Some(script) = command[1..].iter().find(script) else { return Ok(()) };
    let path = home.join(script);
    if !path.is_file() {
        return Err(format!("there is no script {}", path.display()));
    }
    for (needy, folder, setup) in NEEDS {
        if path.ends_with(needy) && !path.with_file_name(folder).is_dir() {
            return Err(format!("{needy} has nothing to load. Run {setup} once"));
        }
    }
    Ok(())
}

/// Starts one that stays up for others to ask.
pub fn keep(command: &[String], home: &Path) -> std::io::Result<Running> {
    program(command, home)?.stdin(Stdio::piped()).stdout(Stdio::null()).spawn().map(Running)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_gone_once_it_is_let_go_of() {
        let home = std::env::temp_dir().join(format!("pulse-program-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        // Reads its input to the end, and then leaves a file behind.
        let args =
            if cfg!(windows) { ["cmd", "/c", "sort & echo x> ended"] } else { ["sh", "-c", "cat; echo x > ended"] };
        let running = keep(&args.map(String::from), &home).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(!home.join("ended").exists());
        drop(running);
        assert!(home.join("ended").exists());
        std::fs::remove_dir_all(home).unwrap();
    }
}
