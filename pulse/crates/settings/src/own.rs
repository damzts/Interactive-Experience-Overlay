//! The owner's folder `my-world`, beside `pulse.toml`: components, effects and themes that did not come with Pulse. It is laid
//! out like `world/` and is read once, at the start.

use crate::{
    components::{self, Component},
    effects::{self, Effect},
    themes,
};
use pulse_wire::stage::Theme;
use std::{fs, path::Path, sync::OnceLock};

pub const FOLDER: &str = "my-world";

#[derive(Debug, Default, PartialEq)]
pub struct Own {
    pub components: Vec<Component>,
    pub effects: Vec<Effect>,
    pub themes: Vec<Theme>,
}

static OWN: OnceLock<Own> = OnceLock::new();

/// Adds what is in `dir` to the lists of what there is. Call it before anything looks at them. Without the folder there is
/// nothing to add.
pub fn open(dir: &Path) -> Result<(), String> {
    if !dir.is_dir() {
        return Ok(());
    }
    let own = read(dir)?;
    OWN.set(own).map_err(|_| format!("{FOLDER} was opened too late, which is a mistake in Pulse"))
}

pub fn get() -> &'static Own {
    OWN.get_or_init(Own::default)
}

/// The names in `dir/what`, in order. A folder that is not there has none.
fn names(dir: &Path, what: &str) -> Result<Vec<String>, String> {
    let entries = match fs::read_dir(dir.join(what)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(format!("cannot read {FOLDER}/{what}: {e}")),
    };
    let mut names: Vec<_> = entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    Ok(names)
}

fn text(dir: &Path, file: &str) -> Result<String, String> {
    fs::read_to_string(dir.join(file)).map_err(|e| format!("cannot read {FOLDER}/{file}: {e}"))
}

fn is_there(dir: &Path, file: &str) -> Result<(), String> {
    dir.join(file).is_file().then_some(()).ok_or_else(|| format!("{FOLDER}/{file} is not there"))
}

/// A name of yours that comes with Pulse too would hide one of the two.
fn is_new<'a>(what: &str, name: &str, mut shipped: impl Iterator<Item = &'a str>) -> Result<(), String> {
    if shipped.any(|other| other == name) {
        return Err(format!(
            "{FOLDER} has a {what} {name:?}, and one of that name comes with Pulse. Give yours another"
        ));
    }
    Ok(())
}

