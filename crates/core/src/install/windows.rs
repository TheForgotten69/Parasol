//! ReShade, RenoDX and OptiScaler as Windows DLLs beside a game's program.

use super::folder::Folder;
use super::{Component, Package, Payload, Rule};
use crate::base::error::{Error, Result};
use crate::base::pe::{self, Api, Arch};
use crate::base::{archive, web};
use std::path::Path;

const RESHADE: &str = "https://reshade.me";
/// Microsoft's shader compiler as Mozilla ships it: Wine's own does not compile ReShade's
/// effects, and Microsoft offers no download of the DLL alone.
const COMPILER: &str = "https://download-installer.cdn.mozilla.net/pub/firefox/releases/62.0.3";
const COMPILER_X86: &str = "d6edb4ff0a713f417ebd19baedfe07527c6e45e84a6c73ed8c66a33377cc0aca";
const COMPILER_X64: &str = "721977f36c008af2b637aedd3f1b529f3cfed6feb10f68ebe17469acb1934986";
const SHADERS: &str = "https://github.com/crosire/reshade-shaders/archive/refs/heads/slim.zip";

/// The name OptiScaler looks for beside itself (`LoadReshade`).
const BESIDE_OPTISCALER: &str = "ReShade64.dll";
const COMPILER_DLL: &str = "d3dcompiler_47.dll";
const OPTISCALER_INI: &str = "OptiScaler.ini";

const RESHADE_INI: &str = "[GENERAL]\r
EffectSearchPaths=.\\reshade-shaders\\Shaders\\**\r
TextureSearchPaths=.\\reshade-shaders\\Textures\\**\r
PresetPath=.\\ReShadePreset.ini\r
";

/// The DLL a game loads ReShade by.
pub fn proxy(api: Option<Api>) -> Result<&'static str> {
    match api {
        Some(Api::Dx9) => Ok("d3d9.dll"),
        Some(Api::Dx10 | Api::Dx11 | Api::Dx12) => Ok("dxgi.dll"),
        Some(Api::OpenGl) => Ok("opengl32.dll"),
        Some(Api::Dx8) => Err(Error::refused("ReShade does not support DirectX 8")),
        Some(Api::Vulkan) => Err(Error::refused(
            "The Windows ReShade does not load in Vulkan games run through Proton. If the game \
             also has a DirectX mode, choose that",
        )),
        None => Err(Error::refused(
            "Choose the graphics API this game uses first",
        )),
    }
}

fn checked(name: &str, contents: Vec<u8>, arch: Arch) -> Result<Vec<u8>> {
    match pe::arch(&contents) == Some(arch) {
        true => Ok(contents),
        false => Err(Error::format(format!(
            "{name} is not the Windows library it should be"
        ))),
    }
}

fn only(mut found: Vec<archive::Entry>, name: &str) -> Result<Vec<u8>> {
    match (found.pop(), found.is_empty()) {
        (Some((_, contents)), true) => Ok(contents),
        _ => Err(Error::format(format!(
            "{name} is missing from its download"
        ))),
    }
}

pub fn latest_reshade() -> Result<String> {
    let page = web::text(&format!("{RESHADE}/"))?;
    version_in(&page)
        .map(String::from)
        .ok_or_else(|| Error::format("reshade.me does not show a version with add-on support"))
}

fn version_in(page: &str) -> Option<&str> {
    page.split("/downloads/ReShade_Setup_")
        .skip(1)
        .find_map(|rest| {
            let (version, _) = rest.split_once("_Addon.exe")?;
            let plain =
                !version.is_empty() && version.bytes().all(|b| b.is_ascii_digit() || b == b'.');
            plain.then_some(version)
        })
}

