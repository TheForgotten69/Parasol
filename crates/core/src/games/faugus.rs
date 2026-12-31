//! Faugus Launcher: Windows games through umu, and native ones.

use super::art::Art;
use super::others::Other;
use super::proton::Runner;
use super::{Found, Game, Kind, Launcher, Played, Sandbox, emulators};
use crate::base::dirs::Dirs;
use crate::base::error::{Error, Result};
use crate::base::files;
use crate::install::launch::{self, COMMAND};
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const FLATPAK: &str = "io.github.Faugus.faugus-launcher";
const PROGRAM: &str = "faugus-launcher";

pub fn list(dirs: &Dirs, sandbox: &Sandbox) -> PathBuf {
    let data = sandbox.user_data(dirs).join("faugus-launcher");
    data.join("games.json")
}

pub fn games(dirs: &Dirs) -> Vec<(Found, Art)> {
    let program = emulators::launcher(dirs, PROGRAM, PROGRAM);
    let program = program.unwrap_or_else(|| PROGRAM.into());
    [Sandbox::None, Sandbox::Flatpak(FLATPAK.into())]
        .iter()
        .flat_map(|sandbox| read(&list(dirs, sandbox), sandbox, &program, &dirs.home))
        .collect()
}

fn read(list: &Path, sandbox: &Sandbox, program: &Path, home: &Path) -> Vec<(Found, Art)> {
    let all: Value = files::read_json(list).ok().flatten().unwrap_or_default();
    let games = all.as_array().into_iter().flatten();
    games
        .filter_map(|game| {
            let text = |key: &str| game[key].as_str().filter(|text| !text.is_empty());
            let path = |key: &str| {
                let written = text(key)?;
                Some(match written.strip_prefix("~/") {
                    Some(inside) => home.join(inside),
                    None => written.into(),
                })
            };
            let id = text("gameid")?;
            let kind = match text("runner") {
                // Its path is Steam's number, and Steam tells of the game itself.
                Some("Steam") => return None,
                Some("Linux-Native") => Kind::Native,
                _ => Kind::Windows,
            };
            let executable: PathBuf = path("path").filter(|at: &PathBuf| at.is_file())?;
            let start: Vec<String> = match sandbox {
                Sandbox::Flatpak(flatpak) => ["flatpak", "run", flatpak, "--game", id]
                    .map(String::from)
                    .into(),
                _ => vec![program.display().to_string(), "--game".into(), id.into()],
            };
            let found = Found {
                id: format!("faugus:{id}"),
                name: text("title").unwrap_or(id).into(),
                launcher: Launcher::Other {
                    by: Other::Faugus,
                    start,
                },
                sandbox: sandbox.clone(),
                root: executable.parent()?.to_path_buf(),
                executable: Some(executable),
                kind: Some(kind),
                prefix: path("prefix").filter(|_| kind == Kind::Windows),
                played: Played {
                    last: text("last_played").and_then(at),
                    minutes: (game["playtime"].as_f64().unwrap_or(0.) / 60.) as u64,
                    lately: 0,
                },
                rom: None,
            };
            let picture = |folder: &str| {
                let at = list.with_file_name(folder).join(format!("{id}.png"));
                Some(at).filter(|at| at.is_file())
            };
            let art = Art {
                cover: picture("covers"),
                hero: picture("banners"),
                icon: None,
            };
            Some((found, art))
        })
        .collect()
}

/// Python writes the time here, without its zone.
fn at(written: &str) -> Option<SystemTime> {
    let time: DateTime = written.parse().ok()?;
    let time = TimeZone::system().to_timestamp(time).ok()?;
    let seconds = u64::try_from(time.as_second()).ok()?;
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
}

fn entry<'a>(all: &'a mut Value, game: &Game) -> Result<&'a mut Value> {
    let id = game.id.strip_prefix("faugus:").unwrap_or_default();
    let mut games = all.as_array_mut().into_iter().flatten();
    games
        .find(|one| one["gameid"] == id)
        .ok_or_else(|| Error::refused("Faugus no longer has this game"))
}

/// What it runs a game with. The one of all games is in its `config.ini`.
pub fn runner(dirs: &Dirs, game: &Game) -> Option<Runner> {
    let mut all: Value = files::read_json(&list(dirs, &game.sandbox)).ok()??;
    let named = entry(&mut all, game).ok()?["runner"].as_str()?.to_string();
    let named = match named.as_str() {
        "Default" => {
            let config = game.sandbox.user_config(dirs);
            let set = std::fs::read_to_string(config.join("faugus-launcher/config.ini")).ok()?;
            let mut set = set.lines().filter_map(|line| line.split_once('='));
            let (_, value) = set.find(|(name, _)| name.trim() == "default-runner")?;
            value.trim().trim_matches('"').to_string()
        }
        _ => named,
    };
    Some(match named.as_str() {
        // umu takes its own then.
        "" => Runner::Name("UMU-Proton".into()),
        "Proton-CachyOS (System)" => {
            Runner::Folder("/usr/share/steam/compatibilitytools.d/proton-cachyos-slr".into())
        }
        name if name.starts_with('/') => Runner::Folder(name.into()),
        name => Runner::Name(name.into()),
    })
}

