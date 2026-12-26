//! The binary refuses to start in any way that would leave the bus open by accident.

use std::process::{Command, Output};

fn command(args: &[&str]) -> Command {
    let dir = std::env::temp_dir().join(format!("pulse-startup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pulse"));
    command.args(args).current_dir(dir);
    command
}

fn pulse(args: &[&str]) -> Output {
    command(args).output().unwrap()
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
        "[cast]\nmain = 'ene'\nmedia = 'pics'\n\
         [persona.kaz]\nname = 'Kaz'\ncharacter = 'a robot'\navatar = {{ sad = 'kaz.png' }}\n\
         voice = {{ command = ['{me}', 'kaz.py', '{{out}}'] }}\n\
         [persona.ene]\nname = 'Ene'\ncharacter = 'a tease'\navatar = {{ neutral = 'a.png', happy = ['a.png', 'ene/b.webp'], thinking = ['c.gif'] }}\n\
         [persona.ene.voice]\ncommand = ['{me}', 'say.py', '{{out}}']\nserver = ['{me}', 'neural-voice.ps1']\n\
         [idle]\nwho = ['kaz']\n[events]\n[reader]\n\
         [mic]\nlisten = ['{me}', '-H', 'FAKE-ARG']\n\
         [claude]\napi_key = 'FAKE-KEY'\n[responder]\n"
    )
}

const FILES: [(&str, &str); 9] = [
    ("pics/kaz.png", ""),
    ("kaz.py", ""),
    ("pics/a.png", ""),
    ("pics/ene/b.webp", ""),
    ("pics/c.gif", ""),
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
    let config = everything()
        .replace("listen = ['", "listen = ['no-such-program', '")
        .replace("[events]", "[events]\nphrasebook = 'lines.toml'")
        + "[github]\nrepo = 'r'\nbase = 'b'\n\
        [session]\n[agents.coder]\ndescription = 'x'\nskills = ['skills/dev']\n[context]\nstyle = 'notes/style.md'\n";
    let files = [
        ("neural-voice.ps1", ""),
        ("phrasebook.toml", "line = [{ text = 'his', who = ['ene'] }]"),
        ("lines.toml", "line = [{ event = 'sub', text = '{nmae}' }]"),
        ("pics/a.png", ""),
    ];
    let (code, said) = check("broken", &config, &files, taken.local_addr().unwrap().port());
    assert_eq!(code, Some(1), "{said}");
    let broken: Vec<&str> = said.lines().filter(|l| l.starts_with("BROKEN")).collect();
    let want = [
        ("address", "bind"),
        ("[persona.ene] happy picture", "b.webp"),
        ("[persona.ene] thinking picture", "c.gif"),
        ("[persona.ene.voice] command", "say.py"),
        ("[persona.ene.voice] server", "setup-voice.ps1"),
        ("[persona.kaz] sad picture", "kaz.png"),
        ("[persona.kaz.voice] command", "kaz.py"),
        ("[mic] listen", "no-such-program"),
        ("[events]", "may only use {name}"),
        ("[idle] lines for kaz", "no line that it may say"),
        ("[agents.coder]", "skills/dev"),
        ("[context] style", "style.md"),
        ("[github] token", "`github_token` is empty"),
    ];
    assert_eq!(broken.len(), want.len(), "{said}");
    for (line, (what, why)) in broken.iter().zip(want) {
        assert!(line.contains(what) && line.contains(why), "{what}: {line}");
    }
    assert!(!said.contains("FAKE"), "{said}");
}

#[test]
fn a_check_looks_for_the_pictures_without_a_persona_too() {
    let config = "[cast]\nmedia = 'pics'\n";
    let (code, said) = check("pictures", config, &[("pics/a.png", "")], 0);
    assert!(code == Some(0) && said.contains("[cast] media \"pics\""), "{said}");
    let (code, said) = check("no-pictures", config, &[], 0);
    assert!(code == Some(1) && said.contains("there is no folder"), "{said}");
}

