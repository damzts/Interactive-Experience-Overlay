//! What is on each view, from `world.toml`. It is the only setting that changes while the hub runs: by hand in that file, or in
//! the editor, which writes the same file. So the file is always what counts.

use crate::Hub;
use parking_lot::Mutex;
use pulse_settings::{
    cast::Cast,
    config::{Config, Edit, SHIPPED_WORLD, World},
    look::looks,
    themes,
};
use pulse_wire::stage;
use serde_json::{Value, json};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::{Arc, Weak},
    time::Duration,
};

/// How often the hub looks whether the owner changed the file.
const LOOK: Duration = Duration::from_secs(1);

pub struct Layout {
    file: PathBuf,
    /// For what a component lacks.
    config: &'static Config,
    now: Mutex<Now>,
}

struct Now {
    /// That of the file when it was last read, also if it had a mistake.
    text: String,
    /// What the hub wrote itself, if it did.
    wrote: Option<String>,
    told: Value,
}

/// Why nothing was saved.
#[derive(Debug, PartialEq)]
pub enum Unsaved {
    /// The file is another one by now.
    Changed,
    Wrong(String),
}

fn build(text: &str) -> String {
    let mut hash = DefaultHasher::new();
    text.hash(&mut hash);
    format!("{:016x}", hash.finish())
}

/// Without a file it is the one that Pulse was built with.
fn read(file: &Path) -> Result<String, String> {
    match fs::read_to_string(file) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(SHIPPED_WORLD.into()),
        Err(e) => Err(format!("cannot read {}: {e}", file.display())),
    }
}

/// A reader never finds half of a file.
fn write(file: &Path, text: &str) -> std::io::Result<()> {
    let half = file.with_extension("toml.new");
    fs::write(&half, text)?;
    fs::rename(&half, file)
}

impl Layout {
    /// `config` has read the file already, so it cannot have a mistake that the owner was not told.
    pub fn new(file: PathBuf, config: &'static Config) -> Self {
        let text = read(&file).unwrap_or_default();
        let told = Self::tell(config, &text, &config.world);
        Self { file, config, now: Mutex::new(Now { text, wrote: None, told }) }
    }

    fn tell(config: &Config, text: &str, world: &World) -> Value {
        let cast = config.cast().ok().flatten();
        let looks = cast.as_ref().map(looks);
        // Each with a picture, for the editor.
        let cast = cast.iter().flat_map(Cast::personas).map(|one| {
            let src = one.avatar.all().next().map(|(_, file)| format!("/media/{file}"));
            json!({"id": one.id, "name": one.name, "src": src})
        });
        json!({
            "build": build(text),
            "theme": world.theme,
            "themes": themes::all(),
            "components": config.listed(world),
            "views": world.views(),
            "cast": cast.collect::<Vec<_>>(),
            "looks": looks,
        })
    }

    /// For the pages, to understand by themselves.
    pub fn told(&self) -> Value {
        self.now.lock().told.clone()
    }

    /// Takes over a new text, and lets every page know.
    fn take(&self, now: &mut Now, text: String, hub: &Hub) -> Result<(), String> {
        now.text = text;
        let world = World::parse(&now.text)?;
        let told = Self::tell(self.config, &now.text, &world);
        let has_new_theme = now.told["theme"] != told["theme"];
        now.told = told;
        let put = |id: &str, props: Value| {
            if let Err(why) = hub.say("layout", stage::PUT, json!({"id": id, "kind": id, "props": props}), None) {
                tracing::warn!("the pages did not learn that world.toml changed: {}", why.why);
            }
        };
        put("layout", json!({"build": now.told["build"]}));
        if has_new_theme {
            put("theme", json!({"name": world.theme}));
        }
        Ok(())
    }

    /// Looks whether the owner changed the file. One with a mistake changes nothing on screen.
    fn look(&self, hub: &Hub) {
        let Ok(text) = read(&self.file) else { return };
        let mut now = self.now.lock();
        if text == now.text {
            return;
        }
        match self.take(&mut now, text, hub) {
            Ok(()) => tracing::info!(
                "world.toml has changed, and so have the views. The rest of it counts from the next start"
            ),
            Err(why) => tracing::warn!("world.toml has a mistake, so the screen stays as it is. {why}"),
        }
    }

