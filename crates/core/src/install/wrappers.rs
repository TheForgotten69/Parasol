//! DLLs a game takes for the system's own: Lilium's DXVK, which draws older games in HDR, a loader
//! of `.asi` mods, and whatever the user has.

use super::folder::Folder;
use super::shaders::Setup;
use super::windows::{checked, only};
use super::{Component, Package, Payload, Rule};
use crate::base::error::{Error, Result};
use crate::base::pe::{self, Api, Arch};
use crate::base::{archive, files, ini, web};
use std::path::Path;

pub const DXVK: &str = "https://api.github.com/repos/EndlesslyFlowering/dxvk/releases/latest";
pub const ASI_LOADER: &str =
    "https://api.github.com/repos/ThirteenAG/Ultimate-ASI-Loader/releases/latest";
const DXVK_CONF: &str = "dxvk.conf";

/// How much of a game Lilium's DXVK turns to HDR, as its settings files are numbered. The last is
/// for DirectX 10 and 11 only.
pub const LEVELS: [&str; 7] = [
    "Safest",
    "2nd Safest",
    "Slightly Unsafe",
    "Unsafer",
    "Even Unsafer",
    "Experimental",
    "Fully Experimental",
];

fn is_old(api: Api) -> bool {
    matches!(api, Api::Dx8 | Api::Dx9)
}

/// How many of them a game has.
pub fn levels(api: Option<Api>) -> usize {
    match api.is_some_and(is_old) {
        true => LEVELS.len() - 1,
        false => LEVELS.len(),
    }
}

/// The DLL ReShade must be loaded by, and what it hands on to in turn.
pub fn chain(api: Option<Api>) -> Result<(&'static str, &'static str)> {
    match api {
        Some(Api::Dx8 | Api::Dx9) => Ok(("d3d9.dll", "dxvk_d3d9.dll")),
        Some(Api::Dx10 | Api::Dx11) => Ok(("dxgi.dll", "dxvk_dxgi.dll")),
        Some(_) => Err(Error::refused("It supports DirectX 8 to 11 games")),
        None => Err(Error::refused(
            "First choose the graphics API this game uses",
        )),
    }
}

pub fn fetch_dxvk(cache: &Path, api: Api, arch: Arch, level: usize) -> Result<Package> {
    let release = web::release_at(cache, DXVK)?;
    let mut assets = release.assets.iter();
    let asset = assets
        .find(|a| a.name.ends_with(".7z") && !a.name.contains("gplasync"))
        .ok_or_else(|| Error::format("No release of DXVK by Lilium is available to download"))?;
    let bytes = web::kept(cache, &asset.browser_download_url, asset.sha256())?;
    let found = archive::seven_zip(&bytes, |name| {
        name.ends_with(".conf") || name.starts_with("normal/")
    })?;
    Ok(Package {
        version: release.tag_name,
        files: dxvk_files(&found, api, arch, level)?,
    })
}

fn dxvk_files(
    found: &[archive::Entry],
    api: Api,
    arch: Arch,
    level: usize,
) -> Result<Vec<Payload>> {
    let one = |is_it: &dyn Fn(&str) -> bool, what: &str| {
        let found = found.iter().filter(|(name, _)| is_it(name));
        only(found.cloned().collect(), what)
    };
    let bits = if arch == Arch::X86 { "x32" } else { "x64" };
    let (_, chained) = chain(Some(api))?;
    let dlls: &[(&str, &str)] = match api {
        Api::Dx8 | Api::Dx9 => &[("d3d9.dll", chained)],
        Api::Dx10 => &[
            ("dxgi.dll", chained),
            ("d3d11.dll", "d3d11.dll"),
            ("d3d10core.dll", "d3d10core.dll"),
        ],
        _ => &[("dxgi.dll", chained), ("d3d11.dll", "d3d11.dll")],
    };
    let mut out = Vec::new();
    for (dll, to) in dlls {
        let at = format!("normal/{bits}/{dll}");
        let contents = checked(dll, one(&|name| name == at, dll)?, arch)?;
        out.push(Payload::new(*to, contents, Rule::Owned));
    }
    let of = match is_old(api) {
        true => "d3d9",
        false => "d3d11_and_d3d10",
    };
    let level = level.min(levels(Some(api)) - 1);
    let start = format!("dxvk_{of}_{level}_");
    let conf = one(&|name| name.starts_with(&start), DXVK_CONF)?;
    out.push(Payload::new(DXVK_CONF, conf, Rule::Seed));
    Ok(out)
}

