//! Writes every signal to a file, one JSON line each, so a bad stream can be replayed.

use pulse_link::{Node, Out};
use pulse_wire::Signal;
use std::{
    fs::File,
    io::{self, Write},
    path::Path,
};

pub struct Recorder {
    file: File,
}

impl Recorder {
    /// One new file per run, so a restart never writes over the stream that went wrong.
    pub fn create(dir: &Path, started: u64) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let file = File::create_new(dir.join(format!("{started}.ndjson")))?;
        Ok(Self { file })
    }
}

impl Node for Recorder {
    fn who(&self) -> &'static str {
        "recorder"
    }

    fn hears(&self) -> &'static [&'static str] {
        &["**"]
    }

    fn on_signal(&mut self, sig: &Signal, _out: &mut Out) {
        let written = serde_json::to_string(sig).map_err(io::Error::from).and_then(|l| writeln!(self.file, "{l}"));
        if let Err(e) = written {
            tracing::warn!(error = %e, "a signal was not recorded");
        }
    }
}
