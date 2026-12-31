//! ReShade presets: the settings of a set of effects, in a file beside `ReShade.ini`.

use super::shaders::{Setup, Store};
use crate::base::error::{Error, Result};
use crate::base::{files, ini};
use crate::sources::packs::Pack;
use std::collections::BTreeSet;
use std::path::Path;

const KEY: (&str, &str) = ("GENERAL", "PresetPath");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preset {
    pub file: String,
    pub is_chosen: bool,
    /// Effects it switches on that are in no pack chosen for the game.
    pub missing: Vec<String>,
    /// Packs known to have some of those.
    pub packs: Vec<String>,
}

/// `Techniques=Name@File.fx,…` stands above the first section.
fn effects(text: &str) -> Option<BTreeSet<String>> {
    let line = text
        .trim_start_matches('\u{feff}')
        .lines()
        .take_while(|line| !line.trim_start().starts_with('['))
        .find_map(|line| line.trim().strip_prefix("Techniques="))?;
    let techniques = line.split(',').filter_map(|one| one.split_once('@'));
    Some(techniques.map(|(_, file)| file.trim().into()).collect())
}

fn read(path: &Path) -> Option<BTreeSet<String>> {
    const MOST: u64 = 4 << 20;
    if std::fs::metadata(path).ok()?.len() > MOST {
        return None;
    }
    effects(&String::from_utf8_lossy(&std::fs::read(path).ok()?))
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The file name of the preset a game uses, whether it is there or not.
pub fn chosen(setup: &Setup) -> String {
    let path = ini::get(&setup.ini(), KEY.0, KEY.1).unwrap_or_default();
    file_name(&path).to_string()
}

/// The presets in a folder, each with the effects it switches on.
fn found(setup: &Setup) -> impl Iterator<Item = (String, BTreeSet<String>)> {
    let entries = std::fs::read_dir(setup.folder()).into_iter().flatten();
    entries.flatten().filter_map(|entry| {
        let file = entry.file_name().into_string().ok()?;
        let is_preset = file.to_ascii_lowercase().ends_with(".ini")
            && !file.eq_ignore_ascii_case("ReShade.ini");
        let effects = is_preset.then(|| read(&entry.path())).flatten()?;
        Some((file, effects))
    })
}

pub fn all(setup: &Setup, store: &Store, packs: &[Pack]) -> Vec<Preset> {
    let chosen = chosen(setup);
    let on = setup.packs();
    let mut out: Vec<Preset> = found(setup)
        .map(|(file, effects)| {
            let missing: Vec<String> = effects
                .into_iter()
                .filter(|fx| !setup.has_own_effect(fx))
                .filter(|fx| !on.iter().any(|id| store.has_effect(id, fx)))
                .collect();
            let has = |pack: &Pack, fx: &String| {
                let known = pack.effects.iter().any(|e| e.eq_ignore_ascii_case(fx));
                known || store.has_effect(&pack.id, fx)
            };
            let mut wanted: Vec<String> = Vec::new();
            for fx in &missing {
                let known = packs.iter().find(|p| wanted.contains(&p.id) && has(p, fx));
                let pack = known.or_else(|| packs.iter().find(|pack| has(pack, fx)));
                if let Some(pack) = pack.filter(|p| !wanted.contains(&p.id)) {
                    wanted.push(pack.id.clone());
                }
            }
            Preset {
                is_chosen: chosen.eq_ignore_ascii_case(&file),
                file,
                missing,
                packs: wanted,
            }
        })
        .collect();
    out.sort_by_cached_key(|p| p.file.to_lowercase());
    out
}

/// Copies a preset in and chooses it.
pub fn add(setup: &Setup, path: &Path) -> Result<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if read(path).is_none() || name.eq_ignore_ascii_case("ReShade.ini") {
        return Err(Error::refused(format!("{name} is not a ReShade preset")));
    }
    let to = files::resolve(setup.folder(), &name)?;
    let contents = files::read(path)?;
    match std::fs::read(&to) {
        Ok(now) if now == contents => {}
        Ok(_) => {
            return Err(Error::refused(format!(
                "This game already has another preset called {name}. Rename yours first"
            )));
        }
        Err(_) => files::write(&to, &contents)?,
    }
    choose(setup, &name)
}

pub fn choose(setup: &Setup, file: &str) -> Result<()> {
    let at = files::resolve(setup.folder(), file)?;
    if !at.is_file() {
        return Err(Error::refused(format!("{file} no longer exists")));
    }
    // ReShade reads either slash, and `./` for the folder with its settings.
    let path = format!("./{file}");
    setup.write(&ini::set(&setup.ini(), KEY.0, KEY.1, Some(&path)))
}