#[test]
fn a_check_refuses_a_pass_that_the_start_refuses() {
    let pass = "[[pass]]\nwho = 'vote'\nkey = 'FAKE'\n[[pass]]\nwho = 'theme'\nkey = 'FAKE'\n";
    let (code, said) = check("clash", &format!("[vote]\n{pass}"), &[], 0);
    assert_eq!(code, Some(1), "{said}");
    for who in ["vote", "theme"] {
        let told = format!("delete the [[pass]] for {who}");
        assert!(said.lines().any(|line| line.starts_with("BROKEN") && line.contains(&told)), "{said}");
    }
    assert!(!said.contains("FAKE"), "{said}");
    // Without its table, somebody else may do what `vote` does.
    let own = "[chat]\n[[pass]]\nwho = 'vote'\nkey = 'k'\n";
    assert_eq!(check("own-vote", own, &[], 0).0, Some(0));
}

#[test]
fn a_check_names_a_topic_that_nobody_says() {
    let rules = "[twitch]\nchannel = 'c'\n[[pass]]\nwho = 'lamp'\nkey = 'k'\nsay = ['lamp.**']\n\
        [[when]]\nhear = 'twitch.evnt'\nsay = 'a.b'\n[[when]]\nhear = 'twitch.*'\nsay = 'a.b'\n\
        [[when]]\nhear = 'lamp.on'\nsay = 'a.b'\n[[when]]\nhear = 'a.b'\nsay = 'c.d'\n[[when]]\nhear = 'do.brb'\nsay = 'a.b'\n";
    let (code, said) = check("silent", rules, &[], 0);
    let broken: Vec<&str> = said.lines().filter(|line| line.starts_with("BROKEN")).collect();
    assert!(code == Some(1) && broken.len() == 2, "{said}");
    // Without a persona nobody listens for commands.
    assert!(broken[0].contains("hears \"do.brb\"") && broken[1].contains("hears \"twitch.evnt\""), "{said}");
}

#[test]
fn a_try_says_what_the_rules_make_of_something_and_starts_nothing() {
    let rules = "[persona.ene]\nname = 'Ene'\ncharacter = 'a tease'\n[twitch]\nchannel = 'c'\n\
        [[when]]\nhear = 'twitch.event'\nis = { kind = 'raid' }\ndo = ['!say {viewers} came!', '!lamp on', '!effect rain']\n\
        [[when]]\nhear = 'twitch.event'\nabove = { viewers = 99 }\nsay = 'a.b'\n\
        [[when]]\nhear = 'do.lamp'\nif = { voice.quiet = true }\nrest_seconds = 9\nsay = 'stage.put'\nbody = { id = '{args}' }\n";
    let world = [("world.toml", "[effects.rain]\nby = ['program']")];
    check("try", rules, &world, 0);
    let config = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("check-try/pulse.toml");
    let tries = |said: &[&str]| {
        let out = pulse(&[&["--config", config.to_str().unwrap(), "--try"], said].concat());
        assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap().replace("\r\n", "\n")
    };
    let want = r#"twitch.event {"kind":"raid","viewers":40}, as if `twitch` said it
  rule 1, "!say {viewers} came!": acts
    does !say 40 came!
    does !lamp on
      rule 3, "stage.put": acts, if voice.quiet is true, and then rests for 9 seconds
        says stage.put {"id":"on"}
    brings the effect rain
  rule 2, "a.b": does nothing, because `viewers` is 40 and must be above 99
"#;
    assert_eq!(tries(&["twitch.event", "kind=raid", "viewers=40"]), want);
    assert_eq!(tries(&["room.heat"]), "room.heat {}, which nothing that is on says\n  No rule hears that.\n");
    assert!(!config.with_file_name("cache").exists());
    for wrong in [&["--try"][..], &["--try", "a.b", "--check"], &["--try", "a.b", "40"]] {
        assert_eq!(pulse(&[&["--config", config.to_str().unwrap()], wrong].concat()).status.code(), Some(2));
    }
}

