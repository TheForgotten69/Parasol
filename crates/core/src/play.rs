//! What is done around a game's run: the screen, the mods left aside, and what goes back after.

use crate::base::error::{Error, Result};
use crate::base::screen::{self, Screen};
use crate::base::{files, process};
use crate::games::{Game, Kind};
use crate::install::folder::Folder;
use crate::parasol::Parasol;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

const ASIDE: &str = ".parasol-aside";
/// A store may first fetch saves or an update.
const START: Duration = Duration::from_secs(15 * 60);
const LOOK: Duration = Duration::from_secs(2);

/// What to put back once a game ended, kept in a file since Parasol may be closed before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Pending {
    executable: PathBuf,
    screens: Vec<Screen>,
    aside: Vec<PathBuf>,
    /// The game's own files put where some of those were, and their checksums.
    originals: Vec<(PathBuf, String)>,
    asked: Option<SystemTime>,
}

impl Pending {
    fn is_empty(&self) -> bool {
        self.screens.is_empty() && self.aside.is_empty()
    }

    fn may_start(&self) -> bool {
        let since = self.asked.and_then(|asked| asked.elapsed().ok());
        since.is_some_and(|since| since < START)
    }
}

static WRITING: Mutex<()> = Mutex::new(());

fn at(data: &Path) -> PathBuf {
    data.join("pending.json")
}

fn change<T>(data: &Path, change: impl FnOnce(&mut BTreeMap<String, Pending>) -> T) -> Result<T> {
    let _one = WRITING.lock();
    let mut all = files::read_json(&at(data))?.unwrap_or_default();
    let out = change(&mut all);
    all.retain(|_, one| !one.is_empty());
    files::write_json(&at(data), &all)?;
    Ok(out)
}

fn beside(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(ASIDE);
    name.into()
}

/// Puts back what was changed for a game. A file that cannot be is kept in mind, and told.
fn put_back(data: &Path, id: &str) -> Result<()> {
    // All within the one change: what is written stays as it was until everything is back.
    let (names, screens) = change(data, |all| {
        let one = all.remove(id).unwrap_or_default();
        let mut left = Pending {
            executable: one.executable,
            ..Pending::default()
        };
        for path in one.aside {
            let away = beside(&path);
            let original = one.originals.iter().find(|(at, _)| *at == path);
            let is_original = original
                .is_some_and(|(_, sum)| files::sha256_of(&path).is_ok_and(|now| now == *sum));
            let is_free = is_original || !path.exists();
            // Another installed meanwhile stays, and so does the one aside.
            if away.is_file() && (!is_free || std::fs::rename(&away, &path).is_err()) {
                left.originals.extend(original.cloned());
                left.aside.push(path);
            }
        }
        let screens = screen::set(&one.screens);
        if screens.is_err() {
            left.screens = one.screens;
        }
        let names = left.aside.iter().map(|path| path.display().to_string());
        let names: Vec<String> = names.collect();
        all.insert(id.to_string(), left);
        (names, screens)
    })?;
    screens?;
    match names.is_empty() {
        true => Ok(()),
        false => Err(Error::refused(format!(
            "Could not restore these mod files: {}",
            names.join(", ")
        ))),
    }
}

