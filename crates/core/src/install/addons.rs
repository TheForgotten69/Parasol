//! ReShade add-ons: beside a Windows game's program, or in a folder of its own for each profile
//! of the native ReShade.

use super::folder::Folder;
use super::shaders::{OWN_EFFECTS, Setup};
use super::{Component, OWN, Package, Payload, Rule, native};
use crate::base::error::{Error, Result};
use crate::base::pe::{self, Arch};
use crate::base::{archive, elf, files, ini, web};
use crate::sources::addons::{Addon, Platform, Source};
use std::path::{Path, PathBuf};

const PATH: (&str, &str) = ("ADDON", "AddonPath");
/// From the folder with the settings.
const OWN_FOLDER: &str = "addons";
const ENDINGS: [&str; 3] = [".addon64", ".addon32", ".addon"];

pub fn is_addon(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ENDINGS.iter().any(|end| name.ends_with(end))
}

/// What an add-on is built for, whatever it is called.
pub fn platform(contents: &[u8]) -> Option<(Platform, Arch)> {
    match elf::is_x86_64(contents) {
        true => Some((Platform::Native, Arch::X64)),
        false => pe::arch(contents).map(|arch| (Platform::Windows, arch)),
    }
}

fn check(name: &str, contents: &[u8], wanted: (Platform, Arch)) -> Result<()> {
    let bits = |arch| if arch == Arch::X86 { "32" } else { "64" };
    match platform(contents) {
        Some(found) if found == wanted => Ok(()),
        Some((Platform::Windows, _)) if wanted.0 == Platform::Native => Err(Error::refused(
            format!("{name} is a Windows add-on. This game is native, so it needs a Linux one"),
        )),
        Some((Platform::Native, _)) if wanted.0 == Platform::Windows => {
            Err(Error::refused(format!(
                "{name} is a Linux add-on. This game is a Windows one, so it needs a Windows one"
            )))
        }
        Some((_, arch)) => Err(Error::refused(format!(
            "{name} is for {}-bit games, and this one is {}-bit",
            bits(arch),
            bits(wanted.1)
        ))),
        None => Err(Error::refused(format!("{name} is not a ReShade add-on"))),
    }
}

/// The add-on for a game, of a release that has one for each kind.
fn asset(release: &web::Release, arch: Arch, has_effects: bool) -> Option<&web::Asset> {
    let (own, other) = match arch {
        Arch::X64 => (".addon64", "32"),
        Arch::X86 => (".addon32", "64"),
    };
    let ends = |end: &'static str| {
        let mut assets = release.assets.iter();
        assets.find(move |a| {
            let name = a.name.to_ascii_lowercase();
            name.ends_with(end) && !name.trim_end_matches(end).ends_with(other)
        })
    };
    let zip = ends(".zip");
    // The add-on alone would lack its effects.
    zip.filter(|_| has_effects)
        .or_else(|| ends(own))
        .or_else(|| ends(".addon"))
        .or(zip)
}

pub fn fetch(cache: &Path, addon: &Addon, arch: Arch) -> Result<Package> {
    let missing = || Error::refused(format!("{} has no download for this game", addon.name));
    let (name, version, bytes) = match &addon.source {
        Source::Runtime(file) => {
            let (version, bytes) = native::file(cache, file)?;
            (file.clone(), version, bytes)
        }
        Source::Files { x86, x64 } => {
            let url = if arch == Arch::X86 { x86 } else { x64 };
            let url = url.as_ref().ok_or_else(missing)?;
            let bytes = web::bytes(url)?;
            let version = format!("snapshot {}", &files::sha256(&bytes)[..8]);
            (url.clone(), version, bytes)
        }
        Source::Release(url) => {
            let release = web::release_at(cache, url)?;
            let asset = asset(&release, arch, addon.has_effects).ok_or_else(missing)?;
            let bytes = web::bytes(&asset.browser_download_url)?;
            web::check(&asset.name, &bytes, asset.sha256())?;
            (asset.name.clone(), release.tag_name.clone(), bytes)
        }
    };
    let name = name.rsplit('/').next().unwrap_or(&name).to_string();
    let files = match name.to_ascii_lowercase().ends_with(".zip") {
        true => unpacked(addon, &bytes, arch)?,
        false => {
            check(&name, &bytes, (addon.platform, arch))?;
            vec![Payload::new(name, bytes, Rule::Owned)]
        }
    };
    Ok(Package { version, files })
}

