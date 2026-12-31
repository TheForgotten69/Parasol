//! GOG's own installs: what its installers leave in a game's folder, native or for Windows, also
//! when Minigalaxy ran them. Heroic and Lutris tell of theirs themselves.

use super::{Found, Kind, Launcher, Played, Sandbox};
use crate::base::dirs::Dirs;
use crate::base::files;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// What GOG's Windows installer says of the game and each of its add-ons, one file for each.
fn told(root: &Path) -> Vec<Value> {
    let inside = std::fs::read_dir(root).into_iter().flatten().flatten();
    let mut files: Vec<PathBuf> = inside
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            name.starts_with("goggame-") && name.ends_with(".info")
        })
        .map(|entry| entry.path())
        .collect();
    files.sort_unstable();
    let read = |path: PathBuf| serde_json::from_slice(&std::fs::read(path).ok()?).ok();
    files.into_iter().filter_map(read).collect()
}

fn main_program(root: &Path, told: &[Value]) -> Option<PathBuf> {
    let tasks = told.iter().flat_map(|one| one["playTasks"].as_array());
    let main = tasks.flatten().filter(|task| task["isPrimary"] == true);
    main.filter_map(|task| files::resolve(root, task["path"].as_str()?).ok())
        .find(|path| path.is_file())
}

/// The program GOG starts the game with; none where GOG did not install it for Windows.
pub fn program(root: &Path) -> Option<PathBuf> {
    main_program(root, &told(root))
}

/// The game in a folder; none where GOG installed none.
pub fn read(root: &Path) -> Option<Found> {
    let found = |id: &str, name: &str| Found {
        id: format!("gog:{id}"),
        name: name.into(),
        launcher: Launcher::Own(Vec::new()),
        sandbox: Sandbox::None,
        root: root.to_path_buf(),
        executable: None,
        kind: None,
        prefix: None,
        played: Played::default(),
        rom: None,
    };
    let start = root.join("start.sh");
    // The game's name, its version, and more, one on each line.
    if let Ok(text) = std::fs::read_to_string(root.join("gameinfo"))
        && start.is_file()
    {
        let name = text.lines().map(str::trim).find(|line| !line.is_empty())?;
        return Some(Found {
            launcher: Launcher::Own(vec![start.to_string_lossy().into_owned()]),
            kind: Some(Kind::Native),
            ..found(&root.display().to_string(), name)
        });
    }
    let told = told(root);
    let game = told
        .iter()
        .find(|one| one["gameId"] == one["rootGameId"])
        .or(told.first())?;
    Some(Found {
        executable: main_program(root, &told),
        kind: Some(Kind::Windows),
        ..found(&root.display().to_string(), game["name"].as_str()?)
    })
}

pub fn games(dirs: &Dirs) -> Vec<Found> {
    let mut folders = vec![dirs.home.join("GOG Games")];
    let inside = ".var/app/io.github.sharkwouter.Minigalaxy/config";
    for config in [dirs.user_config.clone(), dirs.home.join(inside)] {
        let read: Option<Value> = files::read_json(&config.join("minigalaxy/config.json"))
            .ok()
            .flatten();
        let set = read.and_then(|read| Some(PathBuf::from(read["install_dir"].as_str()?)));
        folders.extend(set.filter(|at| at.is_absolute() && !folders.contains(at)));
    }
    let inside = folders
        .iter()
        .flat_map(|at| std::fs::read_dir(at).into_iter().flatten().flatten());
    let mut roots: Vec<PathBuf> = inside.map(|entry| entry.path()).collect();
    roots.sort_unstable();
    roots.iter().filter_map(|root| read(root)).collect()
}

#[cfg(test)]
mod tests {
    use super::super::steam::tests::put;
    use super::*;

    #[test]
    fn native_and_windows_installs_are_read() {
        let home = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(home.path());
        let native = home.path().join("GOG Games/Native");
        put(native.join("gameinfo"), "A Native Game\n1.2\n");
        put(native.join("start.sh"), "");
        put(home.path().join("GOG Games/Not a game/x"), "");
        let other = home.path().join("other");
        put(
            home.path().join(".config/minigalaxy/config.json"),
            &serde_json::json!({ "install_dir": &other }).to_string(),
        );
        let windows = other.join("win");
        put(windows.join("Bin/Game.exe"), "");
        put(
            windows.join("goggame-1.info"),
            r#"{"gameId": "1", "rootGameId": "2", "name": "Its add-on"}"#,
        );
        put(
            windows.join("goggame-2.info"),
            r#"{"gameId": "2", "rootGameId": "2", "name": "A Windows Game", "playTasks": [
                {"path": "setup.exe"}, {"isPrimary": true, "path": "bin\\game.exe"}]}"#,
        );
        let found = games(&dirs);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name, "A Native Game");
        assert_eq!(found[0].kind, Some(Kind::Native));
        let start = native.join("start.sh").display().to_string();
        assert_eq!(found[0].launcher, Launcher::Own(vec![start]));
        assert_eq!(found[1].name, "A Windows Game");
        assert_eq!(found[1].executable, Some(windows.join("Bin/Game.exe")));
        assert_eq!(program(&native), None);
    }
}
