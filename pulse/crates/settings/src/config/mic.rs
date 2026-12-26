use super::Table;
use crate::engine::{Device, Hearing, Hears};
use serde::Deserialize;

/// What listens to the host. `engine::fit_mic` fills in the programs of an `engine`. Each comes with its
/// arguments. Either `listen` does all of it, or `record` and `transcribe` do it together.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mic {
    /// One that comes with Pulse, in place of the programs below.
    pub engine: Option<Hears>,
    /// Without it, the graphics card if the setup of the engine got the build for that.
    pub device: Option<Device>,
    /// Which model of whisper.
    pub model: Option<Hearing>,
    /// Of the processor, for whisper.
    pub threads: Option<u8>,
    /// How strongly NeMo is taught the names. From 3 up it wrote names that nobody said.
    pub name_boost: f64,
    /// Whether the mic is open at the start.
    pub open: bool,
    /// Quieter than this is never speech, of 32767.
    pub min_level: u16,
    /// The keys of our own programs. An empty one is no key.
    pub hold_key: String,
    pub open_key: String,
    /// What the engine listens for, like `es`. `auto` works it out each time.
    pub language: String,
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
    fn default() -> Self {
        Self {
            engine: None,
            device: None,
            model: None,
            threads: None,
            name_boost: 2.0,
            open: true,
            min_level: 250,
            hold_key: "F9".into(),
            open_key: "F10".into(),
            language: "auto".into(),
            listen: vec![],
            record: vec![],
            server: vec![],
            transcribe: vec![],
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
        assert_eq!(mic("listen = ['hear', '-x']").listen, ["hear", "-x"]);
    }

    #[test]
    fn a_mic_shows_captions_and_needs_a_name_unless_told() {
        let mic = |more: &str| Config::parse(&format!("{ENE}[mic]\nlisten = ['hear']\n{more}")).unwrap().mic.unwrap();
        assert!(mic("").needs_name && mic("").captions);
        assert!(!mic("needs_name = false").needs_name && !mic("captions = false").captions);
    }
}
