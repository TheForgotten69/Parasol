//! RecompLauncher: PC ports made from console games' own code, native or run through Proton.

use super::art::Art;
use super::others::Other;
use super::{Found, Game, Kind, Launcher, Played, Sandbox, emulators};
use crate::base::dirs::Dirs;
use crate::base::error::{Error, Result};
use crate::base::files;
use crate::install::launch::{self, COMMAND};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const FLATPAK: &str = "com.recomplauncher.RecompLauncher";
const TWO_WEEKS: Duration = Duration::from_secs(14 * 24 * 60 * 60);

pub fn library(dirs: &Dirs, sandbox: &Sandbox) -> PathBuf {
    let data = sandbox.user_data(dirs).join("com.recomplauncher.app");
    data.join("library.json")
}

pub fn games(dirs: &Dirs) -> Vec<(Found, Art)> {
    let program = emulators::launcher(dirs, "RecompLauncher", "recomplauncher");
    [Sandbox::None, Sandbox::Flatpak(FLATPAK.into())]
        .iter()
        .flat_map(|sandbox| read(&library(dirs, sandbox), sandbox, program.as_deref()))
        .collect()
}

fn read(library: &Path, sandbox: &Sandbox, program: Option<&Path>) -> Vec<(Found, Art)> {
    let all: Value = files::read_json(library).ok().flatten().unwrap_or_default();
    let games = all["installed"].as_object().into_iter().flatten();
    games
        .filter_map(|(id, game)| {
            let path = |key: &str| Some(PathBuf::from(game[key].as_str()?));
            let root = path("path").filter(|at| at.is_dir())?;
            let executable = path("exe").map(|exe| root.join(exe));
            let is_exe = |at: &PathBuf| {
                at.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
            };
            let is_windows = game["proton"] == true || executable.as_ref().is_some_and(is_exe);
            // One folder for all its Windows games: Proton's, or Wine's when it has no Proton.
            let proton = library.with_file_name("proton");
            let prefix = match proton.join("pfx").is_dir() {
                true => proton,
                false => proton.join("wine"),
            };
            let start: Vec<String> = match (sandbox, program) {
                (Sandbox::Flatpak(flatpak), _) => ["flatpak", "run", flatpak, "--play", id]
                    .map(String::from)
                    .into(),
                (_, Some(program)) => {
                    vec![program.display().to_string(), "--play".into(), id.clone()]
                }
                // The window asks before it starts one this way.
                _ => vec!["xdg-open".into(), format!("recomplauncher://launch/{id}")],
            };
            let found = Found {
                id: format!("recomp:{id}"),
                name: game["name"].as_str().unwrap_or(id).into(),
                launcher: Launcher::Other {
                    by: Other::Recomp,
                    start,
                },
                sandbox: sandbox.clone(),
                root,
                executable: executable.filter(|at| at.is_file()),
                kind: Some(match is_windows {
                    true => Kind::Windows,
                    false => Kind::Native,
                }),
                prefix: is_windows.then_some(prefix),
                played: played(game),
                rom: None,
            };
            let picture = |key: &str| path(key).filter(|at| at.is_file());
            let art = Art {
                cover: picture("cover_file"),
                hero: picture("hero_file"),
                icon: None,
            };
            Some((found, art))
        })
        .collect()
}

fn played(game: &Value) -> Played {
    let at = |seconds: u64| SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds));
    let since = SystemTime::now() - TWO_WEEKS;
    // Each is when it started, and for how many seconds.
    let sessions = game["sessions"].as_array().into_iter().flatten();
    let lately = sessions
        .filter_map(|one| Some((at(one[0].as_u64()?)?, one[1].as_u64()?)))
        .filter(|(start, _)| *start >= since);
    let last = game["last_played"].as_u64().filter(|last| *last > 0);
    Played {
        last: last.and_then(at),
        minutes: game["played_secs"].as_u64().unwrap_or(0) / 60,
        lately: lately.map(|(_, seconds)| seconds).sum::<u64>() / 60,
    }
}

/// It reads its options as Steam does, but for the quotes: only double ones, and nothing escapes
/// one. This is its own `split_args`.
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut word, mut is_quoted, mut is_word) = (String::new(), false, false);
    for c in text.chars() {
        match c {
            '"' => (is_quoted, is_word) = (!is_quoted, true),
            c if c.is_whitespace() && !is_quoted => {
                if std::mem::take(&mut is_word) {
                    out.push(std::mem::take(&mut word));
                }
            }
            c => {
                word.push(c);
                is_word = true;
            }
        }
    }
    if is_word {
        out.push(word);
    }
    out
}

fn line_of(text: &str) -> String {
    let mut words = words(text);
    // Without the command, all of it is the game's arguments.
    if !words.is_empty() && !words.iter().any(|word| word == COMMAND) {
        words.insert(0, COMMAND.into());
    }
    launch::join(&words)
}