/// It puts its own list, one to a line, before what starts the game, and reads all of it as a shell
/// would.
pub fn launch_options(list: &Path, game: &Game) -> Result<String> {
    let mut all: Value = files::read_json(list)?.unwrap_or_default();
    let game = entry(&mut all, game)?;
    let words = |key: &str| {
        let text = game[key].as_str().unwrap_or_default();
        text.lines().map(str::trim).collect::<Vec<_>>().join(" ")
    };
    let (before, after) = (words("launch_arguments"), words("game_arguments"));
    if before.is_empty() && after.is_empty() {
        return Ok(String::new());
    }
    Ok(format!("{before} {COMMAND} {after}").trim().to_string())
}

pub fn set_launch_options(list: &Path, game: &Game, line: &str) -> Result<()> {
    let (mut before, programs) = launch::before(line)?;
    if !programs.is_empty() {
        before.push(programs.join(" "));
    }
    let after = launch::arguments(line).unwrap_or_default();
    files::change_json(list, |all| {
        let game = entry(all, game)?;
        game["launch_arguments"] = before.join("\n").into();
        game["game_arguments"] = after.into();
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
    fn games_are_read() {
        let home = tempfile::tempdir().unwrap();
        let at = |name: &str| home.path().join(name);
        put(at("Games/One/One.exe"), "");
        put(at("Games/Two/two"), "");
        put(at("data/covers/one.png"), "");
        let all = json!([
            {"gameid": "one", "title": "One", "path": at("Games/One/One.exe"),
                "prefix": "~/Faugus/one", "runner": "Proton-GE Latest", "playtime": 3700,
                "last_played": "2026-12-30T12:00:00.123456"},
            {"gameid": "two", "title": "Two", "path": "~/Games/Two/two", "runner": "Linux-Native",
                "playtime": 0, "last_played": ""},
            {"gameid": "steam", "title": "Steam's", "path": "1234", "runner": "Steam"},
            {"gameid": "gone", "title": "Gone", "path": "/none/gone.exe", "runner": ""}]);
        put(at("data/games.json"), &all.to_string());
        let sandbox = Sandbox::Flatpak(FLATPAK.into());
        let list = at("data/games.json");
        let found = read(&list, &sandbox, Path::new(PROGRAM), home.path());
        assert_eq!(found.len(), 2);
        let (one, art) = &found[0];
        assert_eq!(
            (one.id.as_str(), one.kind),
            ("faugus:one", Some(Kind::Windows))
        );
        assert_eq!(one.prefix, Some(at("Faugus/one")));
        assert_eq!(one.played.minutes, 61);
        assert!(one.played.last.is_some());
        assert_eq!(art.cover, Some(at("data/covers/one.png")));
        let start = ["flatpak", "run", FLATPAK, "--game", "one"].map(String::from);
        let (by, start) = (Other::Faugus, start.into());
        assert_eq!(one.launcher, Launcher::Other { by, start });
        let (two, _) = &found[1];
        assert_eq!((two.kind, two.played.last), (Some(Kind::Native), None));
        assert_eq!(two.root, at("Games/Two"));
    }

    #[test]
    fn options_are_changed_and_the_rest_kept() {
        let home = tempfile::tempdir().unwrap();
        let list = home.path().join("games.json");
        let all = json!([{"gameid": "other"}, {"gameid": "one", "title": "One",
            "launch_arguments": "A=1\ngamemoderun", "game_arguments": "-w", "mangohud": true}]);
        put(list.clone(), &all.to_string());
        let one = game("faugus:one");
        let was = "A=1 gamemoderun %command% -w";
        assert_eq!(launch_options(&list, &one).unwrap(), was);
        let line = "A=1 WINEDLLOVERRIDES='dxgi=n,b;d3d9=n' gamemoderun %command% -w";
        set_launch_options(&list, &one, line).unwrap();
        assert_eq!(launch_options(&list, &one).unwrap(), line);
        let read = || files::read_json::<Value>(&list).unwrap().unwrap();
        let written = "A=1\nWINEDLLOVERRIDES='dxgi=n,b;d3d9=n'\ngamemoderun";
        assert_eq!(read()[1]["launch_arguments"], written);
        set_launch_options(&list, &one, was).unwrap();
        assert_eq!(read(), all);
        assert_eq!(launch_options(&list, &game("faugus:other")).unwrap(), "");
        assert!(launch_options(&list, &game("faugus:none")).is_err());
    }
}
