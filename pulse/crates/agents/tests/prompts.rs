//! That a changed `prompts.toml` changes what Claude is told. It has a program of its own, because the file is read once.

mod common;

use pulse_agents::known::Known;
use pulse_settings::prompts;

#[tokio::test]
async fn claude_is_told_what_the_file_says() {
    prompts::open(
        "[persona]\nwho = '{character}, called {name}'\nmood = ''\nnow = ''\n\
         [answer]\nothers = ''\nhost = 'Help your host. {length}!'\nprivate_life = ''\ntwo_sentences = 'At most {letters}'",
    )
    .unwrap();
    let system = common::system_of_kaz(&Known::default(), "prompts").await;
    let languages = "Write only in these languages: Spanish. If what you got is in none of them, write in Spanish.";
    assert_eq!(system, format!("a robot, called Kaz. Help your host. At most 140! {languages}"));
    assert!(prompts::open("").is_err(), "it is read once");
}