#[tokio::test]
async fn the_window_says_once_what_was_refused_and_to_whom() {
    use std::io::BufRead;
    let config = "[[pass]]\nwho = 'lamp'\nkey = 'right'\nsay = ['lamp.on']\n";
    check("refused", config, &[], 0);
    let config = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("check-refused/pulse.toml");
    let bind = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    let mut hub = command(&["--config", config.to_str().unwrap(), "--bind", &bind])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = std::io::BufReader::new(hub.stdout.take().unwrap()).lines().map_while(Result::ok);
    let up = lines.find(|line| line.contains("hub up on"));
    let run = async || -> Result<(), pulse_link::Error> {
        let join = |key: &str, hear: &[&str]| pulse_link::Join {
            who: "lamp".into(),
            key: Some(key.into()),
            hear: hear.iter().map(|topic| topic.to_string()).collect(),
            ..Default::default()
        };
        let url = format!("ws://{bind}/ws");
        for (key, hear) in [("SECRET", &[][..]), ("SECRET", &[]), ("right", &["twitch.chat"])] {
            let Ok(mut link) = pulse_link::Link::join(&url, join(key, hear)).await else { continue };
            // The hub closes a link that it does not let in.
            let _ = link.say("lamp.off", serde_json::json!({"text": "SECRET"})).await;
            while !matches!(link.recv().await, Ok(Some(pulse_wire::Down::Nope { .. }) | None) | Err(_)) {}
        }
        Ok(())
    };
    let ran = run().await;
    let _ = hub.kill();
    hub.wait().unwrap();
    ran.unwrap();
    assert!(up.is_some());
    let said: Vec<String> = lines.filter(|line| line.contains("was refused")).collect();
    let want = ["unknown node or wrong key", "does not let it hear twitch.chat", "pass does not cover lamp.off"];
    assert!(said.len() == want.len() && said.iter().zip(want).all(|(line, why)| line.contains(why)), "{said:#?}");
    assert!(!said.concat().contains("SECRET"));
}

#[test]
fn an_engine_of_the_mic_runs_the_scripts_that_come_with_pulse() {
    let config = "[persona.ene]\nname = 'Ene'\ncharacter = 'a tease'\n[mic]\nengine = 'nemo'\n";
    let scripts = [("listen.ps1", ""), ("nemo-server.ps1", "")];
    let ours = [scripts[0], scripts[1], ("nemo/model", "")];
    if cfg!(windows) {
        let (code, said) = check("mic-alone", config, &[], 0);
        assert_eq!(code, Some(1), "{said}");
        assert!(scripts.iter().all(|(script, _)| said.contains(script)), "{said}");
        let (code, said) = check("mic-not-set-up", config, &scripts, 0);
        assert!(code == Some(1) && said.contains("Run setup-nemo.ps1 once"), "{said}");
        let (code, said) = check("mic", config, &ours, 0);
        assert_eq!(code, Some(0), "{said}");
    }

    // Without programs to find, as on a system that has no `powershell`.
    check("mic-elsewhere", config, &ours, 0);
    let config = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("check-mic-elsewhere/pulse.toml");
    let args = ["--check", "--config", config.to_str().unwrap(), "--bind", "127.0.0.1:0"];
    let out = command(&args).env("PATH", "").output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{said}");
    for what in ["listen", "server"] {
        let line = said.lines().find(|line| line.starts_with(&format!("BROKEN  [mic] {what}"))).unwrap_or_default();
        assert!(line.contains("no program powershell") && line.contains("need Windows"), "{said}");
    }
}

#[test]
fn an_event_that_is_off_and_still_brings_an_effect_is_told_by_the_check_and_at_the_start() {
    use std::io::BufRead;
    let config = "[persona.ene]\nname = 'Ene'\ncharacter = 'a tease'\n[events.follow]\non = false\n";
    let (code, said) = check("still-seen", config, &[("phrasebook.toml", "")], 0);
    let line = said.lines().find(|line| line.contains("`spark`")).unwrap_or_default();
    assert!(code == Some(0) && line.starts_with("ok ") && line.contains("[effects."), "{said}");

    let config = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("check-still-seen/pulse.toml");
    let mut hub = command(&["--config", config.to_str().unwrap(), "--bind", "127.0.0.1:0"])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let lines = std::io::BufReader::new(hub.stdout.take().unwrap()).lines().map_while(Result::ok);
    let start: Vec<String> = lines.take_while(|line| !line.contains("hub up on")).collect();
    let _ = hub.kill();
    hub.wait().unwrap();
    assert_eq!(start.iter().filter(|line| line.contains("`spark`")).count(), 1, "{start:?}");
}

