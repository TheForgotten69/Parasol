//! The settings that reach into every game, and what keeps or tells the user's own setup.

use crate::base::error::{Error, Result};
use crate::base::{files, ini, version, web};
use crate::games::{Game, Kind};
use crate::install::folder::Folder;
use crate::install::{Component, optiscaler};
use crate::parasol::Parasol;
use crate::settings::{Options, ReShade, Settings};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MOST_BACKUPS: usize = 5;

/// All of the user's own choices, in one file. The token is not among them.
#[derive(Serialize, Deserialize)]
struct Backup {
    parasol: String,
    settings: Settings,
    sessions: Value,
    changes: Value,
}

fn read_backup(at: &Path) -> Result<Backup> {
    files::read_json(at)?.ok_or_else(|| Error::refused("There is no backup in this file"))
}

fn runs(settings: &Settings) -> BTreeSet<String> {
    let shown = |at: &PathBuf| at.display().to_string();
    let added = settings.added.iter().map(|one| shown(&one.executable));
    let mut out: BTreeSet<String> = added.collect();
    for choice in settings.games.values() {
        out.extend(choice.executable.iter().map(shown));
        out.extend(choice.arguments.iter().filter(|a| !a.is_empty()).cloned());
        // Another version is a number, or the path of an archive.
        let archives = choice.builds.values().filter(|build| build.contains('/'));
        out.extend(archives.cloned());
        for (name, value) in &choice.variables {
            out.extend(value.as_ref().map(|value| format!("{name}={value}")));
        }
    }
    out
}

/// `ReShade.ini` with what the user wants in every game.
fn with_reshade(text: &str, wanted: &ReShade, game: &Game, in_wine: bool) -> String {
    let mut out = text.to_string();
    let mut set = |section: &str, key: &str, value: Option<String>| {
        if let Some(value) = value {
            out = ini::set(&out, section, key, Some(&value));
        }
    };
    set(
        "INPUT",
        "KeyOverlay",
        wanted.overlay.map(|key| key.written()),
    );
    set(
        "INPUT",
        "KeyScreenshot",
        wanted.screenshot.map(|key| key.written()),
    );
    let tabs = wanted.tabs.map(|on| u8::from(on).to_string());
    set("OVERLAY", "VariableListUseTabs", tabs);
    let folder = wanted.folder.as_ref().map(|folder| {
        let folder = match wanted.folder_per_game {
            true => folder.join(file_name(&game.name)),
            false => folder.clone(),
        };
        let folder = folder.display().to_string();
        // Wine has all of the computer's files under Z:.
        match in_wine {
            true => format!("Z:{}", folder.replace('/', "\\")),
            false => folder,
        }
    });
    set("SCREENSHOT", "SavePath", folder);
    match wanted.peak {
        Some(peak) if in_wine => with_peak(&out, peak),
        _ => out,
    }
}

