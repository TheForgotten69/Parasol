use super::proton::Runner;
use super::{Found, Kind, Launcher, Played, Sandbox, gog};
use crate::base::dirs::Dirs;
use crate::base::error::{Error, Result};
use crate::base::{files, process};
use crate::install::launch;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const FLATPAK: &str = "com.heroicgameslauncher.hgl";

/// Heroic's own folder, as its sandbox has it.
pub fn config(dirs: &Dirs, sandbox: &Sandbox) -> PathBuf {
    match sandbox {
        Sandbox::Flatpak(id) => dirs.home.join(".var/app").join(id).join("config/heroic"),
        _ => dirs.user_config.join("heroic"),
    }
}

pub fn games(dirs: &Dirs) -> Vec<Found> {
    [Sandbox::None, Sandbox::Flatpak(FLATPAK.into())]
        .iter()
        .flat_map(|sandbox| read(&config(dirs, sandbox), sandbox))
        .collect()
}

/// Chromium links its lock to the computer's name and the number of the program that holds it.
pub fn running(config: &Path) -> bool {
    let holder = std::fs::read_link(config.join("SingletonLock")).ok();
    let holder = holder.and_then(|to| to.to_str()?.rsplit('-').next()?.parse().ok());
    process::named("heroic") || holder.is_some_and(|id: u32| process::command_has(id, "heroic"))
}

const VARIABLES: &str = "enviromentOptions";
const ARGUMENTS: &str = "launcherArgs";

fn of_game(config: &Path, app: &str) -> PathBuf {
    config.join("GamesConfig").join(format!("{app}.json"))
}

/// A game's list of variables stands in place of the one every game has.
fn variables(config: &Path, own: &Value) -> Vec<Value> {
    let every = || json(config.join("config.json"))["defaultSettings"][VARIABLES].clone();
    let list = match own[VARIABLES].is_array() {
        true => own[VARIABLES].clone(),
        false => every(),
    };
    list.as_array().cloned().unwrap_or_default()
}

fn pairs(list: &[Value]) -> Vec<(String, String)> {
    let pair = |one: &Value| Some((one["key"].as_str()?.into(), one["value"].as_str()?.into()));
    list.iter().filter_map(pair).collect()
}

/// What Heroic starts a game with, as a line of launch options.
pub fn launch_options(config: &Path, app: &str) -> String {
    let own = &json(of_game(config, app))[app];
    let arguments = text(own, ARGUMENTS).unwrap_or_default();
    launch::line_of(&pairs(&variables(config, own)), arguments)
}

/// What Heroic runs a game with; none of a game it was told nothing of.
pub fn runner(config: &Path, app: &str) -> Option<Runner> {
    let own = json(of_game(config, app))[app]["wineVersion"].clone();
    let every = || json(config.join("config.json"))["defaultSettings"]["wineVersion"].clone();
    let one = if own.is_object() { own } else { every() };
    if text(&one, "type") == Some("proton") {
        return Some(Runner::Folder(
            Path::new(text(&one, "bin")?).parent()?.into(),
        ));
    }
    Some(Runner::Wine(text(&one, "name")?.into()))
}

/// Heroic keeps a game's settings in memory, so it must not run. The file as it was is kept
/// beside it.
pub fn set_launch_options(config: &Path, app: &str, line: &str) -> Result<()> {
    if running(config) {
        return Err(Error::refused(
            "Close Heroic first. Otherwise, it will overwrite these settings with its own",
        ));
    }
    if launch_options(config, app) == line {
        return Ok(());
    }
    let path = of_game(config, app);
    let before = std::fs::read(&path).ok();
    let mut all: Value = match &before {
        Some(text) => serde_json::from_slice(text)
            .map_err(|e| Error::format(format!("{}: {e}", path.display())))?,
        // What Heroic sets for a game it has no settings of yet.
        None => json!({app: {"disableUMU": false}}),
    };
    if !all.is_object() || !(all[app].is_object() || all[app].is_null()) {
        return Err(Error::format(format!(
            "{} is not in the format Heroic uses",
            path.display()
        )));
    }
    let mut list = variables(config, &all[app]);
    let wanted = launch::variables_in(line)?;
    let old = launch::variables_in(&launch::line_of(&pairs(&list), ""))?;
    let is_gone = |one: &Value| {
        let has = |many: &[(String, String)]| many.iter().any(|(name, _)| one["key"] == **name);
        has(&old) && !has(&wanted)
    };
    list.retain(|one| !is_gone(one));
    for (name, value) in wanted {
        match list.iter_mut().find(|one| one["key"] == *name) {
            Some(one) => one["value"] = value.into(),
            None => list.push(json!({"key": name, "value": value})),
        }
    }
    all[app][VARIABLES] = list.into();
    all[app][ARGUMENTS] = launch::arguments(line).unwrap_or_default().into();
    for (key, value) in [("version", json!("v0")), ("explicit", json!(true))] {
        if all[key].is_null() {
            all[key] = value;
        }
    }
    if let Some(before) = before {
        files::write(&path.with_extension("json.parasol-backup"), &before)?;
    }
    files::write_json(&path, &all)
}