#[test]
fn a_check_reads_the_config_as_the_hub_does() {
    let (code, said) = check("config", "[reader]\n", &[], 0);
    assert_eq!(code, Some(2), "{said}");
    assert!(said.contains("[reader] needs a persona"), "{said}");
    let (code, said) = check("unknown", "[chat]\n[errand]\nrepo = 'FAKE'\n", &[], 0);
    assert_eq!(code, Some(2), "{said}");
    assert!(said.contains("line 2: unknown field `errand`") && !said.contains("FAKE"), "{said}");
}

#[test]
fn the_log_of_a_run_is_kept_with_the_one_before_and_a_second_hub_leaves_it_alone() {
    let home = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("startup-log");
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("pulse.toml"), "[chat]\n").unwrap();
    let config = home.join("pulse.toml");
    let read = |file: &str| std::fs::read_to_string(home.join("cache").join(file)).unwrap_or_default();
    let run = |bind: &str| {
        let args = ["--config", config.to_str().unwrap(), "--bind", bind];
        let mut hub = std::process::Command::new(env!("CARGO_BIN_EXE_pulse"))
            .args(args)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        for _ in 0..100 {
            if read("pulse.log").contains(&format!("hub up on http://{bind}")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = hub.kill();
        hub.wait().unwrap();
    };
    let free = || std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    let (first, second) = (free(), free());
    run(&first);
    run(&second);
    assert!(read("pulse.old.log").contains(&first) && read("pulse.log").contains(&second));
    assert!(!read("pulse.log").contains('\u{1b}'), "no colour codes");

    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let out = pulse(&["--config", config.to_str().unwrap(), "--bind", &taken.local_addr().unwrap().to_string()]);
    assert!(!out.status.success());
    assert!(read("pulse.log").contains(&second), "the log of the last hub that ran is still there");
}

/// A console that ignores Ctrl+C hands that on to every program started in it, so the hub has to undo it.
#[cfg(windows)]
#[test]
fn ctrl_c_stops_the_hub_also_where_it_is_ignored() {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // In a console of its own, because Ctrl+C reaches every program of one.
    let script = r#"
        $ErrorActionPreference = 'Stop'
        Add-Type -Namespace Pulse -Name Keys -MemberDefinition '
            [DllImport("kernel32.dll")] public static extern bool SetConsoleCtrlHandler(IntPtr handler, bool add);
            [DllImport("kernel32.dll")] public static extern bool GenerateConsoleCtrlEvent(uint key, uint group);'
        if (-not [Pulse.Keys]::SetConsoleCtrlHandler([IntPtr]::Zero, $true)) { exit 3 }
        $start = New-Object Diagnostics.ProcessStartInfo $env:PULSE_EXE, '--dev-open --bind 127.0.0.1:0'
        $start.UseShellExecute = $false
        $start.RedirectStandardOutput = $true
        $hub = [Diagnostics.Process]::Start($start)
        try {
            do { $line = $hub.StandardOutput.ReadLine() } until ($null -eq $line -or $line -match 'hub up on')
            if ($null -eq $line) { exit 4 }
            if (-not [Pulse.Keys]::GenerateConsoleCtrlEvent(0, 0)) { exit 5 }
            if (-not $hub.WaitForExit(5000)) { exit 6 }
        } finally {
            if (-not $hub.HasExited) { $hub.Kill() }
        }
    "#;
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("PULSE_EXE", env!("CARGO_BIN_EXE_pulse"))
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .unwrap();
    // 6 is a hub that ran on.
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn a_folder_of_the_owner_adds_to_what_there_is_and_a_mistake_in_it_stops_the_start() {
    let files = [
        ("world.toml", "theme = 'night'\n[components.clock]\nx = 5\n[effects.snow]\nby = ['viewer']"),
        ("my-world/components/clock/component.toml", "shows = []\nposition = { x = 1, y = 1, width = 9, height = 9 }"),
        ("my-world/components/clock/clock.js", ""),
        ("my-world/components/clock/clock.css", ""),
        ("my-world/effects/snow.js", ""),
        ("my-world/themes/night.css", ""),
        (
            "my-world/effects.toml",
            "[[effect]]\nname = 'snow'\nenglish = 'snow'\nspanish = 'nieve'\n\
             seconds = 9\nrest_seconds = 0\nby = ['host']",
        ),
    ];
    let (code, said) = check("own", "[chat]", &files, 0);
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("my-world, with component clock, effect snow, theme night"), "{said}");
    assert!(said.contains("world, with clock"), "{said}");

    let (code, said) = check("own-wrong", "[chat]", &files[..3], 0);
    assert!(code == Some(2) && said.contains("my-world/components/clock/clock.css is not there"), "{said}");
}

#[test]
fn an_effect_made_of_pictures_names_one_that_is_not_there() {
    let hearts = |picture: &str| {
        format!(
            "[[effect]]\nname = 'hearts'\nenglish = 'hearts'\nspanish = 'corazones'\nseconds = 9\n\
             rest_seconds = 0\nby = ['raid']\npictures = ['{picture}']\nmoves = 'falls'\n"
        )
    };
    let on = "[chat]\n[cast]\nmedia = 'pics'\n";
    let with = |name: &str, picture: &str, config: &str| {
        check(name, config, &[("my-world/effects.toml", &hearts(picture)), ("pics/a/b.png", "")], 0)
    };
    let (code, said) = with("pictures-there", "a/b.png", on);
    assert!(code == Some(0) && said.contains("ok      effect hearts, picture \"a/b.png\""), "{said}");
    for (name, picture, config, why) in [
        ("lost", "a/c.png", on, "c.png. Put it there or correct `pictures`"),
        ("up", "../a.png", on, "by a path inside `media`"),
        ("far", "https://x.example/a.png", on, "by a path inside `media`"),
        ("root", "/a.png", on, "by a path inside `media`"),
        ("bare", "a/b.png", "[chat]", "needs `media` under [cast]"),
    ] {
        let (code, said) = with(&format!("pictures-{name}"), picture, config);
        assert!(code == Some(1) && said.contains("BROKEN  effect hearts, picture") && said.contains(why), "{said}");
    }
    let config = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("check-pictures-lost/pulse.toml");
    let out = pulse(&["--config", config.to_str().unwrap(), "--bind", "127.0.0.1:0"]);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.code() == Some(2) && said.contains("effect hearts, picture \"a/c.png\""), "{said}");
}

