//! Shader packs. Each is kept once in a store, and a game's folder has a link to it, so a pack is
//! downloaded and updated once for every game.

use crate::base::dirs::Dirs;
use crate::base::error::{Error, Result};
use crate::base::ini;
use crate::base::{archive, files, web};
use crate::games::Sandbox;
use crate::sources::packs::{Kind, Pack};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// RHI's list of those that do not compile, and stop the others from loading.
const BROKEN: [&str; 4] = [
    "BX_XIV_ChromakeyPlus.fx",
    "GrainSpread.fx",
    "NTSCCustom.fx",
    "NTSC_XOT.fx",
];
/// ReShade does not look into linked folders when it searches one, but follows a link that a
/// search path goes through: so each pack has paths of its own.
const LINKS: &str = "Packs";

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Record {
    /// What the server or the release calls this version.
    version: String,
}

/// Where the packs are, as the games of one launcher see it.
pub struct Store {
    root: PathBuf,
    cache: PathBuf,
}

impl Store {
    pub fn of(sandbox: &Sandbox, dirs: &Dirs) -> Self {
        let data = match sandbox {
            Sandbox::None => dirs.data.clone(),
            // A sandbox does not show the rest of the home folder to its games.
            _ => sandbox.user_data(dirs).join("parasol"),
        };
        Self {
            root: data.join(LINKS.to_lowercase()),
            cache: dirs.cache.clone(),
        }
    }

    pub fn at(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    fn record_at(&self, id: &str) -> PathBuf {
        self.root.join(format!("{id}.json"))
    }

    fn version(&self, id: &str) -> Option<String> {
        let record: Record = files::read_json(&self.record_at(id)).ok()??;
        self.at(id).is_dir().then_some(record.version)
    }

    pub fn has(&self, id: &str) -> bool {
        self.version(id).is_some()
    }

    /// The packs here, chosen by a game or not.
    pub fn kept(&self) -> Vec<String> {
        let entries = std::fs::read_dir(&self.root)
            .into_iter()
            .flatten()
            .flatten();
        let names = entries.filter_map(|e| e.file_name().into_string().ok());
        let mut ids: Vec<String> = names
            .filter_map(|name| name.strip_suffix(".json").map(String::from))
            .collect();
        ids.sort();
        ids
    }

    /// Downloads a pack that is missing or has a newer version; whether there was one.
    pub fn fetch(&self, pack: &Pack) -> Result<bool> {
        let now = self.version(&pack.id);
        let (name, version, bytes) = match pack.kind {
            Kind::File => match from_address(&pack.url, now.as_deref())? {
                Some(found) => found,
                None => return Ok(false),
            },
            Kind::Release => {
                let release = web::release_at(&self.cache, &pack.url)?;
                if now.as_deref() == Some(&release.tag_name) {
                    return Ok(false);
                }
                let ending = pack.asset.as_deref().unwrap_or(".zip");
                let asset = release.assets.iter().find(|a| a.name.ends_with(ending));
                match (asset, &pack.other_url) {
                    (Some(asset), _) => {
                        let bytes = web::bytes(&asset.browser_download_url)?;
                        web::check(&asset.name, &bytes, asset.sha256())?;
                        (asset.name.clone(), release.tag_name, bytes)
                    }
                    (None, Some(url)) => match from_address(url, now.as_deref())? {
                        Some(found) => found,
                        None => return Ok(false),
                    },
                    (None, None) => {
                        let name = &pack.name;
                        return Err(Error::format(format!(
                            "{name}'s release has no {ending} file"
                        )));
                    }
                }
            }
        };
        if now.as_deref() == Some(&version) {
            return Ok(false);
        }
        self.keep(pack, &name, &version, &bytes)?;
        Ok(true)
    }

    fn keep(&self, pack: &Pack, name: &str, version: &str, bytes: &[u8]) -> Result<()> {
        let found = unpacked(name, bytes)?;
        if !found.iter().any(|(path, _)| is_effect(path)) {
            return Err(Error::format(format!("{} has no effects in it", pack.name)));
        }
        let new = self.root.join(format!(".new-{}", pack.id));
        let old = self.root.join(format!(".old-{}", pack.id));
        remove_folder(&new)?;
        remove_folder(&old)?;
        for (path, contents) in &found {
            files::write(&files::resolve(&new, path)?, contents)?;
        }
        let at = self.at(&pack.id);
        let failed = |e| Error::file(&at, e);
        if at.is_dir() {
            std::fs::rename(&at, &old).map_err(failed)?;
        }
        if let Err(e) = std::fs::rename(&new, &at) {
            let _ = std::fs::rename(&old, &at);
            return Err(failed(e));
        }
        remove_folder(&old)?;
        let record = Record {
            version: version.into(),
        };
        files::write_json(&self.record_at(&pack.id), &record)
    }

    /// Whether a pack here has this effect.
    pub fn has_effect(&self, id: &str, effect: &str) -> bool {
        holds(&self.at(id).join("Shaders"), effect)
    }
}

/// A file's name, version and contents; none when it is still the version `now`.
fn from_address(url: &str, now: Option<&str>) -> Result<Option<(String, String, Vec<u8>)>> {
    let Some(file) = web::file(url, now)? else {
        return Ok(None);
    };
    let name = url.rsplit('/').next().unwrap_or(url);
    // Without a tag to ask by, the contents tell whether it is another.
    let version = file.tag.unwrap_or_else(|| files::sha256(&file.bytes));
    Ok(Some((name.to_string(), version, file.bytes)))
}

fn is_effect(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".fx")
}

