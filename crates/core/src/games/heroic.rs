use super::{Found, Kind, Launcher, Sandbox};
use crate::base::dirs::Dirs;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub fn games(dirs: &Dirs) -> Vec<Found> {
    const FLATPAK: &str = "com.heroicgameslauncher.hgl";
    let inside = dirs
        .home
        .join(".var/app")
        .join(FLATPAK)
        .join("config/heroic");
    let mut out = read(&dirs.user_config.join("heroic"), &Sandbox::None);
    out.extend(read(&inside, &Sandbox::Flatpak(FLATPAK.into())));
    out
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
        .filter_map(|entry| found(&entry, sandbox))
        .collect()
}

fn found(entry: &Entry, sandbox: &Sandbox) -> Option<Found> {
    let folder = entry.folder.map(Path::new);
    let executable = entry.executable.map(|exe| {
        let exe = exe.replace('\\', "/");
        folder.map_or_else(|| PathBuf::from(&exe), |folder| folder.join(&exe))
    });
    let root = folder.or_else(|| executable.as_deref()?.parent())?;
    if !root.is_dir() {
        return None;
    }
    let name = entry
        .title
        .map(String::from)
        .or_else(|| Some(root.file_name()?.to_string_lossy().into_owned()))?;
    Some(Found {
        id: format!("heroic:{}:{}", entry.store, entry.app),
        name,
        launcher: Launcher::Heroic,
        sandbox: sandbox.clone(),
        root: root.to_path_buf(),
        executable: executable.filter(|exe| exe.is_file()),
        kind: kind(entry.platform),
    })
}

#[cfg(test)]
mod tests {
    use super::super::steam::tests::put;
    use super::*;
    use serde_json::json;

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
        let found = games(&dirs);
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
