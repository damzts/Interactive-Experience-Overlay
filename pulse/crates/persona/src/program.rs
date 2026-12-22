//! Programs the host chose in the config, for hearing and for speaking.

use std::{
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

/// How long a program may take to end by itself.
const GRACE: Duration = Duration::from_secs(5);

/// A program that runs for as long as this is held. It ends itself when its input closes.
/// Dropping this blocks until it is gone, so that the next one finds the port and the mic free.
pub struct Running(pub Child);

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