fn holds(folder: &Path, name: &str) -> bool {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries.into_iter().any(|entry| {
        let is_folder = entry.file_type().is_ok_and(|t| t.is_dir());
        entry.file_name().eq_ignore_ascii_case(name) || is_folder && holds(&entry.path(), name)
    })
}

fn remove_folder(at: &Path) -> Result<()> {
    match std::fs::remove_dir_all(at) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::file(at, e)),
        _ => Ok(()),
    }
}

/// The files of a pack under `Shaders` and `Textures`, wherever its archive has those.
fn unpacked(name: &str, bytes: &[u8]) -> Result<Vec<archive::Entry>> {
    let lower = name.to_ascii_lowercase();
    if [".fx", ".fxh"].iter().any(|end| lower.ends_with(end)) {
        return Ok(vec![(format!("Shaders/{name}"), bytes.to_vec())]);
    }
    let wanted = |path: &str| placed(path).is_some();
    let found = match bytes.starts_with(b"7z\xbc\xaf") {
        true => archive::seven_zip(bytes, wanted)?,
        false => archive::zip(bytes, wanted)?,
    };
    let mut out: Vec<archive::Entry> = Vec::new();
    for (path, contents) in found {
        let Some(path) = placed(&path) else {
            continue;
        };
        // Two folders of an archive may both end up here; the first is the pack's own.
        if !out.iter().any(|(at, _)| at.eq_ignore_ascii_case(&path)) {
            out.push((path, contents));
        }
    }
    Ok(out)
}

fn placed(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split('/').collect();
    let (file, folders) = parts.split_last()?;
    let is = |at: &&str, name: &str| at.eq_ignore_ascii_case(name);
    let root = ["Shaders", "Textures"]
        .iter()
        .find_map(|name| Some((*name, folders.iter().position(|at| is(at, name))?)));
    let (root, inside) = match root {
        Some((root, nth)) => (root, &parts[nth + 1..]),
        // Some have their effects at the top, below the folder GitHub adds.
        None if file.to_ascii_lowercase().ends_with(".fx")
            || file.to_ascii_lowercase().ends_with(".fxh") =>
        {
            ("Shaders", &parts[folders.len().min(1)..])
        }
        None => return None,
    };
    if root == "Shaders" && BROKEN.iter().any(|broken| is(file, broken)) {
        return None;
    }
    Some(format!("{root}/{}", inside.join("/")))
}

/// A folder with a `ReShade.ini`: a Windows game's, or a profile of the native ReShade.
pub struct Setup {
    folder: PathBuf,
    /// What the file says when ReShade has not written it yet.
    fresh: String,
    slash: char,
}

