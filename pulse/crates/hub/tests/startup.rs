//! The binary refuses to start in any way that would leave the bus open by accident.

use std::process::{Command, Output};

fn pulse(args: &[&str]) -> Output {
    let dir = std::env::temp_dir().join(format!("pulse-startup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    Command::new(env!("CARGO_BIN_EXE_pulse")).args(args).current_dir(dir).output().unwrap()
}

#[test]
fn no_config_and_no_flag_is_refused() {
    let out = pulse(&[]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--dev-open"));
}

#[test]
fn open_mode_is_refused_on_a_public_address() {
    let out = pulse(&["--dev-open", "--bind", "0.0.0.0:0"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("loopback"));
}

/// Runs `--check` on a config in a folder of its own. The port is given as free or taken.
fn check(name: &str, config: &str, files: &[(&str, &str)], port: u16) -> (Option<i32>, String) {
    let home = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("check-{name}"));
    let _ = std::fs::remove_dir_all(&home);
    for (file, text) in [("pulse.toml", config)].iter().chain(files) {
        std::fs::create_dir_all(home.join(file).parent().unwrap()).unwrap();
        std::fs::write(home.join(file), text).unwrap();
    }
    let path = home.join("pulse.toml");
    let out = pulse(&["--check", "--config", path.to_str().unwrap(), "--bind", &format!("127.0.0.1:{port}")]);
    let left = std::fs::read_dir(&home).unwrap().count();
    let had = 1 + files.iter().map(|(f, _)| f.split('/').next()).collect::<std::collections::HashSet<_>>().len();
    assert_eq!(left, had, "it leaves no file behind");
    (out.status.code(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

/// Every feature with something to miss. This test's own program stands in for the engines.
fn everything() -> String {
    let me = std::env::current_exe().unwrap();
    let me = me.display();
    format!(
        "[persona]\nmedia = 'pics'\navatar = {{ neutral = 'a.png', happy = 'ene/b.webp' }}\n[idle]\n[events]\n[reader]\n\
         [voice]\ncommand = ['{me}', 'say.py', '{{out}}']\nserver = ['{me}', 'neural-voice.ps1']\n\
         [mic]\nrecord = ['{me}']\ntranscribe = ['{me}', '-H', 'FAKE-ARG']\n\
         [claude]\napi_key = 'FAKE-KEY'\n[responder]\n"
    )
}

const FILES: [(&str, &str); 6] = [
    ("pics/a.png", ""),
    ("pics/ene/b.webp", ""),
    ("phrasebook.toml", "[[line]]\ntext = 'hm'\n"),
    ("say.py", ""),
    ("neural-voice.ps1", ""),
    ("supertonic/model", ""),
];

#[test]
fn a_check_passes_when_everything_is_there() {
    let (code, said) = check("whole", &everything(), &FILES, 0);
    assert_eq!(code, Some(0), "{said}");
    assert!(!said.contains("BROKEN") && said.contains("happy picture"), "{said}");
    assert!(!said.contains("FAKE"), "{said}");
}

#[test]
fn a_check_names_each_thing_that_is_missing() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let config = everything().replace("record = ['", "record = ['no-such-program', '")
        + "[errand]\nrepo = 'r'\nbase = 'b'\n\
        [errand.agents.coder]\ndescription = 'x'\nskills = ['skills/dev']\n";
    let files = [("neural-voice.ps1", ""), ("phrasebook.toml", "[events]\nsub = ['{nmae}']"), ("pics/a.png", "")];
    let (code, said) = check("broken", &config, &files, taken.local_addr().unwrap().port());
    assert_eq!(code, Some(1), "{said}");
    let broken: Vec<&str> = said.lines().filter(|l| l.starts_with("BROKEN")).collect();
    let want = [
        ("address", "bind"),
        ("happy picture", "b.webp"),
        ("[voice] command", "say.py"),
        ("[voice] server", "setup-voice.ps1"),
        ("[mic] record", "no-such-program"),
        ("[idle]", "no lines"),
        ("[events]", "may only use {name}"),
        ("[errand] github_token", "empty"),
        ("[errand] skills", "skills/dev"),
    ];
    assert_eq!(broken.len(), want.len(), "{said}");
    for (line, (what, why)) in broken.iter().zip(want) {
        assert!(line.contains(what) && line.contains(why), "{what}: {line}");
    }
    assert!(!said.contains("FAKE"), "{said}");
}

#[test]
fn a_check_reads_the_config_as_the_hub_does() {
    let (code, said) = check("config", "[reader]\n", &[], 0);
    assert_eq!(code, Some(2), "{said}");
    assert!(said.contains("[reader] needs [persona]"), "{said}");
}