fn unpacked(addon: &Addon, bytes: &[u8], arch: Arch) -> Result<Vec<Payload>> {
    let wanted = (addon.platform, arch);
    let is_effect = |name: &str| {
        let name = name.to_ascii_lowercase();
        addon.has_effects && [".fx", ".fxh"].iter().any(|end| name.ends_with(end))
    };
    let is_preset = |name: &str| addon.has_effects && name.to_ascii_lowercase().ends_with(".ini");
    let found = archive::zip(bytes, |name| {
        is_addon(name) || is_effect(name) || is_preset(name)
    })?;
    let mut out: Vec<Payload> = Vec::new();
    for (path, contents) in found {
        let name = path.rsplit('/').next().unwrap_or(&path);
        let at = match is_addon(name) {
            true if platform(&contents) != Some(wanted) => continue,
            true => name.to_string(),
            false if is_preset(name) => name.to_string(),
            false => format!("{OWN_EFFECTS}/{}/{name}", addon.id),
        };
        if !out.iter().any(|file| file.path.eq_ignore_ascii_case(&at)) {
            let rule = if is_preset(name) {
                Rule::Seed
            } else {
                Rule::Owned
            };
            out.push(Payload::new(at, contents, rule));
        }
    }
    match out.iter().any(|file| is_addon(&file.path)) {
        true => Ok(out),
        false => Err(Error::refused(format!(
            "{} has no add-on for this game in its download",
            addon.name
        ))),
    }
}

/// A file the user has, as an add-on of its own.
pub fn own(path: &Path, wanted: (Platform, Arch)) -> Result<(Component, Package)> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if !is_addon(&name) {
        return Err(Error::refused(format!(
            "{name} does not end in .addon, .addon32 or .addon64"
        )));
    }
    let bytes = files::read(path)?;
    check(&name, &bytes, wanted)?;
    let id = ENDINGS
        .iter()
        .find_map(|end| name.strip_suffix(end))
        .unwrap_or(&name);
    let package = Package {
        version: format!("file {}", &files::sha256(&bytes)[..8]),
        files: vec![Payload::new(name.clone(), bytes, Rule::Owned)],
    };
    Ok((Component::Addon(format!("{OWN}{id}")), package))
}

/// The add-ons of one profile of the native ReShade. Until it has a folder of its own, the
/// profile loads those that every profile shares.
pub struct Profile<'a> {
    pub setup: &'a Setup,
    /// `XDG_DATA_HOME/reshade`.
    pub shared: PathBuf,
}