/// The line as RecompLauncher reads one.
pub fn text_of(line: &str) -> Result<String> {
    let mut words = launch::split(line)?;
    if words.first().is_some_and(|word| word == COMMAND) {
        words.remove(0);
    }
    if words.iter().any(|word| word.contains('"')) {
        return Err(Error::refused(
            "RecompLauncher cannot read launch options that contain a quotation mark",
        ));
    }
    let written = |word: String| match word.is_empty() || word.contains(char::is_whitespace) {
        true => format!("\"{word}\""),
        false => word,
    };
    let words: Vec<String> = words.into_iter().map(written).collect();
    Ok(words.join(" "))
}

fn gone() -> Error {
    Error::refused("RecompLauncher no longer has this game")
}

fn id_of(game: &Game) -> &str {
    game.id.strip_prefix("recomp:").unwrap_or_default()
}

pub fn launch_options(library: &Path, game: &Game) -> Result<String> {
    let all: Value = files::read_json(library)?.unwrap_or_default();
    let game = all["installed"].get(id_of(game)).ok_or_else(gone)?;
    Ok(line_of(game["args"].as_str().unwrap_or_default()))
}

pub fn set_launch_options(library: &Path, game: &Game, line: &str) -> Result<()> {
    let text = text_of(line)?;
    files::change_json(library, |all| {
        let game = all["installed"].get_mut(id_of(game));
        let game = game.and_then(Value::as_object_mut).ok_or_else(gone)?;
        game.insert("args".into(), text.into());
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::super::others::tests::game;
    use super::super::steam::tests::put;
    use super::*;
    use serde_json::json;

    #[test]
    fn installed_games_are_read() {
        let home = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(home.path());
        let at = |name: &str| home.path().join(name);
        put(at("Recomp/One/one"), "");
        put(at("Recomp/Two/bin/Two.exe"), "");
        let data = at(".local/share/com.recomplauncher.app");
        std::fs::create_dir_all(data.join("proton/pfx")).unwrap();
        put(data.join("covers/one.png"), "");
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        let now = now.unwrap().as_secs();
        let all = json!({"format": 3, "installed": {
            "one": {"id": "one", "name": "One: Recompiled", "path": at("Recomp/One"), "exe": "one",
                "played_secs": 7200, "last_played": now,
                "sessions": [[1000, 3600], [now - 60, 600]],
                "cover_file": data.join("covers/one.png")},
            "two": {"id": "two", "name": "Two", "path": at("Recomp/Two"), "exe": "bin/Two.exe",
                "proton": true},
            "gone": {"id": "gone", "name": "Gone", "path": at("Recomp/Gone")}}});
        put(data.join("library.json"), &all.to_string());
        let program = at("RecompLauncher.AppImage");
        let library = library(&dirs, &Sandbox::None);
        let found = read(&library, &Sandbox::None, Some(&program));
        assert_eq!(found.len(), 2);
        let (one, art) = &found[0];
        assert_eq!(
            (one.id.as_str(), one.kind),
            ("recomp:one", Some(Kind::Native))
        );
        assert_eq!((one.played.minutes, one.played.lately), (120, 10));
        assert_eq!(art.cover, Some(data.join("covers/one.png")));
        let start = vec![program.display().to_string(), "--play".into(), "one".into()];
        let by = Other::Recomp;
        assert_eq!(one.launcher, Launcher::Other { by, start });
        let (two, _) = &found[1];
        assert_eq!(two.kind, Some(Kind::Windows));
        assert_eq!(two.executable, Some(at("Recomp/Two/bin/Two.exe")));
        assert_eq!(two.prefix, Some(data.join("proton")));
    }

    #[test]
    fn its_quotes_are_read_and_written() {
        for (text, line) in [
            ("", ""),
            ("--res=1080", "%command% --res=1080"),
            ("A=1 gamemoderun %command%", "A=1 gamemoderun %command%"),
            (
                "--iso \"/my games/a's.iso\" \"\"",
                r"%command% --iso '/my games/a'\''s.iso' ''",
            ),
            (
                "WINEDLLOVERRIDES=dxgi=n,b;d3d9=n %command%",
                "WINEDLLOVERRIDES='dxgi=n,b;d3d9=n' %command%",
            ),
        ] {
            assert_eq!(line_of(text), line);
            assert_eq!(text_of(line).unwrap(), text);
        }
        assert!(text_of("A='\"' %command%").is_err());
    }

    #[test]
    fn options_are_changed_and_the_rest_kept() {
        let home = tempfile::tempdir().unwrap();
        let library = home.path().join("library.json");
        let all =
            json!({"installed": {"one": {"name": "One", "args": "-w"}}, "settings": {"a": 1}});
        put(library.clone(), &all.to_string());
        let one = game("recomp:one");
        assert_eq!(launch_options(&library, &one).unwrap(), "%command% -w");
        let line = "RESHADE_ENABLE=1 %command% -w";
        set_launch_options(&library, &one, line).unwrap();
        assert_eq!(launch_options(&library, &one).unwrap(), line);
        let read = || files::read_json::<Value>(&library).unwrap().unwrap();
        assert_eq!(read()["settings"]["a"], 1);
        set_launch_options(&library, &one, "%command% -w").unwrap();
        assert_eq!(read(), all);
        assert!(home.path().join("library.json.parasol-backup").is_file());
        assert!(set_launch_options(&library, &game("recomp:two"), line).is_err());
    }
}