/// What a store said of a game when Heroic last asked it.
pub fn told(config: &Path, store: &str, app: &str) -> Value {
    let (file, key) = match store {
        "epic" => ("legendary", "library"),
        "gog" => ("gog", "games"),
        "amazon" => ("nile", "library"),
        _ => return Value::Null,
    };
    let mut library = json(config.join(format!("store_cache/{file}_library.json")));
    let games = library[key].as_array_mut();
    let found = games.and_then(|games| games.iter_mut().find(|game| game["app_name"] == app));
    found.map(Value::take).unwrap_or_default()
}

fn json(path: PathBuf) -> Value {
    std::fs::read(path)
        .ok()
        .and_then(|text| serde_json::from_slice(&text).ok())
        .unwrap_or_default()
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value[key].as_str().filter(|text| !text.is_empty())
}

fn kind(platform: Option<&str>) -> Option<Kind> {
    match platform?.to_ascii_lowercase().as_str() {
        "windows" | "win32" => Some(Kind::Windows),
        "linux" => Some(Kind::Native),
        _ => None,
    }
}

struct Entry<'a> {
    store: &'a str,
    app: &'a str,
    title: Option<&'a str>,
    folder: Option<&'a str>,
    executable: Option<&'a str>,
    platform: Option<&'a str>,
}

fn read(config: &Path, sandbox: &Sandbox) -> Vec<Found> {
    let epic = json(config.join("legendaryConfig/legendary/installed.json"));
    let gog = json(config.join("gog_store/installed.json"));
    let gog_names = json(config.join("store_cache/gog_library.json"));
    let amazon = json(config.join("nile_config/nile/installed.json"));
    let amazon_names = json(config.join("store_cache/nile_library.json"));
    let own = json(config.join("sideload_apps/library.json"));
    let played = json(config.join("store/timestamp.json"));

    // A store's list of what is installed has no titles; its library does.
    fn title<'a>(library: &'a Value, app: &str) -> Option<&'a str> {
        let game = library.as_array()?.iter().find(|g| g["app_name"] == app)?;
        text(game, "title")
    }
    fn list(value: &Value) -> impl Iterator<Item = &Value> {
        value.as_array().into_iter().flatten()
    }

    let epic = epic
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(app, g)| {
            Some(Entry {
                store: "epic",
                app,
                title: text(g, "title"),
                folder: Some(text(g, "install_path")?),
                executable: text(g, "executable"),
                platform: text(g, "platform"),
            })
        });
    let gog = list(&gog["installed"]).filter_map(|g| {
        let app = text(g, "appName")?;
        Some(Entry {
            store: "gog",
            app,
            title: title(&gog_names["games"], app),
            folder: Some(text(g, "install_path")?),
            executable: None,
            platform: text(g, "platform"),
        })
    });
    let amazon = list(&amazon).filter_map(|g| {
        let app = text(g, "id")?;
        Some(Entry {
            store: "amazon",
            app,
            title: title(&amazon_names["library"], app),
            folder: Some(text(g, "path")?),
            executable: None,
            platform: Some("windows"),
        })
    });
    let own = list(&own["games"]).filter_map(|g| {
        Some(Entry {
            store: "own",
            app: text(g, "app_name")?,
            title: text(g, "title"),
            folder: text(g, "folder_name"),
            executable: Some(text(&g["install"], "executable")?),
            platform: text(&g["install"], "platform"),
        })
    });
    epic.chain(gog)
        .chain(amazon)
        .chain(own)
        .filter_map(|entry| {
            Some(Found {
                played: of_times(&played[entry.app]),
                ..found(&entry, config, sandbox)?
            })
        })
        .collect()
}

/// Heroic counts minutes, and writes dates as JavaScript does.
fn of_times(told: &Value) -> Played {
    let last = text(told, "lastPlayed").and_then(|at| at.parse::<jiff::Timestamp>().ok());
    Played {
        last: last.and_then(|at| at.try_into().ok()),
        minutes: told["totalPlayed"].as_u64().unwrap_or_default(),
        lately: 0,
    }
}

fn found(entry: &Entry, config: &Path, sandbox: &Sandbox) -> Option<Found> {
    let folder = entry.folder.map(Path::new);
    let executable = entry.executable.map(|exe| {
        let exe = exe.replace('\\', "/");
        folder.map_or_else(|| PathBuf::from(&exe), |folder| folder.join(&exe))
    });
    let root = folder
        .or_else(|| executable.as_deref()?.parent())?
        .to_path_buf();
    if !root.is_dir() {
        return None;
    }
    let name = entry
        .title
        .map(String::from)
        .or_else(|| Some(root.file_name()?.to_string_lossy().into_owned()))?;
    let own = json(config.join(format!("GamesConfig/{}.json", entry.app)));
    Some(Found {
        id: format!("heroic:{}:{}", entry.store, entry.app),
        name,
        launcher: Launcher::Heroic,
        sandbox: sandbox.clone(),
        executable: executable
            .filter(|exe| exe.is_file())
            .or_else(|| gog::program(&root)),
        root,
        kind: kind(entry.platform),
        prefix: text(&own[entry.app], "winePrefix").map(PathBuf::from),
        played: Played::default(),
        rom: None,
    })
}

