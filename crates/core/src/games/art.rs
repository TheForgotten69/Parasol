//! The pictures launchers keep of their games, read where they are.

use super::{Game, Kind, Launcher, others};
use crate::base::dirs::Dirs;
use crate::base::files;
use crate::sources::covers;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Art {
    /// Upright, as on a shelf.
    pub cover: Option<PathBuf>,
    /// Wide, without the game's name.
    pub hero: Option<PathBuf>,
    /// Square, of an emulator, which has no cover.
    pub icon: Option<PathBuf>,
}

/// What must be read once for all games.
pub struct Pictures {
    /// By the store's own name for a game.
    heroic: BTreeMap<String, Art>,
    lutris: Vec<PathBuf>,
    /// By a game's id.
    others: BTreeMap<String, Art>,
    /// Of Parasol, for those it downloads.
    cache: PathBuf,
}

impl Pictures {
    pub fn read(dirs: &Dirs) -> Self {
        let flatpaks = dirs.home.join(".var/app");
        let mut heroic = BTreeMap::new();
        for config in [
            dirs.user_config.join("heroic"),
            flatpaks.join("com.heroicgameslauncher.hgl/config/heroic"),
        ] {
            heroic.extend(read_heroic(&config));
        }
        Self {
            cache: dirs.cache.clone(),
            others: others::games(dirs)
                .into_iter()
                .map(|(game, art)| (game.id, art))
                .collect(),
            heroic,
            lutris: vec![
                dirs.user_data.join("lutris"),
                flatpaks.join("net.lutris.Lutris/data/lutris"),
            ],
        }
    }

    pub fn of(&self, game: &Game) -> Art {
        if game.kind == Kind::Emulator {
            return covers::kept(&self.cache, game);
        }
        let last = game.id.rsplit(':').next().unwrap_or_default();
        match &game.launcher {
            Launcher::Steam { root, app } => of_steam(root, app),
            Launcher::Heroic => self.heroic.get(last).cloned().unwrap_or_default(),
            Launcher::Lutris => {
                let slug = last.split('#').next().unwrap_or_default();
                let of = |folder: &str| {
                    let mut places = self.lutris.iter().map(|at| at.join(folder));
                    places.find_map(|at| first(&at, &[&format!("{slug}.jpg")]))
                };
                Art {
                    cover: of("coverart"),
                    hero: of("banners"),
                    icon: None,
                }
            }
            Launcher::Other { .. } => self.others.get(&game.id).cloned().unwrap_or_default(),
            Launcher::Own(_) => Art::default(),
        }
    }
}

fn first(folder: &Path, names: &[&str]) -> Option<PathBuf> {
    let paths = names.iter().map(|name| folder.join(name));
    paths.into_iter().find(|path| path.is_file())
}

/// What the user set for a game comes before Steam's own.
fn of_steam(root: &Path, app: &str) -> Art {
    let users = std::fs::read_dir(root.join("userdata"))
        .into_iter()
        .flatten();
    let grids: Vec<PathBuf> = users
        .flatten()
        .map(|user| user.path().join("config/grid"))
        .collect();
    let set = |name: &str| {
        let names = ["png", "jpg"].map(|end| format!("{app}{name}.{end}"));
        grids
            .iter()
            .find_map(|grid| first(grid, &[&names[0], &names[1]]))
    };
    // Steam keeps a picture beside the others, or in a folder named after its contents.
    let kept = root.join("appcache/librarycache").join(app);
    let mut places = vec![kept.clone()];
    let inside = std::fs::read_dir(&kept).into_iter().flatten().flatten();
    places.extend(inside.map(|e| e.path()).filter(|path| path.is_dir()));
    let own = |names: &[&str]| places.iter().find_map(|at| first(at, names));
    Art {
        cover: set("p").or_else(|| own(&["library_600x900.jpg", "library_capsule.jpg"])),
        hero: set("_hero").or_else(|| own(&["library_hero.jpg"])),
        icon: None,
    }
}

/// Heroic keeps a picture under its address's checksum.
fn read_heroic(config: &Path) -> BTreeMap<String, Art> {
    let mut out = BTreeMap::new();
    for (file, key) in [
        ("store_cache/legendary_library.json", "library"),
        ("store_cache/gog_library.json", "games"),
        ("store_cache/nile_library.json", "library"),
        ("sideload_apps/library.json", "games"),
    ] {
        let read = std::fs::read(config.join(file)).ok();
        let library: Value = read
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default();
        for game in library[key].as_array().into_iter().flatten() {
            let Some(app) = game["app_name"].as_str() else {
                continue;
            };
            // Heroic asks Epic for covers of the size it shows, and keeps them by that address.
            let kept = |key: &str| {
                let url = game[key].as_str()?;
                let names = ["", "?h=400&resize=1&w=300"]
                    .map(|size| files::sha256(format!("{url}{size}").as_bytes()));
                first(&config.join("images-cache"), &[&names[0], &names[1]])
            };
            let art = Art {
                cover: kept("art_square"),
                hero: kept("art_background").or_else(|| kept("art_cover")),
                icon: None,
            };
            if art != Art::default() {
                out.insert(app.to_string(), art);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::steam::tests::put;
    use super::*;

    #[test]
    fn steams_pictures_are_found_and_the_users_come_first() {
        let root = tempfile::tempdir().unwrap();
        let kept = root.path().join("appcache/librarycache/7");
        put(kept.join("abc/library_600x900.jpg"), "");
        put(kept.join("library_hero.jpg"), "");
        let art = of_steam(root.path(), "7");
        assert_eq!(art.cover, Some(kept.join("abc/library_600x900.jpg")));
        assert_eq!(art.hero, Some(kept.join("library_hero.jpg")));
        let set = root.path().join("userdata/1/config/grid/7p.png");
        put(set.clone(), "");
        assert_eq!(of_steam(root.path(), "7").cover, Some(set));
        assert_eq!(of_steam(root.path(), "8"), Art::default());
    }

    #[test]
    fn heroics_pictures_are_found_by_their_address() {
        let config = tempfile::tempdir().unwrap();
        put(
            config.path().join("store_cache/gog_library.json"),
            r#"{"games": [{"app_name": "5", "art_square": "https://x/a.jpg"}, {"app_name": "6"}]}"#,
        );
        put(
            config.path().join("store_cache/legendary_library.json"),
            r#"{"library": [{"app_name": "e", "art_square": "https://x/e.jpg"}]}"#,
        );
        let small = files::sha256(b"https://x/e.jpg?h=400&resize=1&w=300");
        put(config.path().join("images-cache").join(small), "");
        let picture = config
            .path()
            .join("images-cache")
            .join(files::sha256(b"https://x/a.jpg"));
        put(picture.clone(), "");
        let read = read_heroic(config.path());
        assert_eq!(read["5"].cover, Some(picture));
        assert!(!read.contains_key("6"));
        assert!(read["e"].cover.is_some());
    }
}