fn file_name(name: &str) -> String {
    let safe = |c: char| if "/\\:*?\"<>|".contains(c) { ' ' } else { c };
    let name: String = name.chars().map(safe).collect();
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// RenoDX's mods write this key in two spellings and read only their own, so a section that has
/// one keeps it, and one that has neither is given both.
fn with_peak(text: &str, peak: u32) -> String {
    const PRESET: &str = "[renodx-preset";
    const KEYS: [&str; 2] = ["toneMapPeakNits", "ToneMapPeakNits"];
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let is_preset = |line: &str| line.trim().to_ascii_lowercase().starts_with(PRESET);
    if !lines.iter().any(|line| is_preset(line)) {
        lines.push(format!("{PRESET}1]"));
    }
    let mut at = 0;
    while at < lines.len() {
        if !is_preset(&lines[at]) {
            at += 1;
            continue;
        }
        let next = lines[at + 1..]
            .iter()
            .position(|l| l.trim().starts_with('['));
        let last = next.map_or(lines.len(), |nth| at + 1 + nth);
        let mut found = false;
        for line in &mut lines[at + 1..last] {
            if let Some((key, _)) = line.split_once('=')
                && KEYS.contains(&key.trim())
            {
                *line = format!("{}={peak}", key.trim());
                found = true;
            }
        }
        if !found {
            let new = KEYS.map(|key| format!("{key}={peak}"));
            lines.splice(at + 1..at + 1, new);
        }
        at += 1;
    }
    lines.join(end) + end
}

impl Parasol {
    pub fn options(&self) -> Options {
        self.known().settings.options.clone()
    }

    pub fn keep_options(&self, options: Options) -> Result<()> {
        self.change(|settings| settings.options = options)
    }

    pub fn folders(&self) -> Vec<PathBuf> {
        self.known().settings.folders.clone()
    }

    pub fn keep_folders(&self, folders: Vec<PathBuf>) -> Result<()> {
        self.change(|settings| settings.folders = folders)
    }

    /// The games taken out for good: their ids and names.
    pub fn removed(&self) -> Vec<(String, String)> {
        let known = self.known();
        let removed = known.settings.removed.iter();
        removed
            .map(|(id, name)| (id.clone(), name.clone()))
            .collect()
    }

    /// Takes a game out of the list for good; its files stay.
    pub fn take_out(&self, game: &Game) -> Result<()> {
        if self.is_added(game) {
            return self.forget(game);
        }
        let (id, name) = (game.id.clone(), game.name.clone());
        self.change(|settings| {
            settings.removed.insert(id, name);
        })
    }

    pub fn put_back_in(&self, id: &str) -> Result<()> {
        self.change(|settings| {
            settings.removed.remove(id);
        })
    }

    /// Writes the user's ReShade settings in one game; nothing when they chose none.
    pub(crate) fn write_reshade(&self, game: &Game) -> Result<bool> {
        let wanted = self.options().reshade;
        if wanted == ReShade::default() {
            return Ok(false);
        }
        let Some(setup) = self.setup(game)? else {
            return Ok(false);
        };
        let before = setup.ini();
        let after = with_reshade(&before, &wanted, game, !self.uses_native(game));
        if after != before {
            setup.write(&after)?;
        }
        Ok(true)
    }

    /// Writes them in every game that has ReShade, and says in how many.
    pub fn write_reshade_everywhere(&self, games: &[Arc<Game>]) -> Result<usize> {
        let mut number = 0;
        for game in games.iter().filter(|game| self.is_modded(game)) {
            number += usize::from(self.write_reshade(game)?);
        }
        Ok(number)
    }

    pub(crate) fn write_optiscaler_key(&self, game: &Game) -> Result<bool> {
        let (Some(key), Some(root)) = (self.options().optiscaler_key, game.folder()) else {
            return Ok(false);
        };
        let has = Folder::of_game(root).installed()?;
        if !has.contains_key(&Component::OptiScaler) {
            return Ok(false);
        }
        let at = root.join(optiscaler::INI);
        let text = files::read_text(&at)?;
        let key = format!("{key:#04x}");
        files::write(
            &at,
            ini::set(&text, "Menu", "ShortcutKey", Some(&key)).as_bytes(),
        )?;
        Ok(true)
    }

    pub fn write_optiscaler_key_everywhere(&self, games: &[Arc<Game>]) -> Result<usize> {
        let mut number = 0;
        for game in games.iter().filter(|game| game.kind == Kind::Windows) {
            number += usize::from(self.write_optiscaler_key(game)?);
        }
        Ok(number)
    }

    /// Swaps a game's DLSS and Streamline files for the newest that fit, and says how many.
    pub fn newest_dlss(&self, game: &Game) -> Result<usize> {
        let found = self.status(game)?.dlss;
        let mut number = 0;
        for one in found {
            let newest = one.versions.first();
            let is_newer = |to: &str| {
                let now = one.version.as_deref();
                now.is_none_or(|now| version::is_newer(to, now))
            };
            if let Some(newest) = newest.filter(|newest| is_newer(&newest.version)) {
                self.swap_dlss(game, one.kind, &newest.version)?;
                number += 1;
            }
        }
        Ok(number)
    }

    pub fn newest_dlss_everywhere(&self, games: &[Arc<Game>]) -> Result<usize> {
        let mut number = 0;
        let mut failed = Vec::new();
        for game in games.iter().filter(|game| game.kind == Kind::Windows) {
            match self.newest_dlss(game) {
                Ok(swapped) => number += usize::from(swapped > 0),
                Err(problem) => failed.push(format!("{}: {problem}", game.name)),
            }
        }
        match failed.is_empty() {
            true => Ok(number),
            false => Err(Error::refused(failed.join(". "))),
        }
    }

    /// Adds a preset to each game that has ReShade, with the packs it needs.
    pub fn add_preset_everywhere(&self, games: &[Arc<Game>], path: &Path) -> Result<usize> {
        let mut number = 0;
        for game in games {
            if self.is_modded(game) && !self.follows(game) && self.setup(game)?.is_some() {
                self.add_preset(game, path)?;
                number += 1;
            }
        }
        Ok(number)
    }

    fn token_at(&self) -> PathBuf {
        self.dirs.config.join("github-token")
    }

    pub fn has_token(&self) -> bool {
        self.token_at().is_file()
    }

    /// Kept apart from the settings, in a file only the user can read; none forgets it.
    pub fn keep_token(&self, token: Option<&str>) -> Result<()> {
        let at = self.token_at();
        let token = token.map(str::trim).filter(|token| !token.is_empty());
        let is_plain = |t: &str| t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        match token {
            Some(token) if !is_plain(token) => {
                return Err(Error::refused("This is not a GitHub token"));
            }
            token => Self::keep_secret(&at, token)?,
        }
        web::set_token(token.map(String::from));
        Ok(())
    }

    pub(crate) fn read_token(&self) {
        web::set_token(std::fs::read_to_string(self.token_at()).ok());
    }

    fn backup(&self) -> Result<Value> {
        let read = |name: &str| -> Result<Value> {
            Ok(files::read_json(&self.dirs.data.join(name))?.unwrap_or_default())
        };
        let backup = Backup {
            parasol: crate::update::VERSION.into(),
            settings: self.known().settings.clone(),
            sessions: read("sessions.json")?,
            changes: read("changes.json")?,
        };
        serde_json::to_value(backup).map_err(|e| Error::format(e.to_string()))
    }

    /// Writes all of the user's choices in one file in `folder`, and gives its path.
    pub fn back_up(&self, folder: &Path) -> Result<PathBuf> {
        let now = jiff::ZonedDateTime::now();
        let name = now.strftime("Parasol backup %Y-%m-%d %H%M%S.json");
        let to = folder.join(name.to_string());
        files::write_json(&to, &self.backup()?)?;
        Ok(to)
    }

    /// One a day in the user's folder when something changed since the last, and the newest few of those kept.
    pub fn back_up_daily(&self) -> Result<Option<PathBuf>> {
        let Some(folder) = self.options().backups else {
            return Ok(None);
        };
        let mut kept = backups(&folder);
        if let Some(last) = kept.last()
            && let Ok(Some(last)) = files::read_json::<Value>(last)
            && last == self.backup()?
        {
            return Ok(None);
        }
        let today = jiff::ZonedDateTime::now().strftime("%Y-%m-%d").to_string();
        let is_today = |path: &PathBuf| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.contains(&today)
        };
        if kept.iter().any(is_today) {
            return Ok(None);
        }
        let new = self.back_up(&folder)?;
        kept.push(new.clone());
        let extra = kept.len().saturating_sub(MOST_BACKUPS);
        for old in kept.iter().take(extra) {
            files::remove(old)?;
        }
        Ok(Some(new))
    }

    /// What a backup would have games started with, and Parasol start or install, that is not so
    /// now: it may come from somebody else.
    pub fn runs_in(&self, backup: &Path) -> Result<Vec<String>> {
        let then = runs(&read_backup(backup)?.settings);
        let now = runs(&self.known().settings);
        Ok(then.difference(&now).cloned().collect())
    }

    /// Takes the choices in a backup for the user's; the ones until now are backed up beside
    /// Parasol's own data first.
    pub fn restore(&self, from: &Path) -> Result<()> {
        let backup = read_backup(from)?;
        self.back_up(&self.dirs.data)?;
        for (name, holds) in [
            ("sessions.json", &backup.sessions),
            ("changes.json", &backup.changes),
        ] {
            if holds.is_object() {
                files::write_json(&self.dirs.data.join(name), holds)?;
            }
        }
        self.change(|settings| *settings = backup.settings)
    }

    /// What was downloaded and can be again.
    pub fn clear_downloads(&self) -> Result<()> {
        for name in ["downloads", "answers", "pictures"] {
            let at = self.dirs.cache.join(name);
            match std::fs::remove_dir_all(&at) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(Error::file(&at, e));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// A game's setup in words, to ask for help with. It names no folder of the user's.
    pub fn report(&self, game: &Game) -> Result<String> {
        let status = self.status(game)?;
        let system = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
        let system = system
            .lines()
            .find_map(|line| line.strip_prefix("PRETTY_NAME="));
        let mut out = vec![
            format!("Parasol {}", crate::update::VERSION),
            format!("System: {}", system.unwrap_or("Linux").trim_matches('"')),
            format!(
                "Game: {} ({}, {})",
                game.name,
                game.source(),
                game.kind_name()
            ),
        ];
        let program = game.executable.as_deref().and_then(Path::file_name);
        out.extend(program.map(|name| format!("Program: {}", name.to_string_lossy())));
        out.extend(game.api.map(|api| format!("Graphics API: {}", api.name())));
        out.extend(game.arch.map(|arch| format!("Bitness: {arch:?}")));
        out.extend(self.build(game).0.map(|engine| format!("Engine: {engine}")));
        let version = |name: &str, version: &Option<String>| {
            version.as_ref().map(|version| format!("{name}: {version}"))
        };
        let parts = status.parts.iter();
        out.extend(parts.filter_map(|p| version(p.component.name(), &p.version)));
        out.extend(
            status
                .addons
                .iter()
                .filter_map(|a| version(&a.name, &a.version)),
        );
        out.extend(
            status
                .dlss
                .iter()
                .filter_map(|d| version(d.kind.name(), &d.version)),
        );
        let packs = status.packs.iter().filter(|p| p.is_on);
        let packs: Vec<_> = packs.map(|p| p.pack.name.as_str()).collect();
        if !packs.is_empty() {
            out.push(format!("Shader packs: {}", packs.join(", ")));
        }
        if let crate::parasol::Launch::Options { now, .. } = &status.launch {
            out.push(format!("Launch options: {now}"));
        }
        out.extend(
            status
                .warnings
                .iter()
                .map(|text| format!("Warning: {text}")),
        );
        let home = self.dirs.home.display().to_string();
        Ok(out.join("\n").replace(&home, "~"))
    }

    /// A game's own settings as they were at first: its name, kind, program, API, arguments,
    /// HDR and profile. What is installed stays.
    pub fn reset(&self, game: &Game) -> Result<()> {
        self.choose(game, |choice| {
            *choice = crate::settings::Choice {
                native_reshade: choice.native_reshade,
                added_dlls: std::mem::take(&mut choice.added_dlls),
                is_favourite: choice.is_favourite,
                is_hidden: choice.is_hidden,
                note: std::mem::take(&mut choice.note),
                cover: choice.cover.take(),
                banner: choice.banner.take(),
                ..Default::default()
            };
        })
    }

    /// Puts a starter for a game on the desktop, and gives its path.
    pub fn make_shortcut(&self, game: &Game) -> Result<PathBuf> {
        let told = std::process::Command::new("xdg-user-dir")
            .arg("DESKTOP")
            .output();
        let desktop = told
            .ok()
            .and_then(|told| String::from_utf8(told.stdout).ok());
        let desktop = desktop
            .map(|at| PathBuf::from(at.trim()))
            .filter(|at| at.is_dir());
        let desktop = desktop.ok_or_else(|| Error::refused("There is no desktop folder"))?;
        let command = self.starter(game)?;
        let quoted = |word: &String| {
            let word = word.replace('\\', "\\\\\\\\").replace('"', "\\\\\"");
            let word = word
                .replace('`', "\\\\`")
                .replace('$', "\\\\$")
                .replace('%', "%%");
            format!("\"{word}\"")
        };
        let command: Vec<_> = command.iter().map(quoted).collect();
        let icon = match game.steam_app() {
            Some(app) => format!("steam_icon_{app}"),
            None => "applications-games".into(),
        };
        let name = game.name.replace(['\n', '\r'], " ");
        let text = format!(
            "[Desktop Entry]\nType=Application\nName={name}\nExec={}\nIcon={icon}\nCategories=Game;\n",
            command.join(" ")
        );
        let to = desktop.join(format!("{}.desktop", file_name(&game.name)));
        files::write(&to, text.as_bytes())?;
        let runs = Permissions::from_mode(0o755);
        std::fs::set_permissions(&to, runs).map_err(|e| Error::file(&to, e))?;
        Ok(to)
    }
}

/// The backups in a folder, the oldest first: their names are their dates.
pub fn backups(folder: &Path) -> Vec<PathBuf> {
    let inside = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut out: Vec<PathBuf> = inside
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("Parasol backup ") && name.ends_with(".json")
        })
        .collect();
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::Launcher;
    use crate::parasol::tests::{game, put_reshade, setup};
    use crate::settings::Key;

    #[test]
    fn the_peak_is_written_in_the_spelling_a_mod_reads() {
        let one = "[GENERAL]\r\nA=1\r\n[renodx-preset1]\r\nToneMapPeakNits=1\r\nB=2\r\n[X]\r\n";
        let after = with_peak(one, 800);
        assert_eq!(after, one.replace("Nits=1", "Nits=800"));
        let none = with_peak("[GENERAL]\nA=1\n", 800);
        assert!(none.ends_with("[renodx-preset1]\ntoneMapPeakNits=800\nToneMapPeakNits=800\n"));
        assert_eq!(with_peak(&none, 800), none);
    }

    #[test]
    fn reshades_settings_reach_the_games_that_have_it() {
        let (_home, parasol, root) = setup();
        let game = Arc::new(game(&root, Kind::Windows, Launcher::Own(vec!["x".into()])));
        parasol
            .keep_options(Options {
                reshade: ReShade {
                    overlay: Some(Key {
                        code: 36,
                        ctrl: false,
                        shift: true,
                        alt: false,
                    }),
                    folder: Some("/shots".into()),
                    folder_per_game: true,
                    tabs: Some(false),
                    ..ReShade::default()
                },
                ..Options::default()
            })
            .unwrap();
        let games = [game];
        assert_eq!(parasol.write_reshade_everywhere(&games).unwrap(), 0);
        put_reshade(&root);
        assert_eq!(parasol.write_reshade_everywhere(&games).unwrap(), 1);
        let text = std::fs::read_to_string(root.join("ReShade.ini")).unwrap();
        assert_eq!(ini::get(&text, "INPUT", "KeyOverlay").unwrap(), "36,0,1,0");
        assert_eq!(
            ini::get(&text, "SCREENSHOT", "SavePath").unwrap(),
            "Z:\\shots\\Test"
        );
        assert_eq!(
            ini::get(&text, "OVERLAY", "VariableListUseTabs").unwrap(),
            "0"
        );
        assert_eq!(ini::get(&text, "INPUT", "KeyScreenshot"), None);
    }

    #[test]
    fn a_backup_brings_the_choices_back_and_holds_no_token() {
        let (home, parasol, root) = setup();
        let game = game(&root, Kind::Windows, Launcher::Own(vec!["x".into()]));
        parasol.choose(&game, |c| c.note = "mine".into()).unwrap();
        parasol.keep_token(Some("ghp_secret1")).unwrap();
        assert!(parasol.keep_token(Some("a b")).is_err());
        let to = home.path().join("backups");
        parasol
            .keep_options(Options {
                backups: Some(to.clone()),
                ..Options::default()
            })
            .unwrap();
        let made = parasol.back_up_daily().unwrap().unwrap();
        assert_eq!(parasol.back_up_daily().unwrap(), None);
        assert!(!std::fs::read_to_string(&made).unwrap().contains("secret1"));
        parasol.choose(&game, |c| c.note = "other".into()).unwrap();
        parasol.restore(&made).unwrap();
        assert_eq!(parasol.choice(&game.id).note, "mine");
        assert_eq!(backups(&parasol.dirs.data).len(), 1);
        parasol.keep_token(None).unwrap();
        assert!(!parasol.has_token());
    }

    #[test]
    fn a_game_taken_out_and_a_reset_one_keep_what_is_the_users() {
        let (_home, parasol, root) = setup();
        let game = game(&root, Kind::Windows, Launcher::Own(vec!["x".into()]));
        parasol
            .choose(&game, |c| {
                (c.note, c.is_favourite) = ("mine".into(), true);
                (c.name, c.arguments) = (Some("New".into()), Some("-x".into()));
            })
            .unwrap();
        parasol.reset(&game).unwrap();
        let choice = parasol.choice(&game.id);
        assert!(choice.name.is_none() && choice.arguments.is_none());
        assert!(choice.is_favourite && choice.note == "mine");
        parasol.take_out(&game).unwrap();
        assert_eq!(
            parasol.removed(),
            [("test".to_string(), "Test".to_string())]
        );
        parasol.put_back_in("test").unwrap();
        assert!(parasol.removed().is_empty());
    }
}