#[test]
fn a_value_of_the_system_out_of_range_stops_the_start() {
    let with = |name: &str, text: &str| check(name, "[chat]", &[("system.toml", text)], 0);
    let (code, said) = with("system", "[mouth]\nqueue = 20");
    assert!(code == Some(0) && said.contains("system.toml") && !said.contains("system.toml is not there"), "{said}");
    let (code, said) = with("system-wrong", "[mouth]\nqueue = 0");
    assert!(
        code == Some(2) && said.contains("system.toml: [mouth] `queue` must be a whole number, 1 to 100"),
        "{said}"
    );
}

#[test]
fn a_check_finds_a_command_of_a_rule_that_nobody_hears() {
    for (cmd, works) in [("!say hi", true), ("!shush", true), ("!digest", false), ("!lamp on", false), ("!vote", false)]
    {
        let rule = format!(
            "[persona.ene]\nname = 'Ene'\ncharacter = 'x'\n[[when]]\nhear = 'do.brb'\ndo = '{cmd}'\nrest_seconds = 60\n"
        );
        let (code, said) = check("unheard", &rule, &[], 0);
        let told = format!("BROKEN  [[when]] does {}: nothing", cmd.split(' ').next().unwrap());
        assert_eq!((code, said.contains(&told)), (Some(i32::from(!works)), !works), "{cmd}: {said}");
    }
}

#[test]
fn a_prompt_that_cannot_be_filled_in_stops_the_start() {
    let with = |name: &str, text: &str| check(name, "[chat]", &[("prompts.toml", text)], 0);
    let (code, said) = with("prompts", "[answer]\nhost = 'Be bold. {length}'");
    assert!(code == Some(0) && said.contains("prompts.toml") && !said.contains("prompts.toml is not there"), "{said}");
    let (code, said) = with("prompts-wrong", "[answer]\nhost = '{lenght}'");
    assert!(code == Some(2) && said.contains("prompts.toml: [answer] `host` has {lenght}"), "{said}");
}