pub const RESHADE_INI: &str = "[GENERAL]\r
EffectSearchPaths=.\\reshade-shaders\\Shaders\\**\r
TextureSearchPaths=.\\reshade-shaders\\Textures\\**\r
PresetPath=.\\ReShadePreset.ini\r
";
const PATHS: [(&str, &str); 2] = [
    ("EffectSearchPaths", "Shaders"),
    ("TextureSearchPaths", "Textures"),
];
const GENERAL: &str = "GENERAL";

impl Setup {
    pub fn windows(folder: &Path) -> Self {
        Self {
            folder: folder.to_path_buf(),
            fresh: RESHADE_INI.into(),
            slash: '\\',
        }
    }

    /// `data` and `cache` are the XDG folders as the game sees them.
    pub fn native(folder: &Path, data: &Path, cache: &Path) -> Self {
        let shared = data.join("reshade/reshade-shaders");
        Self {
            folder: folder.to_path_buf(),
            // What the native ReShade itself writes for a new profile.
            fresh: format!(
                "[GENERAL]\nEffectSearchPaths={0}/Shaders/**\nTextureSearchPaths={0}/Textures/**\n\
                 IntermediateCachePath={1}\n",
                shared.display(),
                cache.join("reshade").display()
            ),
            slash: '/',
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    fn ini_at(&self) -> PathBuf {
        self.folder.join("ReShade.ini")
    }

    pub fn ini(&self) -> String {
        // ReShade writes whatever the game's paths hold, so it may not be Unicode.
        std::fs::read(self.ini_at())
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .unwrap_or_else(|_| self.fresh.clone())
    }

    pub fn write(&self, ini: &str) -> Result<()> {
        files::write(&self.ini_at(), ini.as_bytes())
    }

    fn links(&self) -> PathBuf {
        self.folder.join("reshade-shaders").join(LINKS)
    }

    /// The packs whose paths are in the settings.
    pub fn packs(&self) -> Vec<String> {
        let paths = ini::get(&self.ini(), GENERAL, PATHS[0].0).unwrap_or_default();
        let paths = ini::split_list(&paths);
        paths.iter().filter_map(|path| pack_of(path)).collect()
    }

    /// Links these packs in, and no others. What the user put in the settings stays.
    pub fn choose(&self, store: &Store, ids: &[String]) -> Result<()> {
        let before = self.packs();
        let mut linked = Vec::new();
        for id in ids {
            linked.push(self.link(store, id)?);
        }
        if self.slash == '\\' {
            // ReShade warns of a search path that is not there each time it loads.
            for (_, folder) in PATHS {
                let at = self.folder.join("reshade-shaders").join(folder);
                std::fs::create_dir_all(&at).map_err(|e| Error::file(&at, e))?;
            }
        }
        let mut ini = self.ini();
        for (key, folder) in PATHS {
            let now = ini::get(&ini, GENERAL, key).unwrap_or_default();
            let mut paths = ini::split_list(&now);
            paths.retain(|path| pack_of(path).is_none());
            for at in &linked {
                if at.join(folder).is_dir() {
                    paths.push(self.search_path(at, folder));
                }
            }
            ini = ini::set(&ini, GENERAL, key, Some(&ini::join_list(&paths)));
        }
        self.write(&ini)?;
        for id in before.iter().filter(|id| !ids.contains(id)) {
            unlink(&self.links().join(id))?;
        }
        self.tidy();
        Ok(())
    }

    fn search_path(&self, at: &Path, folder: &str) -> String {
        let path = match at.strip_prefix(&self.folder) {
            Ok(inside) => format!("./{}/{folder}/**", inside.display()),
            // Wine shows the whole disk as `Z:`.
            Err(_) if self.slash == '\\' && cfg!(unix) => {
                format!("Z:{}/{folder}/**", at.display())
            }
            Err(_) => format!("{}/{folder}/**", at.display()),
        };
        path.replace(['/', '\\'], &self.slash.to_string())
    }

    /// The link; or the store's own folder where a disk cannot hold one, as exFAT.
    fn link(&self, store: &Store, id: &str) -> Result<PathBuf> {
        let (to, at) = (store.at(id), self.links().join(id));
        if std::fs::read_link(&at).is_ok_and(|now| now == to) {
            return Ok(at);
        }
        unlink(&at)?;
        std::fs::create_dir_all(self.links()).map_err(|e| Error::file(&self.links(), e))?;
        Ok(if symlink(&to, &at) { at } else { to })
    }

    fn tidy(&self) {
        let _ = std::fs::remove_dir(self.links());
        let _ = std::fs::remove_dir(self.folder.join("reshade-shaders"));
    }

    /// Before ReShade itself is taken out. Settings that ReShade or the user changed stay, with
    /// the packs in them, so that installing it again brings those back. Whether none are left.
    pub fn leave(&self) -> Result<bool> {
        let mut ini = self.ini();
        for (key, _) in PATHS {
            let paths = ini::split_list(&ini::get(&ini, GENERAL, key).unwrap_or_default());
            let own: Vec<_> = paths.into_iter().filter(|p| pack_of(p).is_none()).collect();
            ini = ini::set(&ini, GENERAL, key, Some(&ini::join_list(&own)));
        }
        let ids = self.packs();
        let is_fresh = ini == self.fresh;
        if is_fresh && self.ini_at().is_file() {
            self.write(&ini)?;
        }
        for id in ids {
            unlink(&self.links().join(id))?;
        }
        for (_, folder) in PATHS {
            let _ = std::fs::remove_dir(self.folder.join("reshade-shaders").join(folder));
        }
        self.tidy();
        Ok(is_fresh)
    }

    pub fn is_new(&self) -> bool {
        !self.ini_at().is_file()
    }

    pub fn has_own_effect(&self, effect: &str) -> bool {
        holds(&self.folder.join("reshade-shaders/Shaders"), effect)
    }
}

/// `…/Packs/<id>/Shaders/**`, linked or in the store.
fn pack_of(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    let mut parts = path.rsplit('/');
    let (last, kind, id, parent) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let ours = last == "**"
        && PATHS.iter().any(|(_, folder)| *folder == kind)
        && parent.eq_ignore_ascii_case(LINKS);
    ours.then(|| id.to_string())
}

/// A link only: a folder of that name is the user's.
fn unlink(at: &Path) -> Result<()> {
    match std::fs::symlink_metadata(at) {
        Ok(found) if found.is_symlink() => files::remove(at),
        Ok(_) => Err(Error::Occupied(vec![at.to_path_buf()])),
        Err(_) => Ok(()),
    }
}

#[cfg(unix)]
fn symlink(to: &Path, at: &Path) -> bool {
    std::os::unix::fs::symlink(to, at).is_ok()
}

/// Windows gives links to administrators only.
#[cfg(not(unix))]
fn symlink(_: &Path, _: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(home: &Path, ids: &[&str]) -> Store {
        let store = Store::of(&Sandbox::None, &Dirs::under(home));
        for id in ids {
            let pack = Pack {
                id: id.to_string(),
                name: id.to_string(),
                ..Pack::default()
            };
            store.keep(&pack, "a.fx", "1", b"effect").unwrap();
        }
        store
    }

    #[cfg(unix)]
    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn files_go_where_reshade_looks() {
        for (path, at) in [
            ("a-main/Shaders/x/A.fx", Some("Shaders/x/A.fx")),
            ("a-main/reshade-shaders/shaders/A.fx", Some("Shaders/A.fx")),
            ("a-main/Textures/a.png", Some("Textures/a.png")),
            ("Shaders/A.fxh", Some("Shaders/A.fxh")),
            ("a-main/A.fx", Some("Shaders/A.fx")),
            ("a-main/sub/A.fx", Some("Shaders/sub/A.fx")),
            ("A.fx", Some("Shaders/A.fx")),
            ("a-main/README.md", None),
            ("a-main/Shaders/GrainSpread.fx", None),
        ] {
            assert_eq!(placed(path).as_deref(), at, "{path}");
        }
    }

    #[test]
    fn a_new_version_replaces_the_whole_pack() {
        let home = tempfile::tempdir().unwrap();
        let store = store(home.path(), &["A"]);
        let pack = Pack {
            id: "A".into(),
            ..Pack::default()
        };
        store.keep(&pack, "b.fx", "2", b"new").unwrap();
        assert!(store.has_effect("A", "B.fx") && !store.has_effect("A", "a.fx"));
        assert_eq!(store.version("A").as_deref(), Some("2"));
        assert_eq!(store.kept(), ["A"]);
        assert!(store.keep(&pack, "b.zip", "3", b"not a zip").is_err());
        assert_eq!(store.version("A").as_deref(), Some("2"));
    }

    #[cfg(unix)]
    #[test]
    fn a_game_gets_links_and_paths_and_gives_them_back() {
        let home = tempfile::tempdir().unwrap();
        let store = store(home.path(), &["A", "B"]);
        let game = home.path().join("game");
        std::fs::create_dir(&game).unwrap();
        let setup = Setup::windows(&game);
        setup.write(RESHADE_INI).unwrap();
        setup.choose(&store, &ids(&["A", "B"])).unwrap();
        assert_eq!(setup.packs(), ["A", "B"]);
        assert!(
            setup.ini().contains(
                "EffectSearchPaths=.\\reshade-shaders\\Shaders\\**,\
                 .\\reshade-shaders\\Packs\\A\\Shaders\\**,\
                 .\\reshade-shaders\\Packs\\B\\Shaders\\**\r\n"
            ),
            "{}",
            setup.ini()
        );
        // It has no textures, and a path to none would be a warning in ReShade's log.
        assert!(!setup.ini().contains("Packs\\A\\Textures"));
        let linked = game.join("reshade-shaders/Packs/A");
        assert!(linked.is_symlink() && linked.join("Shaders/a.fx").is_file());

        setup.choose(&store, &ids(&["B"])).unwrap();
        assert!(!linked.exists());
        assert_eq!(setup.packs(), ["B"]);
        setup.leave().unwrap();
        assert_eq!(setup.ini(), RESHADE_INI);
        assert!(!game.join("reshade-shaders").exists());
        assert!(store.has("A") && store.has("B"));
    }

    #[cfg(unix)]
    #[test]
    fn edited_settings_keep_their_packs_for_the_next_time() {
        let home = tempfile::tempdir().unwrap();
        let store = store(home.path(), &["A"]);
        let game = home.path().join("game");
        std::fs::create_dir(&game).unwrap();
        let setup = Setup::windows(&game);
        setup.choose(&store, &ids(&["A"])).unwrap();
        let edited = ini::set(&setup.ini(), "INPUT", "KeyOverlay", Some("36,0,0,0"));
        setup.write(&edited).unwrap();
        setup.leave().unwrap();
        assert_eq!(setup.packs(), ["A"]);
        assert!(!game.join("reshade-shaders").exists());
        setup.choose(&store, &setup.packs()).unwrap();
        assert!(game.join("reshade-shaders/Packs/A").exists());
        assert!(setup.ini().contains("KeyOverlay=36,0,0,0"));
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_of_the_users_is_not_taken_for_a_link() {
        let home = tempfile::tempdir().unwrap();
        let store = store(home.path(), &["A"]);
        let game = home.path().join("game");
        std::fs::create_dir_all(game.join("reshade-shaders/Packs/A")).unwrap();
        let chosen = Setup::windows(&game).choose(&store, &ids(&["A"]));
        assert!(matches!(chosen, Err(Error::Occupied(_))));
    }

    #[cfg(unix)]
    #[test]
    fn the_native_settings_are_what_its_reshade_writes() {
        let setup = Setup::native(Path::new("/none"), Path::new("/d"), Path::new("/c"));
        assert_eq!(
            setup.ini(),
            "[GENERAL]\nEffectSearchPaths=/d/reshade/reshade-shaders/Shaders/**\n\
             TextureSearchPaths=/d/reshade/reshade-shaders/Textures/**\n\
             IntermediateCachePath=/c/reshade\n"
        );
    }
}