fn read(dir: &Path) -> Result<Own, String> {
    let mut own = Own::default();
    for name in names(dir, "components")? {
        if !dir.join("components").join(&name).is_dir() {
            continue;
        }
        let at = format!("components/{name}");
        let file = format!("{at}/component.toml");
        let one = components::parse(&name, &text(dir, &file)?).map_err(|e| format!("{FOLDER}/{file}: {e}"))?;
        is_new("component", &name, components::shipped().iter().map(|one| one.name.as_str()))?;
        if one.draw.is_none() {
            is_there(dir, &format!("{at}/{name}.js"))?;
            is_there(dir, &format!("{at}/{name}.css"))?;
        }
        own.components.push(one);
    }

    if dir.join("effects.toml").exists() {
        own.effects = effects::parse(&text(dir, "effects.toml")?).map_err(|e| format!("{FOLDER}/effects.toml: {e}"))?;
    }
    let shipped = effects::shipped();
    for effect in &own.effects {
        is_new("effect", &effect.name, shipped.iter().map(|one| one.name.as_str()))?;
        let file = format!("effects/{}.js", effect.name);
        if effect.pictures.is_empty() {
            is_there(dir, &file).map_err(|e| format!("{e}. Write it, or give the effect `pictures`"))?;
        } else if dir.join(&file).exists() {
            return Err(format!(
                "{FOLDER}/effects.toml: {:?} has `pictures`, and {FOLDER}/{file} too. Keep one of them",
                effect.name
            ));
        }
    }
    for file in names(dir, "effects")? {
        let is_listed = |name: &str| own.effects.iter().any(|effect| effect.name == name);
        if file.strip_suffix(".js").is_some_and(|name| !is_listed(name)) {
            return Err(format!("{FOLDER}/effects/{file} has no entry in {FOLDER}/effects.toml"));
        }
    }
    effects::fits_a_vote(&[shipped, own.effects.clone()].concat())
        .map_err(|e| format!("{FOLDER}/effects.toml: {e}"))?;

    let shipped = themes::shipped();
    for file in names(dir, "themes")? {
        let Some(name) = file.strip_suffix(".css") else { continue };
        is_new("theme", name, shipped.iter().map(Theme::name))?;
        own.themes.push(name.to_string().try_into().map_err(|e| format!("{FOLDER}/themes/{file}: {e}"))?);
    }
    if shipped.len() + own.themes.len() > themes::MOST {
        return Err(format!("{FOLDER}/themes: chat can vote on at most {} themes, with those of Pulse", themes::MOST));
    }
    Ok(own)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EFFECT: &str = "[[effect]]\nname = 'snow'\nenglish = 'snow'\nspanish = 'nieve'\n\
                          seconds = 9\nrest_seconds = 0\nby = ['host']\n";

    /// What is read from a folder with these files.
    fn with(test: &str, files: &[(&str, &str)]) -> Result<Own, String> {
        let dir = std::env::temp_dir().join(format!("pulse-own-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for (name, text) in files {
            fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
            fs::write(dir.join(name), text).unwrap();
        }
        let own = read(&dir);
        fs::remove_dir_all(&dir).unwrap();
        own
    }

    #[test]
    fn a_folder_adds_components_effects_and_themes() {
        let own = with(
            "all",
            &[
                ("components/clock/component.toml", "shows = ['message']"),
                ("components/clock/clock.js", ""),
                ("components/clock/clock.css", ""),
                ("effects.toml", EFFECT),
                ("effects/snow.js", ""),
                ("themes/night.css", ""),
                ("themes/notes.txt", ""),
            ],
        );
        let own = own.unwrap();
        assert_eq!(own.components[0].name, "clock");
        assert_eq!((own.effects[0].name.as_str(), own.themes[0].name()), ("snow", "night"));
        assert_eq!(with("empty", &[]).unwrap(), Own::default());
    }

    #[test]
    fn a_component_with_a_draw_needs_no_other_file() {
        let drawn = "draw = { shows = 'boss', as = 'text', text = '{name}' }";
        assert!(with("drawn", &[("components/boss/component.toml", drawn)]).unwrap().components[0].shows("boss"));
    }

    #[test]
    fn an_effect_made_of_pictures_needs_no_file() {
        let hearts = format!("{EFFECT}pictures = ['a.png']\nmoves = 'falls'\n");
        assert_eq!(with("pictures", &[("effects.toml", &hearts)]).unwrap().effects[0].pictures, ["a.png"]);
        let why = with("both", &[("effects.toml", &hearts), ("effects/snow.js", "")]).unwrap_err();
        assert!(why.contains("Keep one"), "{why}");
    }

    #[test]
    fn a_folder_that_cannot_work_says_which_file() {
        let clock = ("components/clock/component.toml", "shows = []");
        let many: Vec<String> = ('a'..='f').map(|c| format!("themes/{c}.css")).collect();
        let many: Vec<(&str, &str)> = many.iter().map(|name| (name.as_str(), "")).collect();
        for (n, (files, says)) in [
            (vec![clock], "my-world/components/clock/clock.js is not there"),
            (vec![("components/clock/component.toml", "show = 1")], "my-world/components/clock/component.toml: "),
            (vec![("components/clock/clock.js", "")], "cannot read my-world/components/clock/component.toml"),
            (vec![("components/chat/component.toml", "shows = []")], "component \"chat\", and one of that name"),
            (vec![("effects.toml", EFFECT)], "my-world/effects/snow.js is not there"),
            (vec![("effects/snow.js", "")], "no entry in my-world/effects.toml"),
            (vec![("themes/plain.css", "")], "theme \"plain\", and one of that name"),
            (vec![("themes/My Theme.css", "")], "my-world/themes/My Theme.css: "),
            (many, "at most 9 themes"),
        ]
        .into_iter()
        .enumerate()
        {
            let why = with(&format!("wrong-{n}"), &files).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
    }
}
