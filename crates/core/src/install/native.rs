//! The native Linux ReShade (github.com/TheForgotten69/reshade): one Vulkan layer for every game
//! of a launcher, which loads only where `RESHADE_ENABLE=1` is set.

use super::folder::Folder;
use super::{Component, Package, Payload, Rule};
use crate::base::dirs::Dirs;
use crate::base::error::{Error, Result};
use crate::base::{archive, web};
use crate::games::Sandbox;
use std::path::{Path, PathBuf};

const REPOSITORY: &str = "TheForgotten69/reshade";
const LIBRARY: &str = "lib/reshade/ReShade64.so";
const LAYER: &str = "share/vulkan/implicit_layer.d/ReShade64.json";
const SHADERS: &str = "share/reshade/reshade-shaders/";
/// From the layer's file, so it is found wherever the data folder is.
const LIBRARY_FROM_LAYER: &str = "../../../lib/reshade/ReShade64.so";
const LAYER_NAME: &str = "VK_LAYER_reshade";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Missing,
    Installed(String),
    Damaged,
    /// Installed by the user or a package, and left alone.
    Theirs(PathBuf),
}

impl Status {
    pub fn is_usable(&self) -> bool {
        matches!(self, Status::Installed(_) | Status::Theirs(_))
    }
}

pub struct Runtime {
    /// `XDG_DATA_HOME` as the games see it.
    user_data: PathBuf,
    folder: Folder,
    /// The loader's other places, where a distribution's package would be.
    others: Vec<PathBuf>,
}

impl Runtime {
    pub fn of(sandbox: &Sandbox, dirs: &Dirs) -> Self {
        let user_data = sandbox.user_data(dirs);
        let (name, others) = match sandbox {
            Sandbox::None => (
                "host",
                ["/etc", "/usr/local/share", "/usr/share"]
                    .map(PathBuf::from)
                    .to_vec(),
            ),
            Sandbox::Flatpak(id) => (id.as_str(), Vec::new()),
            Sandbox::Snap => ("snap-steam", Vec::new()),
        };
        Self::at(
            user_data,
            &dirs.data.join("native-reshade").join(name),
            others,
        )
    }

    fn at(user_data: PathBuf, records: &Path, others: Vec<PathBuf>) -> Self {
        let prefix = user_data.parent().unwrap_or(&user_data).to_path_buf();
        Self {
            folder: Folder::with_records(&prefix, records),
            user_data,
            others,
        }
    }

    /// Another program's layer of the same name, or the library alone.
    fn theirs(&self) -> Option<PathBuf> {
        let named = |path: &Path| {
            let layer: serde_json::Value =
                serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
            let many = layer["layers"].as_array().into_iter().flatten();
            many.chain([&layer["layer"]])
                .any(|l| l["name"] == LAYER_NAME)
                .then_some(())
        };
        let layers = [&self.user_data]
            .into_iter()
            .chain(&self.others)
            .map(|at| at.join("vulkan/implicit_layer.d"));
        let layer = layers
            .filter_map(|at| std::fs::read_dir(at).ok())
            .flat_map(|entries| entries.flatten())
            .map(|entry| entry.path())
            .find(|path| named(path).is_some());
        let library = self.user_data.parent().map(|p| p.join(LIBRARY));
        layer.or_else(|| library.filter(|at| at.is_file()))
    }

    pub fn status(&self) -> Result<Status> {
        let installed = self.folder.installed()?;
        let Some(version) = installed.get(&Component::NativeReShade) else {
            return Ok(self.theirs().map_or(Status::Missing, Status::Theirs));
        };
        Ok(match self.folder.is_whole(&Component::NativeReShade)? {
            true => Status::Installed(version.clone()),
            false => Status::Damaged,
        })
    }

    pub fn install(&self, package: &Package) -> Result<()> {
        if let Status::Theirs(at) = self.status()? {
            return Err(Error::refused(format!(
                "A ReShade that Parasol did not install is already there and works as it is: {}",
                at.display()
            )));
        }
        let package = Package {
            version: package.version.clone(),
            files: package
                .files
                .iter()
                .map(|file| Payload {
                    path: self.place(&file.path),
                    ..file.clone()
                })
                .collect(),
        };
        // A damaged copy is Parasol's own: writing over it is the repair.
        self.folder
            .install(&Component::NativeReShade, &package, true, None)
    }

    /// The package has its data in `share`; here that is whatever the data folder is called.
    fn place(&self, path: &str) -> String {
        let prefix = self.user_data.parent().unwrap_or(&self.user_data);
        let data = self
            .user_data
            .strip_prefix(prefix)
            .unwrap_or(&self.user_data);
        match path.strip_prefix("share/") {
            Some(rest) => format!("{}/{rest}", data.display()),
            None => path.to_string(),
        }
    }

    /// Configurations, presets, logs and edited shaders stay.
    pub fn remove(&self) -> Result<()> {
        self.folder.remove(&Component::NativeReShade)
    }