/// Copies the presets of a game's one ReShade to its other, and has it use the same, `chosen`.
/// One with no effect on is left. Of two with one name the later changed is used, and an older
/// one there is kept under another, unless nothing was ever set in it.
pub fn carry(from: &Setup, chosen: &str, to: &Setup) -> Result<()> {
    for (file, effects) in found(from) {
        if effects.is_empty() {
            continue;
        }
        let mine = from.folder().join(&file);
        let at = files::resolve(to.folder(), &file)?;
        let contents = files::read(&mine)?;
        if at.is_file() {
            let changed = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
            let is_used = read(&at).is_some_and(|effects| !effects.is_empty());
            let theirs = files::read(&at)?;
            if theirs == contents || is_used && changed(&at) > changed(&mine) {
                continue;
            }
            // ReShade writes one with no sections by itself.
            let is_bare = read(&at).is_some_and(|effects| effects.is_empty())
                && !theirs
                    .split(|b| *b == b'\n')
                    .any(|line| line.starts_with(b"["));
            if !is_bare {
                let beside = kept_as(&at);
                std::fs::rename(&at, &beside).map_err(|e| Error::file(&at, e))?;
            }
        }
        files::write(&at, &contents)?;
    }
    let is_there = |(file, effects): &(String, BTreeSet<String>)| {
        file.eq_ignore_ascii_case(chosen) && !effects.is_empty()
    };
    match found(to).find(is_there) {
        Some((file, _)) => choose(to, &file),
        None => Ok(()),
    }
}

/// `Nice.ini` as `Nice (1).ini`, or the next number that is free.
fn kept_as(at: &Path) -> std::path::PathBuf {
    let stem = at.file_stem().unwrap_or_default().to_string_lossy();
    let mut names = (1_u32..).map(|nth| at.with_file_name(format!("{stem} ({nth}).ini")));
    names
        .find(|path| !path.exists())
        .unwrap_or_else(|| at.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::dirs::Dirs;
    use crate::games::Sandbox;

    #[test]
    fn a_preset_that_is_carried_over_another_loses_none() {
        let home = tempfile::tempdir().unwrap();
        let folders = ["from", "to"].map(|name| home.path().join(name));
        let [from, to] = folders.each_ref().map(|at| {
            std::fs::create_dir(at).unwrap();
            Setup::windows(at)
        });
        let put = |at: &Path, name: &str, text: &str| std::fs::write(at.join(name), text).unwrap();
        // Older than the one carried, or equally old.
        put(&folders[1], "Off.ini", "Techniques=\n[SMAA.fx]\nx=2\n");
        put(&folders[1], "Bare.ini", "Techniques=\n");
        for name in ["Off.ini", "Bare.ini"] {
            put(&folders[0], name, "Techniques=A@SMAA.fx\n");
        }
        carry(&from, "Off.ini", &to).unwrap();
        let read = |name: &str| std::fs::read_to_string(folders[1].join(name)).ok();
        assert!(read("Off.ini").unwrap().contains("SMAA"));
        assert!(read("Off (1).ini").unwrap().contains("x=2"));
        assert_eq!(read("Bare.ini"), read("Off.ini"));
        assert_eq!(read("Bare (1).ini"), None);
    }

    #[test]
    fn a_preset_is_added_and_says_what_it_lacks() {
        let home = tempfile::tempdir().unwrap();
        let store = Store::of(&Sandbox::None, &Dirs::under(home.path()));
        let game = home.path().join("game");
        std::fs::create_dir(&game).unwrap();
        let setup = Setup::windows(&game);
        let theirs = home.path().join("Nice.ini");
        let text = "Techniques=A@SMAA.fx,B@Gone.fx,C@SMAA.fx\n\n[SMAA.fx]\nx=1\n";
        std::fs::write(&theirs, text).unwrap();
        std::fs::write(game.join("game.ini"), "[a]\nTechniques=x@y\n").unwrap();
        add(&setup, &theirs).unwrap();
        add(&setup, &theirs).unwrap();
        let packs = [Pack {
            id: "SweetFX".into(),
            effects: vec!["SMAA.fx".into()],
            ..Pack::default()
        }];
        let found = all(&setup, &store, &packs);
        assert_eq!(found.len(), 1);
        assert!(found[0].is_chosen);
        assert_eq!(found[0].missing, ["Gone.fx", "SMAA.fx"]);
        assert_eq!(found[0].packs, ["SweetFX"]);
        files::write(&game.join("reshade-shaders/Shaders/x/SMAA.fx"), b"").unwrap();
        assert_eq!(all(&setup, &store, &packs)[0].missing, ["Gone.fx"]);

        std::fs::write(&theirs, "Techniques=\n").unwrap();
        assert!(add(&setup, &theirs).is_err());
        std::fs::write(&theirs, "nothing").unwrap();
        assert!(add(&setup, &theirs).is_err());
    }
}