/// Puts DXVK behind ReShade, which is there already. `is_new_level` writes its settings anew.
pub fn place_dxvk(
    folder: &Folder,
    mut package: Package,
    api: Option<Api>,
    is_new_level: bool,
    replace: bool,
) -> Result<()> {
    if is_new_level {
        for file in &mut package.files {
            if file.path == DXVK_CONF {
                file.rule = Rule::Swapped;
            }
        }
    }
    let (_, chained) = chain(api)?;
    folder.install(&Component::Dxvk, &package, replace, None)?;
    set_chain(folder, Some(chained))
}

/// `[PROXY]` has ReShade take what it passes on from another DLL than the system's.
pub fn set_chain(folder: &Folder, to: Option<&str>) -> Result<()> {
    let setup = Setup::windows(folder.root());
    let before = setup.ini();
    let after = ini::set(
        &before,
        "PROXY",
        "EnableProxyLibrary",
        to.is_some().then_some("1"),
    );
    let after = ini::set(&after, "PROXY", "ProxyLibrary", to);
    match before == after {
        true => Ok(()),
        false => setup.write(&after),
    }
}

/// The names the loader goes by, the ones that disturb a game least first.
const LOADER_NAMES: [&str; 4] = ["version.dll", "winmm.dll", "winhttp.dll", "dinput8.dll"];
const ASI: &str = ".asi";
/// Where the loader looks beside the game's own folder.
const ASI_FOLDER: &str = "scripts";

/// The names of Windows' own DLLs that games load from their folder first.
pub const NAMES: [&str; 8] = [
    "dxgi.dll",
    "d3d11.dll",
    "d3d12.dll",
    "d3d9.dll",
    "dinput8.dll",
    "version.dll",
    "winmm.dll",
    "dbghelp.dll",
];

pub fn fetch_asi_loader(cache: &Path, folder: &Folder, arch: Arch) -> Result<Package> {
    let name = match arch {
        Arch::X86 => "Ultimate-ASI-Loader-NoPDB.zip",
        Arch::X64 => "Ultimate-ASI-Loader-NoPDB_x64.zip",
    };
    let release = web::release_at(cache, ASI_LOADER)?;
    let mut assets = release.assets.iter();
    let asset = assets
        .find(|a| a.name == name)
        .ok_or_else(|| Error::format("No ASI loader release is available to download"))?;
    let bytes = web::kept(cache, &asset.browser_download_url, asset.sha256())?;
    let dll = only(archive::zip(&bytes, |name| name == "dinput8.dll")?, name)?;
    Ok(Package {
        version: release.tag_name,
        files: vec![Payload::new(
            free_name(folder)?,
            checked(name, dll, arch)?,
            Rule::Owned,
        )],
    })
}

/// The one it has, or the first that no other file has.
fn free_name(folder: &Folder) -> Result<String> {
    if let Some(now) = folder.files_of(&Component::AsiLoader)?.pop() {
        return Ok(now);
    }
    let is_free = |name: &&str| files::resolve(folder.root(), name).is_ok_and(|at| !at.exists());
    let free = LOADER_NAMES.into_iter().find(is_free);
    free.map(String::from).ok_or_else(|| {
        Error::refused(
            "Other mods already use all the file names the ASI loader \
                                       can use",
        )
    })
}

