use super::Table;
use serde::Deserialize;

/// The programs that listen to the host. Each is a program and its arguments. Either `listen` does
/// all of it, or `record` and `transcribe` do it together.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mic {
    /// Prints what was said. With it, `record` and `transcribe` are not used.
    pub listen: Vec<String>,
    /// Prints the path of a WAV file for each thing said.
    pub record: Vec<String>,
    /// A program to keep running for the others to ask. Its input closes when the hub ends.
    pub server: Vec<String>,
    /// Gets that path as its last argument, or in place of `{wav}`, and prints what was said.
    pub transcribe: Vec<String>,
    /// Whether an open mic acts only on a line with the name of a persona. A held key needs none.
    pub needs_name: bool,
    /// Whether viewers see what the host says.
    pub captions: bool,
}

impl Default for Mic {
    /// Our own scripts, from the folder of `pulse.toml`. They need Windows and no download.
    fn default() -> Self {
        let script = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File"];
        let run = |args: &[&str]| script.iter().chain(args).map(|arg| arg.to_string()).collect();
        Self {
            listen: vec![],
            record: run(&["listen.ps1", "-HoldKey", "F9", "-OpenKey", "F10"]),
            server: vec![],
            transcribe: run(&["transcribe.ps1"]),
            needs_name: true,
            captions: true,
        }
    }
}

impl Table for Mic {}

#[cfg(test)]
mod tests {
    use crate::config::Config;

    const ENE: &str = "[persona.ene]\nname = 'Ene'\ncharacter = 'a tease'\n";

    #[test]
    fn one_program_can_listen_in_place_of_two() {
        let mic = |more: &str| Config::parse(&format!("{ENE}[mic]\n{more}")).unwrap().mic.unwrap();
        assert!(mic("").listen.is_empty(), "the two that need no download");
        assert_eq!(mic("listen = ['hear', '-x']").listen, ["hear", "-x"]);
    }

    #[test]
    fn a_mic_shows_captions_and_needs_a_name_unless_told() {
        let mic = |more: &str| Config::parse(&format!("{ENE}[mic]\n{more}")).unwrap().mic.unwrap();
        assert!(mic("").needs_name && mic("").captions);
        assert!(!mic("needs_name = false").needs_name && !mic("captions = false").captions);
    }
}
