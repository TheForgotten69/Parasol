//! Files put in a folder that has others: a game's, or `~/.local`. What was there is backed up,
//! and a change that is cut short is undone before the next one. After TwoToneEddy's
//! `Installation` (GPL-3.0, github.com/TwoToneEddy/RHI).

use super::{Component, Package, Payload, Rule};
use crate::base::error::{Error, Result};
use crate::base::files::{self, Held};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Record {
    path: String,
    sha256: String,
    component: Component,
    /// The game's own file, by its name in `backups`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    backup: Option<String>,
    #[serde(default)]
    seed: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct State {
    components: BTreeMap<Component, String>,
    files: Vec<Record>,
    /// The DLL name ReShade is loaded by, also while OptiScaler has that name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    proxy: Option<String>,
}

/// What puts everything back: the state before, and a copy of each file about to change.
#[derive(Debug, Serialize, Deserialize)]
struct Journal {
    state: State,
    files: Vec<(String, Option<String>)>,
}

pub struct Folder {
    root: PathBuf,
    records: PathBuf,
}

impl Folder {
    /// A game's, with its records beside its files, so they move with the game.
    pub fn of_game(root: &Path) -> Self {
        Self::with_records(root, &root.join(".parasol"))
    }

    pub fn with_records(root: &Path, records: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            records: records.to_path_buf(),
        }
    }

    fn state_at(&self) -> PathBuf {
        self.records.join("installed.json")
    }

    fn journal_at(&self) -> PathBuf {
        self.records.join("journal.json")
    }

    fn undo(&self) -> PathBuf {
        self.records.join("undo")
    }

    fn backup(&self, name: &str) -> Result<PathBuf> {
        Ok(self.records.join("backups").join(files::plain(name)?))
    }

    fn state(&self) -> Result<State> {
        Ok(files::read_json(&self.state_at())?.unwrap_or_default())
    }

    /// What is installed, after undoing what was cut short.
    pub fn installed(&self) -> Result<BTreeMap<Component, String>> {
        if self.journal_at().is_file() {
            self.hold()?;
        }
        Ok(self.state()?.components)
    }

    pub fn proxy(&self) -> Result<Option<String>> {
        Ok(self.state()?.proxy)
    }

    /// All that is installed, in their full paths.
    pub fn paths(&self) -> Result<Vec<PathBuf>> {
        let files = self.state()?.files;
        let paths = files.iter().map(|f| files::resolve(&self.root, &f.path));
        paths.collect()
    }

    /// Where a component's files are.
    pub fn files_of(&self, component: &Component) -> Result<Vec<String>> {
        let files = self.state()?.files;
        let own = files.into_iter().filter(|f| f.component == *component);
        Ok(own.map(|f| f.path).collect())
    }

    /// The game's own files that others stand in for, each with its copy.
    pub fn originals(&self) -> Result<BTreeMap<String, PathBuf>> {
        let files = self.state()?.files.into_iter();
        files
            .filter_map(|file| Some((file.path, file.backup?)))
            .map(|(path, name)| Ok((path, self.backup(&name)?)))
            .collect()
    }

    /// Whether every file of a component is there as it was written.
    pub fn is_whole(&self, component: &Component) -> Result<bool> {
        for file in self
            .state()?
            .files
            .iter()
            .filter(|f| f.component == *component)
        {
            let now = std::fs::read(files::resolve(&self.root, &file.path)?);
            if !now.is_ok_and(|now| file.seed || files::sha256(&now) == file.sha256) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn hold(&self) -> Result<Held> {
        let held = Held::now(&self.records.join("lock"))?
            .ok_or_else(|| Error::refused("Another change to this game is in progress"))?;
        self.recover()?;
        Ok(held)
    }

    fn recover(&self) -> Result<()> {
        if let Some(journal) = files::read_json::<Journal>(&self.journal_at())? {
            for (path, copy) in &journal.files {
                let path = files::resolve(&self.root, path)?;
                match copy {
                    Some(copy) => {
                        let copy = self.undo().join(files::plain(copy)?);
                        files::write(&path, &files::read(&copy)?)?;
                    }
                    None => files::remove(&path)?,
                }
            }
            files::write_json(&self.state_at(), &journal.state)?;
            files::remove(&self.journal_at())?;
        }
        let _ = std::fs::remove_dir_all(self.undo());
        Ok(())
    }

    /// `change` is done whole or not at all. `paths` are all it may touch.
    fn change(
        &self,
        state: State,
        paths: impl IntoIterator<Item = String>,
        change: impl FnOnce(&mut State) -> Result<()>,
    ) -> Result<()> {
        let mut copies = Vec::new();
        let paths: BTreeSet<String> = paths.into_iter().collect();
        for (nth, path) in paths.into_iter().enumerate() {
            let at = files::resolve(&self.root, &path)?;
            let copy = at.is_file().then(|| nth.to_string());
            if let Some(copy) = &copy {
                files::write(&self.undo().join(copy), &files::read(&at)?)?;
            }
            copies.push((path, copy));
        }
        let journal = Journal {
            state: state.clone(),
            files: copies,
        };
        files::write_json(&self.journal_at(), &journal)?;
        let mut state = state;
        let done = change(&mut state).and_then(|()| files::write_json(&self.state_at(), &state));
        match done {
            Ok(()) => {
                files::remove(&self.journal_at())?;
                let _ = std::fs::remove_dir_all(self.undo());
                self.tidy(&journal);
                Ok(())
            }
            Err(problem) => {
                self.recover()?;
                Err(problem)
            }
        }
    }

    /// Folders left empty.
    fn tidy(&self, journal: &Journal) {
        for (path, _) in &journal.files {
            let Ok(path) = files::resolve(&self.root, path) else {
                continue;
            };
            let folders = path.ancestors().skip(1).take_while(|f| *f != self.root);
            for folder in folders {
                // Fails on a folder that still holds something, which is what stops it.
                if std::fs::remove_dir(folder).is_err() {
                    break;
                }
            }
        }
    }

    /// The records go once nothing is installed, and the lock after them: let go first, another
    /// Parasol could take it and lose the records it had begun.
    fn release(&self, held: Held) {
        if self.state().is_ok_and(|state| state.components.is_empty()) {
            let _ = std::fs::remove_dir_all(&self.records);
        }
        drop(held);
    }

    pub fn install(
        &self,
        component: &Component,
        package: &Package,
        replace: bool,
        proxy: Option<&str>,
    ) -> Result<()> {
        let _held = self.hold()?;
        let state = self.state()?;
        let mut places = BTreeSet::new();
        let (mut planned, mut occupied) = (Vec::new(), Vec::new());
        for file in &package.files {
            let at = files::resolve(&self.root, &file.path)?;
            if at.starts_with(&self.records) || at.is_dir() || !places.insert(at.clone()) {
                return Err(Error::format(format!("{} cannot be installed", file.path)));
            }
            let own = state
                .files
                .iter()
                .find(|f| files::resolve(&self.root, &f.path).is_ok_and(|p| p == at));
            if let Some(own) = own.filter(|own| own.component != *component) {
                return Err(Error::refused(format!(
                    "{} belongs to {}. Remove that component first",
                    file.path,
                    own.component.name()
                )));
            }
            if at.is_file() {
                let keep = match file.rule {
                    Rule::Seed => true,
                    Rule::KeepExisting => own.is_none(),
                    Rule::Owned | Rule::Swapped => false,
                };
                if keep {
                    continue;
                }
                let ours = match own {
                    Some(own) => files::sha256(&files::read(&at)?) == own.sha256,
                    None => false,
                };
                if !ours && !replace && file.rule != Rule::Swapped {
                    occupied.push(at.clone());
                }
            }
            planned.push((file, at));
        }
        if !occupied.is_empty() {
            return Err(Error::Occupied(occupied));
        }
        let gone: Vec<Record> = state
            .files
            .iter()
            .filter(|f| f.component == *component)
            .filter(|f| files::resolve(&self.root, &f.path).is_ok_and(|at| !places.contains(&at)))
            .cloned()
            .collect();
        self.check_removable(&gone)?;
        let relative = |at: &Path| {
            let inside = at.strip_prefix(&self.root).unwrap_or(at);
            inside.to_string_lossy().replace('\\', "/")
        };
        let paths = planned
            .iter()
            .map(|(_, at)| relative(at))
            .chain(gone.iter().map(|f| f.path.clone()))
            .collect::<Vec<_>>();
        self.change(state, paths, |state| {
            for file in &gone {
                self.put_back(file)?;
                state.files.retain(|f| f.path != file.path);
            }
            for (file, at) in &planned {
                self.put(state, component, file, at, relative(at))?;
            }
            state
                .components
                .insert(component.clone(), package.version.clone());
            if let Some(proxy) = proxy {
                state.proxy = Some(proxy.to_string());
            }
            Ok(())
        })
    }

    fn put(
        &self,
        state: &mut State,
        component: &Component,
        file: &Payload,
        at: &Path,
        path: String,
    ) -> Result<()> {
        let sha256 = files::sha256(&file.contents);
        let known = state.files.iter().position(|f| f.path == path);
        let ours = known.and_then(|nth| state.files.get(nth));
        let now = at.is_file().then(|| files::read(at)).transpose()?;
        let now = now.map(|now| (files::sha256(&now), now));
        // An update of the game writes a newer file over ours, and the copy kept is an old one.
        let backup = match now.filter(|(sum, _)| ours.is_none_or(|own| own.sha256 != *sum)) {
            Some((name, original)) => {
                files::write(&self.backup(&name)?, &original)?;
                Some(name)
            }
            None => None,
        };
        files::write(at, &file.contents)?;
        match known.and_then(|nth| state.files.get_mut(nth)) {
            Some(own) => {
                own.sha256 = sha256;
                own.backup = backup.or(own.backup.take());
            }
            None => state.files.push(Record {
                path,
                sha256,
                component: component.clone(),
                backup,
                seed: matches!(file.rule, Rule::Seed | Rule::Swapped),
            }),
        }
        Ok(())
    }

    /// A file of the game's own that is newer than its copy stays, so only others are refused.
    fn check_removable(&self, records: &[Record]) -> Result<()> {
        for file in records.iter().filter(|f| !f.seed && f.backup.is_none()) {
            let at = files::resolve(&self.root, &file.path)?;
            let changed = std::fs::read(&at).is_ok_and(|now| files::sha256(&now) != file.sha256);
            if changed {
                return Err(Error::refused(format!(
                    "Something other than Parasol changed {}. Move the file somewhere else first",
                    at.display()
                )));
            }
        }
        Ok(())
    }

    fn put_back(&self, file: &Record) -> Result<()> {
        let at = files::resolve(&self.root, &file.path)?;
        let edited = (file.seed || file.backup.is_some())
            && std::fs::read(&at).is_ok_and(|now| files::sha256(&now) != file.sha256);
        match &file.backup {
            _ if edited => Ok(()),
            Some(backup) => files::write(&at, &files::read(&self.backup(backup)?)?),
            None => files::remove(&at),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Refuses, as `remove` would, a component whose files something else has changed.
    pub fn check(&self, component: &Component) -> Result<()> {
        let files = self.state()?.files;
        let own: Vec<_> = files
            .into_iter()
            .filter(|f| f.component == *component)
            .collect();
        self.check_removable(&own)
    }

    /// Settings that were edited stay.
    pub fn remove(&self, component: &Component) -> Result<()> {
        let held = self.hold()?;
        let state = self.state()?;
        let own: Vec<Record> = state
            .files
            .iter()
            .filter(|f| f.component == *component)
            .cloned()
            .collect();
        self.check_removable(&own)?;
        let paths: Vec<String> = own.iter().map(|f| f.path.clone()).collect();
        self.change(state, paths, |state| {
            for file in &own {
                self.put_back(file)?;
            }
            state.files.retain(|f| f.component != *component);
            state.components.remove(component);
            if *component == Component::ReShade {
                state.proxy = None;
            }
            Ok(())
        })?;
        self.release(held);
        Ok(())
    }

    /// Gives one of a component's files another name.
    pub fn rename(&self, component: &Component, from: &str, to: &str) -> Result<()> {
        let _held = self.hold()?;
        let state = self.state()?;
        let (old, new) = (
            files::resolve(&self.root, from)?,
            files::resolve(&self.root, to)?,
        );
        let nth = state
            .files
            .iter()
            .position(|f| {
                f.component == *component
                    && files::resolve(&self.root, &f.path).is_ok_and(|at| at == old)
            })
            .ok_or_else(|| {
                Error::refused(format!("{from} does not belong to {}", component.name()))
            })?;
        if state.files[nth].backup.is_some() {
            return Err(Error::refused(format!(
                "{from} replaces an original game file, so it cannot be moved aside"
            )));
        }
        if new.exists() {
            return Err(Error::Occupied(vec![new]));
        }
        self.change(state, [from.to_string(), to.to_string()], |state| {
            files::write(&new, &files::read(&old)?)?;
            files::remove(&old)?;
            state.files[nth].path = to.to_string();
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(files: &[(&str, &str, Rule)]) -> Package {
        Package {
            version: "1".into(),
            files: files
                .iter()
                .map(|(path, contents, rule)| Payload::new(*path, *contents, *rule))
                .collect(),
        }
    }

    fn text(dir: &tempfile::TempDir, name: &str) -> Option<String> {
        std::fs::read_to_string(dir.path().join(name)).ok()
    }

    fn names(dir: &tempfile::TempDir) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn removing_leaves_the_folder_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("DXGI.dll"), "game's").unwrap();
        std::fs::write(dir.path().join("compiler.dll"), "game's").unwrap();
        let folder = Folder::of_game(dir.path());
        let files = package(&[
            ("dxgi.dll", "ours", Rule::Owned),
            ("compiler.dll", "ours", Rule::KeepExisting),
            ("shaders/a.fx", "ours", Rule::Seed),
            ("shaders/b.fx", "ours", Rule::Seed),
        ]);
        let refused = folder.install(&Component::ReShade, &files, false, None);
        assert!(matches!(refused, Err(Error::Occupied(files)) if files.len() == 1));
        assert_eq!(text(&dir, "DXGI.dll").as_deref(), Some("game's"));

        folder
            .install(&Component::ReShade, &files, true, Some("dxgi.dll"))
            .unwrap();
        assert_eq!(text(&dir, "DXGI.dll").as_deref(), Some("ours"));
        assert_eq!(text(&dir, "compiler.dll").as_deref(), Some("game's"));
        assert_eq!(folder.proxy().unwrap().as_deref(), Some("dxgi.dll"));
        assert!(folder.is_whole(&Component::ReShade).unwrap());

        std::fs::write(dir.path().join("shaders/b.fx"), "edited").unwrap();
        folder.remove(&Component::ReShade).unwrap();
        assert_eq!(text(&dir, "DXGI.dll").as_deref(), Some("game's"));
        assert_eq!(text(&dir, "shaders/a.fx"), None);
        assert_eq!(text(&dir, "shaders/b.fx").as_deref(), Some("edited"));
        assert_eq!(names(&dir), ["DXGI.dll", "compiler.dll", "shaders"]);
    }

    #[test]
    fn an_update_keeps_settings_and_drops_what_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::of_game(dir.path());
        let first = package(&[
            ("a.dll", "1", Rule::Owned),
            ("old/b.dll", "1", Rule::Owned),
            ("a.ini", "1", Rule::Seed),
        ]);
        folder
            .install(&Component::OptiScaler, &first, false, None)
            .unwrap();
        std::fs::write(dir.path().join("a.ini"), "edited").unwrap();
        let mut second = package(&[("a.dll", "2", Rule::Owned), ("a.ini", "2", Rule::Seed)]);
        second.version = "2".into();
        folder
            .install(&Component::OptiScaler, &second, false, None)
            .unwrap();
        assert_eq!(text(&dir, "a.dll").as_deref(), Some("2"));
        assert_eq!(text(&dir, "a.ini").as_deref(), Some("edited"));
        assert_eq!(names(&dir), [".parasol", "a.dll", "a.ini"]);
        assert_eq!(folder.installed().unwrap()[&Component::OptiScaler], "2");
    }

    #[test]
    fn a_change_that_fails_is_undone() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.dll"), "game's").unwrap();
        // A folder cannot be made where this file is, so the second write fails.
        std::fs::write(dir.path().join("sub"), "a file").unwrap();
        let folder = Folder::of_game(dir.path());
        let files = package(&[
            ("a.dll", "ours", Rule::Owned),
            ("new.dll", "ours", Rule::Owned),
            ("sub/b.dll", "ours", Rule::Owned),
        ]);
        assert!(
            folder
                .install(&Component::ReShade, &files, true, None)
                .is_err()
        );
        assert_eq!(text(&dir, "a.dll").as_deref(), Some("game's"));
        assert_eq!(text(&dir, "new.dll"), None);
        assert!(folder.installed().unwrap().is_empty());
    }

    #[test]
    fn a_change_cut_short_is_undone_at_the_next_look() {
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::of_game(dir.path());
        std::fs::write(dir.path().join("a.dll"), "half written").unwrap();
        std::fs::write(dir.path().join("b.dll"), "new").unwrap();
        files::write(&folder.undo().join("0"), b"game's").unwrap();
        let journal = Journal {
            state: State::default(),
            files: vec![("a.dll".into(), Some("0".into())), ("b.dll".into(), None)],
        };
        files::write_json(&folder.journal_at(), &journal).unwrap();
        assert!(folder.installed().unwrap().is_empty());
        assert_eq!(text(&dir, "a.dll").as_deref(), Some("game's"));
        assert_eq!(text(&dir, "b.dll"), None);
        assert!(!folder.journal_at().exists());
    }

    #[test]
    fn a_file_changed_by_others_is_not_removed() {
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::of_game(dir.path());
        let files = package(&[("a.dll", "ours", Rule::Owned)]);
        folder
            .install(&Component::ReShade, &files, false, None)
            .unwrap();
        std::fs::write(dir.path().join("a.dll"), "theirs").unwrap();
        assert!(!folder.is_whole(&Component::ReShade).unwrap());
        assert!(folder.remove(&Component::ReShade).is_err());
        assert_eq!(text(&dir, "a.dll").as_deref(), Some("theirs"));
        let again = folder.install(&Component::ReShade, &files, false, None);
        assert!(matches!(again, Err(Error::Occupied(_))));
        folder
            .install(&Component::ReShade, &files, true, None)
            .unwrap();
        folder.remove(&Component::ReShade).unwrap();
        assert_eq!(text(&dir, "a.dll").as_deref(), Some("theirs"));
    }

    #[test]
    fn a_file_the_game_updated_is_not_put_back_to_its_old_copy() {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("a.dll");
        std::fs::write(&at, "game's 1").unwrap();
        let folder = Folder::of_game(dir.path());
        let files = package(&[("a.dll", "ours", Rule::Owned)]);
        let install = || {
            folder
                .install(&Component::ReShade, &files, true, None)
                .unwrap();
        };
        install();
        std::fs::write(&at, "game's 2").unwrap();
        folder.remove(&Component::ReShade).unwrap();
        assert_eq!(text(&dir, "a.dll").as_deref(), Some("game's 2"));

        install();
        std::fs::write(&at, "game's 3").unwrap();
        install();
        assert_eq!(text(&dir, "a.dll").as_deref(), Some("ours"));
        folder.remove(&Component::ReShade).unwrap();
        assert_eq!(text(&dir, "a.dll").as_deref(), Some("game's 3"));
    }

    #[test]
    fn a_copy_named_with_a_path_is_refused() {
        let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let secret = out.path().join("secret");
        std::fs::write(&secret, "secret").unwrap();
        let folder = Folder::of_game(dir.path());
        let copy = secret.to_string_lossy().into_owned();
        let journal = Journal {
            state: State::default(),
            files: vec![("a.dll".into(), Some(copy))],
        };
        files::write_json(&folder.journal_at(), &journal).unwrap();
        assert!(folder.installed().is_err());
        assert_eq!(text(&dir, "a.dll"), None);
    }

    #[test]
    fn components_do_not_take_each_others_files() {
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::of_game(dir.path());
        let files = package(&[("dxgi.dll", "one", Rule::Owned)]);
        folder
            .install(&Component::ReShade, &files, false, None)
            .unwrap();
        assert!(
            folder
                .install(&Component::OptiScaler, &files, true, None)
                .is_err()
        );
        folder
            .rename(&Component::ReShade, "dxgi.dll", "ReShade64.dll")
            .unwrap();
        folder
            .install(&Component::OptiScaler, &files, false, None)
            .unwrap();
        assert_eq!(
            folder.files_of(&Component::ReShade).unwrap(),
            ["ReShade64.dll"]
        );
    }
}