pub fn is_asi(path: &Path) -> bool {
    path.extension()
        .is_some_and(|end| end.eq_ignore_ascii_case("asi"))
}

/// A DLL or `.asi` mod of the user's; `name` is what the game is to know a DLL by, if not by its
/// own.
pub fn own(path: &Path, name: Option<&str>, arch: Arch) -> Result<(Component, Package)> {
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    let is_dll = file.to_ascii_lowercase().ends_with(".dll");
    if !is_dll && !is_asi(path) {
        return Err(Error::refused(format!(
            "{file} does not end in .dll or {ASI}"
        )));
    }
    let bytes = files::read(path)?;
    if pe::arch(&bytes) != Some(arch) {
        let bits = if arch == Arch::X86 { 32 } else { 64 };
        return Err(Error::refused(format!(
            "{file} is not a Windows library for this {bits}-bit game"
        )));
    }
    let name = match is_dll {
        true => name.unwrap_or(&file).to_string(),
        false => file.into_owned(),
    };
    let to = match is_dll {
        true => name.clone(),
        false => format!("{ASI_FOLDER}/{name}"),
    };
    let version = pe::version(path).filter(|version| version != "0.0.0");
    let version = version.unwrap_or_else(|| format!("file {}", &files::sha256(&bytes)[..8]));
    let package = Package {
        version,
        files: vec![Payload::new(to, bytes, Rule::Owned)],
    };
    Ok((Component::Dll(name), package))
}