    /// Whether ReShade's own log says it started in this program.
    pub fn has_loaded_in(&self, executable: &Path) -> bool {
        let into = format!("into '{}'", executable.display());
        let list = |at: &Path| std::fs::read_dir(at).into_iter().flatten().flatten();
        list(&self.user_data.join("reshade/logs"))
            .flat_map(|profile| list(&profile.path()).collect::<Vec<_>>())
            .filter(|log| log.path().extension().is_some_and(|e| e == "log"))
            .any(|log| first_part(&log.path()).is_some_and(|text| text.contains(&into)))
    }
}

fn first_part(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(64 << 10)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Betas count: there is no other release yet.
pub fn latest(cache: &Path) -> Result<(String, web::Asset)> {
    newest(web::releases(cache, REPOSITORY)?)
        .ok_or_else(|| Error::format("The native ReShade has no release to download"))
}

fn newest(releases: Vec<web::Release>) -> Option<(String, web::Asset)> {
    releases.into_iter().find_map(|release| {
        let asset = release.assets.into_iter().find(|asset| {
            asset.name.starts_with("reshade-linux-vulkan-")
                && asset.name.ends_with("-x86_64.tar.xz")
        })?;
        Some((release.tag_name, asset))
    })
}

fn archive(cache: &Path) -> Result<(String, Vec<archive::Entry>)> {
    let (version, asset) = latest(cache)?;
    let sum = asset.sha256().ok_or_else(|| {
        Error::format("GitHub gives no checksum for the native ReShade, so it was not used")
    })?;
    let bytes = web::kept(cache, &asset.browser_download_url, Some(sum))?;
    Ok((version, archive::tar_xz(&bytes)?))
}

pub fn fetch(cache: &Path) -> Result<Package> {
    let (version, found) = archive(cache)?;
    Ok(Package {
        version,
        files: chosen(found)?,
    })
}

/// One file of the download, with the version it is of.
pub fn file(cache: &Path, name: &str) -> Result<(String, Vec<u8>)> {
    let (version, found) = archive(cache)?;
    let file = found.into_iter().find(|(path, _)| path == name);
    let (_, bytes) = file.ok_or_else(|| {
        Error::format(format!(
            "The native ReShade {version} does not come with {name}"
        ))
    })?;
    Ok((version, bytes))
}

const LONGEST_NAME: usize = 96;

fn cut(name: &mut String, most: usize) {
    let mut end = most.min(name.len());
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name.truncate(end);
}

/// A name as the native ReShade makes a folder's of it (`game_identity.cpp`).
fn plain(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        let c = match c.is_ascii() && !c.is_ascii_alphanumeric() && c != '-' {
            true => '_',
            false => c,
        };
        if c != '_' || !out.ends_with('_') {
            out.push(c);
        }
    }
    let mut out = out.trim_matches('_').to_string();
    if out.is_empty() {
        out = "application".into();
    }
    cut(&mut out, LONGEST_NAME);
    out
}

/// The folder of a game's settings: the profile's, or the one ReShade gives a Steam game.
pub fn profile_folder(user_data: &Path, profile: Option<&str>, root: &Path, app: &str) -> PathBuf {
    let name = match profile {
        Some(profile) => plain(profile),
        None => {
            let folder = root.file_name().unwrap_or_default().to_string_lossy();
            let mut folder = plain(&folder);
            cut(&mut folder, LONGEST_NAME - app.len() - 1);
            format!("{folder}-{app}")
        }
    };
    user_data.join("reshade/configurations").join(name)
}

/// The installer script is left out, and the add-ons, which are installed for each game.
fn chosen(found: Vec<archive::Entry>) -> Result<Vec<Payload>> {
    let mut files = Vec::new();
    for (name, contents) in found {
        let rule = match name.as_str() {
            LIBRARY => Rule::Owned,
            LAYER => {
                check_layer(&contents)?;
                Rule::Owned
            }
            name if name.starts_with(SHADERS) => Rule::Seed,
            _ => continue,
        };
        files.push(Payload::new(name, contents, rule));
    }
    for needed in [LIBRARY, LAYER] {
        if !files.iter().any(|f| f.path == needed) {
            return Err(Error::format(format!(
                "{needed} is missing from the native ReShade's download"
            )));
        }
    }
    Ok(files)
}