    /// Writes what the editor made of the file that it knows as `seen`.
    pub fn save(&self, seen: &str, edit: &Edit, hub: &Hub) -> Result<(), Unsaved> {
        let mut now = self.now.lock();
        let text = read(&self.file).map_err(Unsaved::Wrong)?;
        if build(&text) != seen {
            // The editor asks for it next, and that may be before the next look.
            let taken = if text == now.text { World::parse(&text).map(drop) } else { self.take(&mut now, text, hub) };
            let mistake = |why| Unsaved::Wrong(format!("world.toml has a mistake. Correct it first. {why}"));
            return Err(taken.err().map_or(Unsaved::Changed, mistake));
        }
        let new = edit.apply(&text).map_err(Unsaved::Wrong)?;
        if new == text {
            return Ok(());
        }
        let cannot = |e| Unsaved::Wrong(format!("cannot write {}: {e}", self.file.display()));
        // What the owner wrote is kept, and not each step in the editor.
        if self.file.exists() && now.wrote.as_ref() != Some(&text) {
            fs::copy(&self.file, self.file.with_extension("toml.bak")).map_err(cannot)?;
        }
        write(&self.file, &new).map_err(cannot)?;
        now.wrote = Some(new.clone());
        self.take(&mut now, new, hub).map_err(Unsaved::Wrong)
    }
}

/// For as long as the hub is there.
pub fn watch(hub: &Arc<Hub>) {
    let hub: Weak<Hub> = Arc::downgrade(hub);
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(LOOK);
        loop {
            tick.tick().await;
            let Some(hub) = hub.upgrade() else { return };
            if let Some(layout) = hub.layout() {
                layout.look(&hub);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_core::Passes;

    /// A hub whose file has this text, or none.
    fn with(test: &str, text: Option<&str>) -> (Arc<Hub>, PathBuf) {
        let dir = std::env::temp_dir().join(format!("pulse-layout-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("world.toml");
        if let Some(text) = text {
            fs::write(&file, text).unwrap();
        }
        let hub = Hub::new(Passes::default());
        hub.lay_out(Layout::new(file.clone(), Box::leak(Box::new(Config::read("[chat]", text).unwrap()))));
        (hub, file)
    }

    fn edit(x: u32) -> Edit {
        let chat = json!({"name": "chat", "at": {"x": x}});
        let view = json!({"name": "wide", "canvas": [1920, 1080], "sound": true, "components": [chat]});
        serde_json::from_value(json!({"theme": "plain", "views": [view]})).unwrap()
    }

    fn seen(hub: &Hub) -> String {
        hub.layout().unwrap().told()["build"].as_str().unwrap().into()
    }

    #[tokio::test]
    async fn the_editor_writes_the_file_and_keeps_what_the_owner_wrote() {
        let mine = "# mine\n[views.wide]\nchat = { x = 1 }\n";
        let (hub, file) = with("save", Some(mine));
        let layout = hub.layout().unwrap();
        for x in [2, 3] {
            layout.save(&seen(&hub), &edit(x), &hub).unwrap();
            assert_eq!(layout.told()["views"][0]["components"][0]["at"]["x"], f64::from(x));
        }
        assert!(fs::read_to_string(&file).unwrap().starts_with("# mine\n"));
        assert_eq!(fs::read_to_string(file.with_extension("toml.bak")).unwrap(), mine, "not the step before");
        let build = seen(&hub);
        assert!(hub.bus().recent().any(|said| said.body["props"]["build"] == build), "the pages are told");
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[tokio::test]
    async fn without_a_file_the_first_save_makes_one() {
        let (hub, file) = with("none", None);
        hub.layout().unwrap().save(&seen(&hub), &edit(2), &hub).unwrap();
        assert!(fs::read_to_string(&file).unwrap().contains("chat = { x = 2 }"));
        assert!(!file.with_extension("toml.bak").exists());
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[tokio::test]
    async fn a_change_by_hand_is_taken_over_and_never_overwritten() {
        let (hub, file) = with("hand", Some("[views.wide]\nchat = { x = 1 }\n"));
        let (layout, before) = (hub.layout().unwrap(), seen(&hub));
        let by_hand = "theme = 'signal-ghost'\n[views.wide]\nchat = { x = 7 }\n";
        fs::write(&file, by_hand).unwrap();
        assert_eq!(layout.save(&before, &edit(2), &hub), Err(Unsaved::Changed));
        assert_eq!(layout.told()["views"][0]["components"][0]["at"]["x"], 7.0);
        assert!(hub.bus().recent().any(|said| said.body["props"]["name"] == "signal-ghost"));

        let good = seen(&hub);
        fs::write(&file, "[views.wide]\nchat = { x = ").unwrap();
        layout.look(&hub);
        assert_eq!(seen(&hub), good, "a mistake changes nothing on screen");
        let Err(Unsaved::Wrong(why)) = layout.save(&good, &edit(2), &hub) else {
            panic!("it says that it was changed")
        };
        assert!(why.contains("has a mistake"), "{why}");
        let broken = build("[views.wide]\nchat = { x = ");
        assert!(matches!(layout.save(&broken, &edit(2), &hub), Err(Unsaved::Wrong(_))), "nor is it lost");
        assert_eq!(fs::read_to_string(&file).unwrap(), "[views.wide]\nchat = { x = ");
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
}