#[cfg(test)]
mod tests {
    use super::super::steam::tests::put;
    use super::*;
    use serde_json::json;

    #[test]
    fn variables_are_set_beside_those_the_user_has() {
        let home = tempfile::tempdir().unwrap();
        let config = home.path();
        put(
            config.join("config.json"),
            r#"{"defaultSettings": {"enviromentOptions": [{"key": "A", "value": "1 2"}]}}"#,
        );
        assert_eq!(launch_options(config, "7"), "A='1 2' %command%");
        let line = "WINEDLLOVERRIDES='dxgi=n,b' A='1 2' %command% -dx12";
        if process::named("heroic") {
            assert!(set_launch_options(config, "7", line).is_err());
            return;
        }
        set_launch_options(config, "7", line).unwrap();
        let read = json(of_game(config, "7"));
        assert_eq!(read["7"]["launcherArgs"], "-dx12");
        assert_eq!(
            read["7"][VARIABLES],
            json!([{"key": "A", "value": "1 2"}, {"key": "WINEDLLOVERRIDES", "value": "dxgi=n,b"}])
        );
        set_launch_options(config, "7", "A='1 2' %command%").unwrap();
        assert_eq!(launch_options(config, "7"), "A='1 2' %command%");
        let me = format!("host-{}", std::process::id());
        std::os::unix::fs::symlink(me, config.join("SingletonLock")).unwrap();
        // Held by a program that is not Heroic: a lock left from before a restart.
        assert!(!running(config));
        put(of_game(config, "8"), "[]");
        assert!(set_launch_options(config, "8", line).is_err());
    }

    #[test]
    fn a_games_own_proton_goes_before_that_of_all() {
        let home = tempfile::tempdir().unwrap();
        let config = home.path();
        assert_eq!(runner(config, "7"), None);
        put(
            config.join("config.json"),
            r#"{"defaultSettings": {"wineVersion": {"bin": "/usr/bin/wine", "name": "wine-11", "type": "wine"}}}"#,
        );
        put(
            of_game(config, "7"),
            r#"{"7": {"wineVersion": {"bin": "/p/GE/proton", "name": "Proton - GE", "type": "proton"}}}"#,
        );
        assert_eq!(runner(config, "7"), Some(Runner::Folder("/p/GE".into())));
        assert_eq!(runner(config, "8"), Some(Runner::Wine("wine-11".into())));
    }

    #[test]
    fn each_stores_games_are_read() {
        let home = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(home.path());
        let games_at = |name: &str| home.path().join("Games").join(name);
        for name in ["Epic", "Gog", "Own"] {
            put(games_at(name).join("game.exe"), "");
        }
        let config = home.path().join(".config/heroic");
        put(
            config.join("legendaryConfig/legendary/installed.json"),
            &json!({"abc": {"title": "An Epic Game", "install_path": games_at("Epic"),
                "executable": "game.exe", "platform": "Windows"},
                "gone": {"title": "Gone", "install_path": games_at("Gone")}})
            .to_string(),
        );
        put(
            config.join("gog_store/installed.json"),
            &json!({"installed": [{"appName": "7", "install_path": games_at("Gog"),
                "platform": "linux"}]})
            .to_string(),
        );
        put(
            config.join("store_cache/gog_library.json"),
            &json!({"games": [{"app_name": "7", "title": "A GOG Game"}]}).to_string(),
        );
        put(
            config.join("sideload_apps/library.json"),
            &json!({"games": [{"app_name": "own", "title": "Mine", "install":
                {"executable": games_at("Own").join("game.exe"), "platform": "Windows"}}]})
            .to_string(),
        );
        put(
            config.join("store/timestamp.json"),
            r#"{"7": {"lastPlayed": "2026-01-02T03:04:05.000Z", "totalPlayed": 90}}"#,
        );
        let found = games(&dirs);
        assert_eq!(found[1].played.minutes, 90);
        assert!(found[1].played.last.is_some() && found[0].played == Played::default());
        let seen: Vec<_> = found
            .iter()
            .map(|g| (g.id.as_str(), g.name.as_str(), g.kind))
            .collect();
        assert_eq!(
            seen,
            [
                ("heroic:epic:abc", "An Epic Game", Some(Kind::Windows)),
                ("heroic:gog:7", "A GOG Game", Some(Kind::Native)),
                ("heroic:own:own", "Mine", Some(Kind::Windows)),
            ]
        );
        assert_eq!(found[0].executable, Some(games_at("Epic").join("game.exe")));
        assert_eq!(found[2].root, games_at("Own"));
    }
}