impl Profile<'_> {
    fn at(&self) -> PathBuf {
        self.setup.folder().join(OWN_FOLDER)
    }

    fn records(&self) -> Folder {
        Folder::of_game(self.setup.folder())
    }

    fn set_path(&self) -> Option<String> {
        ini::get(&self.setup.ini(), PATH.0, PATH.1).filter(|path| !path.is_empty())
    }

    fn is_own(path: &str) -> bool {
        path.trim_start_matches("./").trim_end_matches('/') == OWN_FOLDER
    }

    pub fn installed(&self) -> Result<Vec<(Component, String)>> {
        match self.setup.folder().is_dir() {
            true => Ok(self.records().installed()?.into_iter().collect()),
            false => Ok(Vec::new()),
        }
    }

    /// Those every profile shares, and whether this one loads them.
    pub fn shared(&self) -> Vec<(String, bool)> {
        let own = self.set_path().is_some();
        let entries = std::fs::read_dir(&self.shared).into_iter().flatten();
        let mut out: Vec<_> = entries
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| is_addon(name) && self.shared.join(name).is_file())
            .map(|name| {
                let on = !own || self.at().join(&name).exists();
                (name, on)
            })
            .collect();
        out.sort();
        out
    }

    /// Gives the profile its own folder, with a link to each shared add-on it loaded so far.
    fn separate(&self) -> Result<()> {
        match self.set_path() {
            Some(path) if Self::is_own(&path) => return Ok(()),
            Some(path) => {
                return Err(Error::refused(format!(
                    "This profile already takes its add-ons from {path}. Put them there, or clear \
                     AddonPath in {}",
                    self.setup.folder().join("ReShade.ini").display()
                )));
            }
            None => {}
        }
        let shared = self.shared();
        std::fs::create_dir_all(self.at()).map_err(|e| Error::file(&self.at(), e))?;
        for (name, _) in shared {
            self.link(&name)?;
        }
        let path = format!("./{OWN_FOLDER}");
        let ini = ini::set(&self.setup.ini(), PATH.0, PATH.1, Some(&path));
        self.setup.write(&ini)
    }

    fn link(&self, name: &str) -> Result<()> {
        let at = self.at().join(name);
        if std::fs::symlink_metadata(&at).is_ok() {
            return Ok(());
        }
        // It goes with the last add-on that was in it.
        std::fs::create_dir_all(self.at()).map_err(|e| Error::file(&self.at(), e))?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(self.shared.join(name), &at).map_err(|e| Error::file(&at, e))?;
        Ok(())
    }

    /// Back to the shared ones once nothing sets this profile apart.
    fn join_again(&self) -> Result<()> {
        let apart = !self.records().installed()?.is_empty()
            || self.shared().iter().any(|(_, on)| !on)
            || !self.set_path().is_some_and(|path| Self::is_own(&path));
        if apart {
            return Ok(());
        }
        for (name, _) in self.shared() {
            let at = self.at().join(name);
            if at.is_symlink() {
                files::remove(&at)?;
            }
        }
        // Fails while the user has files of their own there, and then the profile keeps it.
        let _ = std::fs::remove_dir(self.at());
        if !self.at().exists() {
            self.setup
                .write(&ini::set(&self.setup.ini(), PATH.0, PATH.1, None))?;
        }
        Ok(())
    }

    pub fn install(&self, component: &Component, package: &Package, replace: bool) -> Result<()> {
        self.separate()?;
        let mut package = package.clone();
        for file in package.files.iter_mut().filter(|f| is_addon(&f.path)) {
            file.path = format!("{OWN_FOLDER}/{}", file.path);
        }
        let installed = self.records().install(component, &package, replace, None);
        if installed.is_err() {
            self.join_again()?;
        }
        self.setup.search_own()?;
        installed
    }

    pub fn remove(&self, component: &Component) -> Result<()> {
        self.records().remove(component)?;
        self.setup.search_own()?;
        self.join_again()
    }

    pub fn switch_shared(&self, name: &str, on: bool) -> Result<()> {
        if !self.shared().iter().any(|(known, _)| known == name) {
            return Err(Error::refused(format!("{name} is not there any more")));
        }
        self.separate()?;
        let at = self.at().join(name);
        match on {
            true => self.link(name)?,
            false if at.is_symlink() => files::remove(&at)?,
            false => {
                return Err(Error::refused(format!(
                    "{} is a file, not Parasol's link: move it away yourself",
                    at.display()
                )));
            }
        }
        self.join_again()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::elf::tests::made_up as made_up_elf;
    use crate::base::pe::tests::made_up;

    #[test]
    fn the_file_tells_which_reshade_it_is_for() {
        let dir = tempfile::tempdir().unwrap();
        let put = |name: &str, contents: &[u8]| {
            let at = dir.path().join(name);
            std::fs::write(&at, contents).unwrap();
            at
        };
        let native = put("a.addon64", &made_up_elf());
        let windows = put("b.addon64", &made_up(Arch::X64, &[], &[]));
        let (elf, win) = (
            (Platform::Native, Arch::X64),
            (Platform::Windows, Arch::X64),
        );
        assert_eq!(
            own(&native, elf).unwrap().0,
            Component::Addon("own:a".into())
        );
        assert!(own(&windows, win).is_ok());
        let told = |found: Result<_>| found.map(|_: (Component, Package)| ()).unwrap_err();
        assert!(told(own(&windows, elf)).to_string().contains("is native"));
        assert!(told(own(&native, win)).to_string().contains("Linux add-on"));
        let small = put("c.addon32", &made_up(Arch::X86, &[], &[]));
        assert!(told(own(&small, win)).to_string().contains("32-bit"));
        assert!(own(&put("d.addon", b"text"), win).is_err());
        assert!(own(&put("d.dll", &made_up_elf()), elf).is_err());
    }

    #[test]
    fn a_release_gives_the_file_for_the_game() {
        let release = |names: &[&str]| web::Release {
            tag_name: "1".into(),
            draft: false,
            prerelease: false,
            assets: names
                .iter()
                .map(|name| web::Asset {
                    name: name.to_string(),
                    browser_download_url: String::new(),
                    digest: None,
                })
                .collect(),
        };
        let both = release(&["a.addon32", "a.addon64", "a.zip"]);
        assert_eq!(asset(&both, Arch::X86, false).unwrap().name, "a.addon32");
        assert_eq!(asset(&both, Arch::X64, false).unwrap().name, "a.addon64");
        assert_eq!(asset(&both, Arch::X64, true).unwrap().name, "a.zip");
        let zips = release(&["a-x32.zip", "a-x64.zip"]);
        assert_eq!(asset(&zips, Arch::X64, false).unwrap().name, "a-x64.zip");
        assert!(asset(&release(&["a.txt"]), Arch::X64, false).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn a_profile_keeps_what_it_shared_when_it_gets_its_own() {
        let home = tempfile::tempdir().unwrap();
        let data = home.path().join("data");
        let shared = data.join("reshade");
        std::fs::create_dir_all(&shared).unwrap();
        std::fs::write(shared.join("theirs.addon64"), made_up_elf()).unwrap();
        let at = shared.join("configurations/Game-1");
        let setup = Setup::native(&at, &data, &home.path().join("cache"));
        let before = setup.ini();
        let profile = Profile {
            setup: &setup,
            shared,
        };
        let on = |profile: &Profile| profile.shared()[0].1;
        assert!(on(&profile));

        let addon = Component::Addon("fps_limit".into());
        let package = Package {
            version: "1".into(),
            files: vec![
                Payload::new("fps_limit.addon64", made_up_elf(), Rule::Owned),
                Payload::new("reshade-shaders/Shaders/x/X.fx", "", Rule::Owned),
            ],
        };
        profile.install(&addon, &package, false).unwrap();
        assert!(setup.ini().contains(",./reshade-shaders/Shaders/**\n"));
        assert!(setup.has_own_effect("X.fx"));
        assert!(setup.ini().contains("[ADDON]\nAddonPath=./addons\n"));
        assert!(at.join("addons/fps_limit.addon64").is_file());
        assert!(at.join("addons/theirs.addon64").is_symlink() && on(&profile));

        profile.switch_shared("theirs.addon64", false).unwrap();
        assert!(!on(&profile));
        profile.remove(&addon).unwrap();
        assert!(!on(&profile), "still set apart by the one left out");
        profile.switch_shared("theirs.addon64", true).unwrap();
        assert!(on(&profile) && !at.join("addons").exists());
        assert_eq!(setup.ini(), before + "[ADDON]\n");
    }

    #[test]
    fn a_folder_the_user_set_is_left_alone() {
        let home = tempfile::tempdir().unwrap();
        let setup = Setup::native(home.path(), home.path(), home.path());
        setup.write("[ADDON]\nAddonPath=/theirs\n").unwrap();
        let profile = Profile {
            setup: &setup,
            shared: home.path().into(),
        };
        let package = Package {
            version: "1".into(),
            files: Vec::new(),
        };
        let done = profile.install(&Component::Addon("a".into()), &package, false);
        assert!(done.unwrap_err().to_string().contains("/theirs"));
    }
}
