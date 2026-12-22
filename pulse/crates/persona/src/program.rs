//! Programs the host chose in the config, for hearing and for speaking.

use std::{
    path::Path,
    process::{Child, Command, Stdio},
};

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

/// Starts one that stays up for others to ask. It ends itself when its input closes, which
/// is when the `Child` is dropped or the hub is gone.
pub fn keep(command: &[String], home: &Path) -> std::io::Result<Child> {
    program(command, home)?.stdin(Stdio::piped()).stdout(Stdio::null()).spawn()
}