/// The first file is ReShade itself, whose name `place_reshade` gives.
pub fn fetch_reshade(cache: &Path, arch: Arch) -> Result<Package> {
    let version = latest_reshade()?;
    let url = format!("{RESHADE}/downloads/ReShade_Setup_{version}_Addon.exe");
    let installer = web::kept(cache, &url, None)?;
    let (dll, bits, sum) = match arch {
        Arch::X86 => ("ReShade32.dll", 32, COMPILER_X86),
        Arch::X64 => ("ReShade64.dll", 64, COMPILER_X64),
    };
    let reshade = only(archive::zip(&installer, |name| name == dll)?, dll)?;
    let firefox = format!("{COMPILER}/win{bits}/ach/Firefox%20Setup%2062.0.3.exe");
    let firefox = web::kept(cache, &firefox, Some(sum))?;
    let compiler = archive::seven_zip(&firefox, |name| name == "core/d3dcompiler_47.dll")?;
    let compiler = only(compiler, COMPILER_DLL)?;
    let mut files = vec![
        Payload::new(dll, checked(dll, reshade, arch)?, Rule::Owned),
        Payload::new(
            COMPILER_DLL,
            checked(COMPILER_DLL, compiler, arch)?,
            Rule::KeepExisting,
        ),
        Payload::new("ReShade.ini", RESHADE_INI, Rule::Seed),
    ];
    let wanted = |name: &str| name.contains("/Shaders/") || name.contains("/Textures/");
    let shaders = archive::zip(&web::bytes(SHADERS)?, wanted)?;
    files.extend(shaders.into_iter().filter_map(|(name, contents)| {
        let (_, inside) = name.split_once('/')?;
        Some(Payload::new(
            format!("reshade-shaders/{inside}"),
            contents,
            Rule::Seed,
        ))
    }));
    Ok(Package { version, files })
}

pub fn place_reshade(folder: &Folder, package: Package, proxy: &str, replace: bool) -> Result<()> {
    let mut package = package;
    let beside = folder.installed()?.contains_key(&Component::OptiScaler);
    let reshade = package
        .files
        .first_mut()
        .ok_or_else(|| Error::format("ReShade is missing from its download"))?;
    reshade.path = if beside { BESIDE_OPTISCALER } else { proxy }.into();
    folder.install(Component::ReShade, &package, replace, Some(proxy))
}

pub fn fetch_renodx(url: &str, arch: Arch) -> Result<Package> {
    let name = url.rsplit('/').next().unwrap_or_default();
    let ending = match arch {
        Arch::X86 => ".addon32",
        Arch::X64 => ".addon64",
    };
    if !name.starts_with("renodx") || !name.ends_with(ending) || name.contains('%') {
        return Err(Error::refused(format!(
            "This mod has no direct download for this game: {url}"
        )));
    }
    let addon = checked(name, web::bytes(url)?, arch)?;
    // The snapshots carry no version: their checksum tells one from the next.
    let version = format!("snapshot {}", &crate::base::files::sha256(&addon)[..8]);
    Ok(Package {
        version,
        files: vec![Payload::new(name, addon, Rule::Owned)],
    })
}

pub fn latest_optiscaler() -> Result<(String, web::Asset)> {
    web::releases("optiscaler/OptiScaler")?
        .into_iter()
        .filter(|release| !release.prerelease)
        .find_map(|release| {
            let asset = release
                .assets
                .into_iter()
                .find(|a| a.name.ends_with(".7z"))?;
            Some((release.tag_name, asset))
        })
        .ok_or_else(|| Error::format("OptiScaler has no release to download"))
}

/// The DLL OptiScaler is loaded by.
pub fn optiscaler_proxy(api: Option<Api>) -> Result<&'static str> {
    match api {
        Some(Api::Dx11 | Api::Dx12) => Ok("dxgi.dll"),
        Some(Api::Vulkan) => Ok("winmm.dll"),
        Some(_) => Err(Error::refused(
            "OptiScaler supports DirectX 11, DirectX 12 and Vulkan games only",
        )),
        None => Err(Error::refused(
            "Choose the graphics API this game uses first",
        )),
    }
}

pub fn fetch_optiscaler(cache: &Path, proxy: &str) -> Result<Package> {
    let (version, asset) = latest_optiscaler()?;
    let bytes = web::kept(cache, &asset.browser_download_url, asset.sha256())?;
    Ok(Package {
        version,
        files: optiscaler_files(archive::seven_zip(&bytes, is_for_the_game)?, proxy)?,
    })
}