/// One without its switch would load in every Vulkan program on the computer.
fn check_layer(contents: &[u8]) -> Result<()> {
    let read: serde_json::Value = serde_json::from_slice(contents).unwrap_or_default();
    let layer = &read["layer"];
    let expected = layer["name"] == LAYER_NAME
        && layer["library_path"] == LIBRARY_FROM_LAYER
        && layer["enable_environment"]["RESHADE_ENABLE"] == "1";
    match expected {
        true => Ok(()),
        false => Err(Error::format(
            "The native ReShade's layer is not the one Parasol knows, so it was not installed",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::games::steam::tests::put;
    use super::*;

    const GOOD: &str = r#"{"layer": {"name": "VK_LAYER_reshade", "library_path": "../../../lib/reshade/ReShade64.so", "enable_environment": {"RESHADE_ENABLE": "1"}}}"#;

    fn package(version: &str) -> Package {
        let found = [
            (LIBRARY, version),
            (LAYER, GOOD),
            ("share/reshade/reshade-shaders/Shaders/a.fx", "fx"),
            ("install.sh", "rm"),
        ];
        let found = found
            .map(|(name, text)| (name.to_string(), text.into()))
            .to_vec();
        Package {
            version: version.into(),
            files: chosen(found).unwrap(),
        }
    }

    fn runtime(home: &Path, sandbox: &Sandbox) -> Runtime {
        let dirs = Dirs::under(home);
        let mut runtime = Runtime::of(sandbox, &dirs);
        runtime.others.clear();
        runtime
    }

    #[test]
    fn it_is_installed_where_each_launcher_looks() {
        for (sandbox, data) in [
            (Sandbox::None, ".local/share"),
            (
                Sandbox::Flatpak("com.valvesoftware.Steam".into()),
                ".var/app/com.valvesoftware.Steam/.local/share",
            ),
            (
                Sandbox::Flatpak("net.rpcs3.RPCS3".into()),
                ".var/app/net.rpcs3.RPCS3/data",
            ),
            (Sandbox::Snap, "snap/steam/common/.local/share"),
        ] {
            let home = tempfile::tempdir().unwrap();
            let runtime = runtime(home.path(), &sandbox);
            assert_eq!(runtime.status().unwrap(), Status::Missing);
            runtime.install(&package("v1")).unwrap();
            assert_eq!(runtime.status().unwrap(), Status::Installed("v1".into()));
            let layer = home.path().join(data).join("vulkan/implicit_layer.d");
            assert!(layer.join("ReShade64.json").is_file());
            assert!(layer.join(LIBRARY_FROM_LAYER).is_file(), "{sandbox:?}");

            runtime.install(&package("v2")).unwrap();
            assert_eq!(runtime.status().unwrap(), Status::Installed("v2".into()));
            runtime.remove().unwrap();
            assert_eq!(runtime.status().unwrap(), Status::Missing);
        }
    }

    #[test]
    fn one_the_user_installed_is_left_alone() {
        let home = tempfile::tempdir().unwrap();
        let runtime = runtime(home.path(), &Sandbox::None);
        let library = home.path().join(".local").join(LIBRARY);
        put(library.clone(), "theirs");
        assert_eq!(runtime.status().unwrap(), Status::Theirs(library.clone()));
        let layer = home.path().join(".local").join(LAYER);
        put(layer.clone(), GOOD);
        assert_eq!(runtime.status().unwrap(), Status::Theirs(layer));
        assert!(runtime.install(&package("v1")).is_err());
        assert_eq!(std::fs::read_to_string(library).unwrap(), "theirs");
    }

    #[test]
    fn a_games_settings_are_where_reshade_puts_them() {
        let of = |profile, root: &str| {
            let at = profile_folder(Path::new("/d"), profile, Path::new(root), "228280");
            at.strip_prefix("/d/reshade/configurations")
                .unwrap()
                .display()
                .to_string()
        };
        // As on a computer where it ran.
        assert_eq!(
            of(None, "/s/common/Baldur's Gate Enhanced Edition"),
            "Baldur_s_Gate_Enhanced_Edition-228280"
        );
        assert_eq!(of(Some("Demon's Souls (USA)"), "/x"), "Demon_s_Souls_USA");
        assert_eq!(of(Some("--Pokémon"), "/x"), "--Pokémon");
        assert_eq!(of(Some("()"), "/x"), "application");
        assert_eq!(of(None, &"é".repeat(80)).len(), 96 - 1);
    }

    #[test]
    fn a_damaged_copy_is_repaired() {
        let home = tempfile::tempdir().unwrap();
        let runtime = runtime(home.path(), &Sandbox::None);
        runtime.install(&package("v1")).unwrap();
        std::fs::remove_file(home.path().join(".local").join(LIBRARY)).unwrap();
        assert_eq!(runtime.status().unwrap(), Status::Damaged);
        runtime.install(&package("v1")).unwrap();
        assert_eq!(runtime.status().unwrap(), Status::Installed("v1".into()));
    }

    #[test]
    fn a_layer_that_would_always_load_is_refused() {
        let always = GOOD.replace("enable_environment", "other");
        for layer in [always.as_str(), "", "{}"] {
            assert!(check_layer(layer.as_bytes()).is_err());
        }
    }

    #[test]
    fn its_log_tells_where_it_loaded() {
        let home = tempfile::tempdir().unwrap();
        let runtime = runtime(home.path(), &Sandbox::None);
        put(
            home.path()
                .join(".local/share/reshade/logs/Game-1/ReShade.log"),
            "Initializing ReShade version '6.8' loaded from '/l' into '/games/a/game' ...",
        );
        assert!(runtime.has_loaded_in(Path::new("/games/a/game")));
        assert!(!runtime.has_loaded_in(Path::new("/games/b/game")));
    }
}