/// Waits for the game to start and to end, then puts everything back.
fn watch(data: PathBuf, id: String, one: Pending) {
    std::thread::spawn(move || {
        let executable = &one.executable;
        while !process::running(executable) && one.may_start() {
            std::thread::sleep(LOOK);
        }
        let mut gone = 0;
        // A launcher of the game's own may end just before the game starts.
        while gone < 3 {
            std::thread::sleep(LOOK);
            gone = if process::running(executable) {
                0
            } else {
                gone + 1
            };
        }
        // Told again when Parasol next starts, as nobody waits for it here.
        let _ = put_back(&data, &id);
    });
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Running {
    #[default]
    No,
    Yes,
    /// Stopped where it was.
    Suspended,
}

impl Parasol {
    /// Puts back what a game that ended while Parasol was closed had changed.
    pub fn recover(&self) -> Vec<String> {
        let data = &self.dirs.data;
        let all: BTreeMap<String, Pending> = files::read_json(&at(data))
            .ok()
            .flatten()
            .unwrap_or_default();
        let mut problems = Vec::new();
        for (id, one) in all {
            match process::running(&one.executable) || one.may_start() {
                true => watch(data.clone(), id, one),
                false => problems.extend(put_back(data, &id).err().map(|e| e.to_string())),
            }
        }
        problems
    }

    pub fn is_aside(&self, game: &Game) -> bool {
        let all: Option<BTreeMap<String, Pending>> =
            files::read_json(&at(&self.dirs.data)).ok().flatten();
        all.is_some_and(|all| all.get(&game.id).is_some_and(|one| !one.aside.is_empty()))
    }

    /// Starts a game, with the screen as it is to be while it runs. Its mods are left out when
    /// `is_safe`, and come back when it ends.
    pub fn play(&self, game: &Game, is_safe: bool) -> Result<()> {
        let data = &self.dirs.data;
        let executable = game.executable.clone();
        if self.is_aside(game) && !executable.as_deref().is_some_and(process::running) {
            put_back(data, &game.id)?;
        }
        let mut one = Pending {
            executable: executable.clone().unwrap_or_default(),
            asked: Some(SystemTime::now()),
            ..Pending::default()
        };
        let mut originals = Vec::new();
        if is_safe {
            Self::check_closed(game)?;
            if self.uses_native(game) {
                return Err(not_beside_it());
            }
            for (path, original) in mod_files(game)? {
                if let Some(original) = original.map(|at| files::read(&at)).transpose()? {
                    one.originals.push((path.clone(), files::sha256(&original)));
                    originals.push((path.clone(), original));
                }
                one.aside.push(path);
            }
        }
        let wanted = self.screens_for(game);
        if executable.is_some() {
            one.screens = wanted.iter().map(|(now, _)| now.clone()).collect();
        }
        // Written before anything moves, so what was cut short is known.
        if !one.is_empty() {
            change(data, |all| all.insert(game.id.clone(), one.clone()))?;
        }
        let started = (|| {
            for path in &one.aside {
                std::fs::rename(path, beside(path)).map_err(|e| Error::file(path, e))?;
            }
            // The game may not start without a file of its own that a mod stands in for.
            for (path, original) in &originals {
                files::write(path, original)?;
            }
            if executable.is_some() {
                let then: Vec<Screen> = wanted.into_iter().map(|(_, then)| then).collect();
                screen::set(&then)?;
            }
            self.start(game)
        })();
        if let Err(problem) = started {
            put_back(data, &game.id)?;
            return Err(problem);
        }
        if !one.is_empty() {
            watch(data.clone(), game.id.clone(), one);
        }
        Ok(())
    }

    /// The main screen as it is and as it is to be; nothing when it is to stay.
    fn screens_for(&self, game: &Game) -> Vec<(Screen, Screen)> {
        let options = self.options();
        let hdr = options.screen_hdr && self.hdr(game) == Some(true);
        if !hdr && options.resolution.is_none() {
            return Vec::new();
        }
        let main = screen::all().into_iter().find(|screen| screen.is_main);
        let of = |now: Screen| {
            let mode = options.resolution.clone();
            let then = Screen {
                hdr: now.hdr.map(|on| on || hdr),
                mode: mode
                    .filter(|mode| now.modes.contains(mode))
                    .unwrap_or_else(|| now.mode.clone()),
                ..now.clone()
            };
            (then != now).then_some((now, then))
        };
        main.and_then(of).into_iter().collect()
    }

    pub fn state_of(&self, game: &Game) -> Running {
        match programs_of(game).as_slice() {
            [] => Running::No,
            ids if ids.iter().all(|id| process::is_stopped(*id)) => Running::Suspended,
            _ => Running::Yes,
        }
    }

    pub fn suspend(&self, game: &Game, on: bool) -> Result<()> {
        match programs_of(game) {
            ids if ids.is_empty() => Err(Error::refused("The game is not running")),
            ids => process::stop(&ids, on),
        }
    }
}

/// What runs a game now. An emulator's program runs all of its games.
fn programs_of(game: &Game) -> Vec<u32> {
    let mut ids = game
        .executable
        .as_deref()
        .map(process::of)
        .unwrap_or_default();
    if let Some(file) = game.rom.as_ref().and_then(|rom| rom.file.to_str()) {
        ids.retain(|id| process::command_has(*id, file));
    }
    ids
}

fn not_beside_it() -> Error {
    Error::refused(
        "Only Windows games store mod files alongside the game. Turn off native ReShade instead",
    )
}

/// The files of what is installed that a game or ReShade loads by itself, each with the copy of
/// the game's own that was there.
fn mod_files(game: &Game) -> Result<BTreeMap<PathBuf, Option<PathBuf>>> {
    if game.kind != Kind::Windows {
        return Err(not_beside_it());
    }
    let root = game
        .folder()
        .ok_or_else(|| Error::refused("First choose the program this game starts"))?;
    let folder = Folder::of_game(root);
    let loaded = [".dll", ".asi", ".addon", ".addon32", ".addon64"];
    let mut out = BTreeMap::new();
    let installed = folder.installed()?;
    let originals = folder.originals()?;
    for component in installed.keys() {
        for name in folder.files_of(component)? {
            let low = name.to_ascii_lowercase();
            if loaded.iter().any(|ending| low.ends_with(ending)) {
                let path = files::resolve(root, &name)?;
                if path.is_file() {
                    out.insert(path, originals.get(&name).cloned());
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::Launcher;
    use crate::install::{Component, Package, Payload, Rule};
    use crate::parasol::tests::{game, put_reshade, setup};

    #[test]
    fn mods_left_aside_come_back() {
        let (_home, parasol, root) = setup();
        let game = game(
            &root,
            Kind::Windows,
            Launcher::Own(vec!["/bin/true".into()]),
        );
        put_reshade(&root);
        let mods = mod_files(&game).unwrap();
        assert!(mods.contains_key(&root.join("dxgi.dll")), "{mods:?}");
        parasol.play(&game, true).unwrap();
        assert!(!root.join("dxgi.dll").exists() && parasol.is_aside(&game));
        // It may still be about to start.
        assert!(parasol.recover().is_empty() && parasol.is_aside(&game));
        put_back(&parasol.dirs.data, &game.id).unwrap();
        assert!(root.join("dxgi.dll").is_file() && !parasol.is_aside(&game));
    }

    #[test]
    fn a_file_installed_meanwhile_is_not_written_over() {
        let (_home, parasol, root) = setup();
        let game = game(
            &root,
            Kind::Windows,
            Launcher::Own(vec!["/bin/true".into()]),
        );
        put_reshade(&root);
        parasol.play(&game, true).unwrap();
        std::fs::write(root.join("dxgi.dll"), "theirs").unwrap();
        let back = || put_back(&parasol.dirs.data, &game.id);
        assert!(back().is_err());
        assert_eq!(std::fs::read(root.join("dxgi.dll")).unwrap(), b"theirs");
        std::fs::remove_file(root.join("dxgi.dll")).unwrap();
        back().unwrap();
        assert_eq!(std::fs::read(root.join("dxgi.dll")).unwrap(), b"x");
    }

    #[test]
    fn the_games_own_file_is_there_while_its_mods_are_aside() {
        let (_home, parasol, root) = setup();
        let game = game(
            &root,
            Kind::Windows,
            Launcher::Own(vec!["/bin/true".into()]),
        );
        let at = root.join("dxgi.dll");
        std::fs::write(&at, "game's").unwrap();
        let package = Package {
            version: "1".into(),
            files: vec![Payload::new("dxgi.dll", "x", Rule::Owned)],
        };
        Folder::of_game(&root)
            .install(&Component::ReShade, &package, true, None)
            .unwrap();
        parasol.play(&game, true).unwrap();
        assert_eq!(std::fs::read(&at).unwrap(), b"game's");
        put_back(&parasol.dirs.data, &game.id).unwrap();
        assert_eq!(std::fs::read(&at).unwrap(), b"x");
        assert!(!beside(&at).exists() && !parasol.is_aside(&game));
    }

    #[test]
    fn nothing_is_left_aside_when_the_game_does_not_start() {
        let (_home, parasol, root) = setup();
        let game = game(&root, Kind::Windows, Launcher::Own(vec!["/no/such".into()]));
        put_reshade(&root);
        assert!(parasol.play(&game, true).is_err());
        assert!(root.join("dxgi.dll").is_file() && !parasol.is_aside(&game));
    }
}