/// Of all here, the DLLs Wine must take from the game's folder over its own, without `.dll`.
pub fn dlls<'a>(
    folder: &Folder,
    installed: impl Iterator<Item = &'a Component>,
) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for component in installed {
        if matches!(
            component,
            Component::Dxvk | Component::AsiLoader | Component::Dll(_)
        ) {
            let files = folder.files_of(component)?;
            // Those behind ReShade are asked for by their path.
            let files = files.iter().filter(|file| !file.starts_with("dxvk_"));
            out.extend(
                files.filter(|file| !file.contains('/')).filter_map(|file| {
                    Some(file.to_ascii_lowercase().strip_suffix(".dll")?.into())
                }),
            );
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::windows;
    use super::*;
    use crate::base::pe::tests::made_up;

    fn archive() -> Vec<archive::Entry> {
        let mut out: Vec<archive::Entry> = Vec::new();
        for (bits, arch) in [("x32", Arch::X86), ("x64", Arch::X64)] {
            for dll in ["dxgi", "d3d8", "d3d9", "d3d10core", "d3d11"] {
                let name = format!("normal/{bits}/{dll}.dll");
                out.push((name, made_up(arch, &[], &[])));
            }
        }
        for level in 0..7 {
            let name = format!("dxvk_d3d11_and_d3d10_{level}_x.conf");
            out.push((name, format!("new {level}").into()));
        }
        for level in 0..6 {
            let name = format!("dxvk_d3d9_{level}_x.conf");
            out.push((name, format!("old {level}").into()));
        }
        out
    }

    fn package(api: Api, level: usize) -> Package {
        Package {
            version: "1".into(),
            files: dxvk_files(&archive(), api, Arch::X64, level).unwrap(),
        }
    }

    fn with_reshade(name: &str) -> (tempfile::TempDir, Folder) {
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::of_game(dir.path());
        let reshade = Package {
            version: "1".into(),
            files: vec![
                Payload::new("ReShade64.dll", "reshade", Rule::Owned),
                Payload::new("ReShade.ini", "[GENERAL]\r\nA=1\r\n", Rule::Seed),
            ],
        };
        windows::place_reshade(&folder, reshade, name, false).unwrap();
        (dir, folder)
    }

    #[test]
    fn dxvk_goes_behind_reshade_and_out_again() {
        let (dir, folder) = with_reshade("dxgi.dll");
        let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
        let api = Some(Api::Dx11);
        let before = read("ReShade.ini");
        place_dxvk(&folder, package(Api::Dx11, 1), api, false, false).unwrap();
        assert_eq!(read("dxgi.dll"), "reshade");
        assert!(dir.path().join("dxvk_dxgi.dll").is_file());
        assert_eq!(read("dxvk.conf"), "new 1");
        let ini = read("ReShade.ini");
        let set = ini::get(&ini, "PROXY", "ProxyLibrary");
        assert_eq!(set.as_deref(), Some("dxvk_dxgi.dll"));
        assert_eq!(
            dlls(&folder, folder.installed().unwrap().keys()).unwrap(),
            ["d3d11"]
        );

        // An update leaves the settings, and another level writes them.
        std::fs::write(dir.path().join("dxvk.conf"), "mine").unwrap();
        place_dxvk(&folder, package(Api::Dx11, 1), api, false, false).unwrap();
        assert_eq!(read("dxvk.conf"), "mine");
        place_dxvk(&folder, package(Api::Dx11, 9), api, true, false).unwrap();
        assert_eq!(read("dxvk.conf"), "new 6");

        let refused = windows::remove(&folder, &Component::ReShade).unwrap_err();
        assert!(refused.to_string().contains("DXVK"), "{refused}");
        windows::remove(&folder, &Component::Dxvk).unwrap();
        assert!(!dir.path().join("d3d11.dll").exists());
        assert!(!read("ReShade.ini").contains("dxvk"));
        assert!(before.contains("A=1") && read("ReShade.ini").contains("A=1"));
    }

    #[test]
    fn older_games_have_their_own_dlls_and_levels() {
        let names = |api, arch| {
            let files = dxvk_files(&archive(), api, arch, 6).unwrap();
            let conf = String::from_utf8(files.last().unwrap().contents.clone()).unwrap();
            let names: Vec<_> = files.into_iter().map(|file| file.path).collect();
            (names.join(" "), conf)
        };
        let old = ("dxvk_d3d9.dll dxvk.conf".to_string(), "old 5".to_string());
        assert_eq!(names(Api::Dx9, Arch::X86), old);
        assert_eq!(names(Api::Dx8, Arch::X64), old);
        let ten = "dxvk_dxgi.dll d3d11.dll d3d10core.dll dxvk.conf";
        assert_eq!(names(Api::Dx10, Arch::X64).0, ten);
        assert!(chain(Some(Api::Dx12)).is_err() && chain(None).is_err());
    }

    #[test]
    fn the_users_own_files_are_put_where_they_load() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        std::fs::write(at("SpecialK64.dll"), made_up(Arch::X64, &[], &[])).unwrap();
        std::fs::write(at("fix.asi"), made_up(Arch::X64, &[], &[])).unwrap();
        std::fs::create_dir(at("game")).unwrap();
        std::fs::write(at("game/version.dll"), "the game's").unwrap();
        let folder = Folder::of_game(&at("game"));
        let (component, package) = own(&at("SpecialK64.dll"), Some("dxgi.dll"), Arch::X64).unwrap();
        assert_eq!(component, Component::Dll("dxgi.dll".into()));
        folder.install(&component, &package, false, None).unwrap();
        let (mod_of, package) = own(&at("fix.asi"), Some("dxgi.dll"), Arch::X64).unwrap();
        assert_eq!(mod_of, Component::Dll("fix.asi".into()));
        folder.install(&mod_of, &package, false, None).unwrap();
        assert!(at("game/scripts/fix.asi").is_file());
        assert_eq!(free_name(&folder).unwrap(), "winmm.dll");
        assert_eq!(
            dlls(&folder, folder.installed().unwrap().keys()).unwrap(),
            ["dxgi"]
        );
        folder.remove(&component).unwrap();
        folder.remove(&mod_of).unwrap();
        assert!(!at("game/scripts").exists());
        assert!(own(&at("SpecialK64.dll"), None, Arch::X86).is_err());
        assert!(own(&at("game/readme.txt"), None, Arch::X64).is_err());
    }
}