/// The rest is licences, instructions and scripts that do what Parasol does.
fn is_for_the_game(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [".dll", ".ini", ".asi"]
        .iter()
        .any(|end| name.ends_with(end))
        && !name.starts_with("licenses/")
}

fn optiscaler_files(found: Vec<archive::Entry>, proxy: &str) -> Result<Vec<Payload>> {
    let mut files = Vec::new();
    let mut has_itself = false;
    for (name, contents) in found {
        if name.eq_ignore_ascii_case("OptiScaler.dll") {
            has_itself = true;
            let contents = checked(&name, contents, Arch::X64)?;
            files.push(Payload::new(proxy, contents, Rule::Owned));
        } else if name.eq_ignore_ascii_case(OPTISCALER_INI) {
            let text = String::from_utf8_lossy(&contents);
            files.push(Payload::new(name, loads_reshade(&text), Rule::Seed));
        } else {
            let rule = match name.to_ascii_lowercase().ends_with(".ini") {
                true => Rule::Seed,
                false => Rule::Owned,
            };
            files.push(Payload::new(name, contents, rule));
        }
    }
    match has_itself {
        true => Ok(files),
        false => Err(Error::format("OptiScaler.dll is missing from its download")),
    }
}

/// Switched on whether ReShade is there or not: without it OptiScaler goes on alone.
fn loads_reshade(ini: &str) -> String {
    let mut out = String::with_capacity(ini.len());
    for line in ini.split_inclusive('\n') {
        match line.trim_start().starts_with("LoadReshade=") {
            true => out.push_str("LoadReshade=true\r\n"),
            false => out.push_str(line),
        }
    }
    out
}

/// ReShade makes way when both want the same name, and OptiScaler loads it from beside itself.
pub fn place_optiscaler(folder: &Folder, package: &Package, replace: bool) -> Result<()> {
    let moved = move_reshade(folder, BESIDE_OPTISCALER)?;
    let placed = folder.install(Component::OptiScaler, package, replace, None);
    if placed.is_err() && moved && !folder.installed()?.contains_key(&Component::OptiScaler) {
        reshade_to_its_name(folder)?;
    }
    placed
}

pub fn remove(folder: &Folder, component: Component) -> Result<()> {
    let installed = folder.installed()?;
    if component == Component::ReShade && installed.contains_key(&Component::RenoDx) {
        return Err(Error::refused(
            "Remove RenoDX first: it is a ReShade add-on",
        ));
    }
    folder.remove(component)?;
    if component == Component::OptiScaler {
        reshade_to_its_name(folder)?;
    }
    Ok(())
}

fn reshade_to_its_name(folder: &Folder) -> Result<()> {
    if let Some(proxy) = folder.proxy()? {
        move_reshade(folder, &proxy)?;
    }
    Ok(())
}

fn move_reshade(folder: &Folder, to: &str) -> Result<bool> {
    let Some(proxy) = folder.proxy()? else {
        return Ok(false);
    };
    let files = folder.files_of(Component::ReShade)?;
    let names = [BESIDE_OPTISCALER, &proxy];
    let now = files
        .iter()
        .find(|f| names.iter().any(|name| f.eq_ignore_ascii_case(name)));
    match now {
        Some(now) if !now.eq_ignore_ascii_case(to) => {
            folder.rename(Component::ReShade, now, to)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// The DLLs Wine must take from the game's folder over its own, without `.dll`.
pub fn dlls(folder: &Folder) -> Result<Vec<String>> {
    let installed = folder.installed()?;
    let mut out: Vec<String> = Vec::new();
    if installed.contains_key(&Component::OptiScaler) {
        let files = folder.files_of(Component::OptiScaler)?;
        let own = files
            .iter()
            .filter(|f| ["dxgi.dll", "winmm.dll"].contains(&f.as_str()));
        out.extend(own.map(|f| f.trim_end_matches(".dll").to_string()));
    }
    if installed.contains_key(&Component::ReShade) {
        if !installed.contains_key(&Component::OptiScaler) {
            let proxy = folder.proxy()?;
            out.extend(proxy.map(|p| p.trim_end_matches(".dll").to_string()));
        }
        out.push("d3dcompiler_47".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::pe::tests::made_up;

    fn reshade() -> Package {
        Package {
            version: "6.9.1".into(),
            files: vec![Payload::new("ReShade64.dll", "reshade", Rule::Owned)],
        }
    }

    fn optiscaler() -> Package {
        let found = vec![
            ("OptiScaler.dll".into(), made_up(Arch::X64, &[], &[])),
            (
                "OptiScaler.ini".into(),
                b"[Plugins]\r\nLoadReshade=auto\r\nx=1\r\n".to_vec(),
            ),
            ("fakenvapi.dll".into(), b"dll".to_vec()),
        ];
        Package {
            version: "0.9".into(),
            files: optiscaler_files(found, "dxgi.dll").unwrap(),
        }
    }

    #[test]
    fn the_version_with_addons_is_read() {
        let page = "<a href=\"/downloads/ReShade_Setup_6.9.1.exe\"> <a href=\"/downloads/ReShade_Setup_6.9.1_Addon.exe\">";
        assert_eq!(version_in(page), Some("6.9.1"));
        assert_eq!(version_in("/downloads/ReShade_Setup_../x_Addon.exe"), None);
    }

    #[test]
    fn reshade_and_optiscaler_share_a_game_in_either_order() {
        for reshade_first in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let folder = Folder::of_game(dir.path());
            let at = |name: &str| dir.path().join(name).is_file();
            if reshade_first {
                place_reshade(&folder, reshade(), "dxgi.dll", false).unwrap();
                assert_eq!(dlls(&folder).unwrap(), ["dxgi", "d3dcompiler_47"]);
            }
            place_optiscaler(&folder, &optiscaler(), false).unwrap();
            if !reshade_first {
                assert_eq!(dlls(&folder).unwrap(), ["dxgi"]);
                place_reshade(&folder, reshade(), "dxgi.dll", false).unwrap();
            }
            assert!(at("dxgi.dll") && at("ReShade64.dll"));
            let ini = std::fs::read_to_string(dir.path().join("OptiScaler.ini")).unwrap();
            assert!(ini.contains("LoadReshade=true\r\nx=1"));
            assert_eq!(dlls(&folder).unwrap(), ["dxgi", "d3dcompiler_47"]);

            remove(&folder, Component::OptiScaler).unwrap();
            assert!(!at("ReShade64.dll"));
            let back = std::fs::read(dir.path().join("dxgi.dll")).unwrap();
            assert_eq!(back, b"reshade");
            remove(&folder, Component::ReShade).unwrap();
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        }
    }

    #[test]
    fn reshade_gets_its_name_back_when_optiscaler_fails() {
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::of_game(dir.path());
        place_reshade(&folder, reshade(), "dxgi.dll", false).unwrap();
        std::fs::write(dir.path().join("fakenvapi.dll"), "theirs").unwrap();
        assert!(place_optiscaler(&folder, &optiscaler(), false).is_err());
        assert_eq!(
            std::fs::read(dir.path().join("dxgi.dll")).unwrap(),
            b"reshade"
        );
    }

    #[test]
    fn reshade_stays_while_an_addon_needs_it() {
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::of_game(dir.path());
        place_reshade(&folder, reshade(), "d3d9.dll", false).unwrap();
        let addon = Package {
            version: "snapshot".into(),
            files: vec![Payload::new("renodx-a.addon64", "addon", Rule::Owned)],
        };
        folder
            .install(Component::RenoDx, &addon, false, None)
            .unwrap();
        assert!(remove(&folder, Component::ReShade).is_err());
        remove(&folder, Component::RenoDx).unwrap();
        remove(&folder, Component::ReShade).unwrap();
    }

    #[test]
    fn a_page_is_not_taken_for_an_addon() {
        for url in [
            "https://discord.gg/x",
            "https://a.b/renodx-x.zip",
            "https://a.b/x.addon64",
        ] {
            assert!(fetch_renodx(url, Arch::X64).is_err());
        }
    }
}
