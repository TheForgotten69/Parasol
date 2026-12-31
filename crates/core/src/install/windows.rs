//! ReShade, RenoDX, Luma, OptiScaler and RE Framework as Windows DLLs beside a game's program.

use super::folder::Folder;
use super::shaders::{RESHADE_INI, Setup};
use super::{Component, NIGHTLY, Package, Payload, Rule, optiscaler, wrappers};
use crate::base::error::{Error, Result};
use crate::base::pe::{self, Api, Arch};
use crate::base::{archive, files, web};
use crate::sources::luma;
use std::collections::BTreeMap;
use std::path::Path;

const RESHADE: &str = "https://reshade.me";
/// Microsoft's shader compiler as Mozilla ships it: Wine's own does not compile ReShade's
/// effects, and Microsoft offers no download of the DLL alone.
const COMPILER: &str = "https://download-installer.cdn.mozilla.net/pub/firefox/releases/62.0.3";
const COMPILER_X86: &str = "d6edb4ff0a713f417ebd19baedfe07527c6e45e84a6c73ed8c66a33377cc0aca";
const COMPILER_X64: &str = "721977f36c008af2b637aedd3f1b529f3cfed6feb10f68ebe17469acb1934986";

/// The name OptiScaler looks for beside itself (`LoadReshade`).
const BESIDE_OPTISCALER: &str = "ReShade64.dll";
const COMPILER_DLL: &str = "d3dcompiler_47.dll";
const LUMA_DLL: &str = "dxgi.dll";
/// Direct3D 9 on 11, which Luma needs in the older games it has mods for.
const DGVOODOO_DLL: &str = "d3d9.dll";
/// RHI's.
const DGVOODOO_CONF: &str = "[General]\r
OutputAPI = d3d11_fl11_0\r
\r
[DirectX]\r
DisableAndPassThru = false\r
VideoCard = geforce_9800_gt\r
VRAM = 1024\r
dgVoodooWatermark = false\r
";
const REFRAMEWORK_DLL: &str = "dinput8.dll";

/// Khronos' own loader, which loads layers where Wine's does not; it still draws through Wine's.
const LOADER: &str =
    "https://sdk.lunarg.com/sdk/download/1.4.341.0/windows/VulkanRT-X64-1.4.341.0-Components.zip";
const LOADER_SUM: &str = "20571dcc8292b80a47d68bbbfa4094d87044041f50f4e2e1f326a01e3732b226";
pub const LOADER_DLL: &str = "vulkan-1.dll";
/// Direct3D 8 on 9, by ReShade's author.
const D3D8TO9: &str = "https://api.github.com/repos/crosire/d3d8to9/releases/latest";
const D3D8_DLL: &str = "d3d8.dll";

/// The DLL a game loads ReShade by.
pub fn proxy(api: Option<Api>) -> Result<&'static str> {
    match api {
        Some(Api::Dx8 | Api::Dx9) => Ok("d3d9.dll"),
        Some(Api::Dx10 | Api::Dx11 | Api::Dx12) => Ok("dxgi.dll"),
        Some(Api::OpenGl) => Ok("opengl32.dll"),
        Some(Api::Vulkan) => Ok(LOADER_DLL),
        None => Err(Error::refused(
            "First choose the graphics API this game uses",
        )),
    }
}

pub(super) fn checked(name: &str, contents: Vec<u8>, arch: Arch) -> Result<Vec<u8>> {
    match pe::arch(&contents) == Some(arch) {
        true => Ok(contents),
        false => Err(Error::format(format!(
            "{name} is not the expected Windows library"
        ))),
    }
}

pub(super) fn only(mut found: Vec<archive::Entry>, name: &str) -> Result<Vec<u8>> {
    match (found.pop(), found.is_empty()) {
        (Some((_, contents)), true) => Ok(contents),
        _ => Err(Error::format(format!(
            "{name} is missing from the download"
        ))),
    }
}

pub fn latest_reshade() -> Result<String> {
    let page = web::text(&format!("{RESHADE}/"))?;
    version_in(&page)
        .map(String::from)
        .ok_or_else(|| Error::format("reshade.me does not list a version with add-on support"))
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

/// ReShade's description of itself for the Vulkan loader.
pub fn layer(arch: Arch) -> &'static str {
    match arch {
        Arch::X86 => "ReShade32.json",
        Arch::X64 => "ReShade64.json",
    }
}

/// What ReShade's own project builds after each change, as an archive anyone can have.
fn nightly_reshade(arch: Arch) -> Result<Vec<u8>> {
    let bits = if arch == Arch::X86 { 32 } else { 64 };
    let url = format!(
        "https://nightly.link/crosire/reshade/workflows/build/main/ReShade%20({bits}-bit).zip"
    );
    let dll = format!("ReShade{bits}.dll");
    let found = archive::zip(&web::bytes(&url)?, |name| name.ends_with(&dll))?;
    only(found, &dll)
}

/// The first file is ReShade itself, whose name `place_reshade` gives. `build` is the version
/// wanted over the newest.
pub fn fetch_reshade(
    cache: &Path,
    arch: Arch,
    api: Option<Api>,
    build: Option<&str>,
) -> Result<Package> {
    let is_nightly = build == Some(NIGHTLY);
    let mut version = match build {
        Some(number) if !is_nightly => {
            let is_plain = number.bytes().all(|b| b.is_ascii_digit() || b == b'.');
            if !is_plain {
                return Err(Error::refused(format!(
                    "{number} is not a version of ReShade"
                )));
            }
            number.to_string()
        }
        _ => latest_reshade()?,
    };
    let url = format!("{RESHADE}/downloads/ReShade_Setup_{version}_Addon.exe");
    let installer = web::kept(cache, &url, None)?;
    let dll = match arch {
        Arch::X86 => "ReShade32.dll",
        Arch::X64 => "ReShade64.dll",
    };
    let reshade = match is_nightly {
        true => {
            let built = nightly_reshade(arch)?;
            version = format!("{NIGHTLY} {}", &files::sha256(&built)[..8]);
            built
        }
        false => only(archive::zip(&installer, |name| name == dll)?, dll)?,
    };
    let mut files = vec![
        Payload::new(dll, checked(dll, reshade, arch)?, Rule::Owned),
        compiler(cache, arch)?,
        Payload::new("ReShade.ini", RESHADE_INI, Rule::Seed),
    ];
    match api {
        Some(Api::Dx8) => files.push(d3d8to9(cache, arch)?),
        Some(Api::Vulkan) => {
            let layer = layer(arch);
            let described = only(archive::zip(&installer, |name| name == layer)?, layer)?;
            files.push(Payload::new(layer, described, Rule::Owned));
            files.push(loader(cache, arch)?);
        }
        _ => {}
    }
    Ok(Package { version, files })
}

fn d3d8to9(cache: &Path, arch: Arch) -> Result<Payload> {
    let release = web::release_at(cache, D3D8TO9)?;
    let mut assets = release.assets.iter();
    let asset = assets
        .find(|a| a.name.eq_ignore_ascii_case(D3D8_DLL))
        .ok_or_else(|| Error::format("d3d8to9 has no release available for download"))?;
    let dll = web::kept(cache, &asset.browser_download_url, asset.sha256())?;
    let dll = checked(D3D8_DLL, dll, arch)?;
    Ok(Payload::new(D3D8_DLL, dll, Rule::Owned))
}

fn loader(cache: &Path, arch: Arch) -> Result<Payload> {
    let bits = if arch == Arch::X86 { "x86" } else { "x64" };
    let inside = format!("/{bits}/{LOADER_DLL}");
    let kept = web::kept(cache, LOADER, Some(LOADER_SUM))?;
    let dll = only(
        archive::zip(&kept, |name| name.ends_with(&inside))?,
        LOADER_DLL,
    )?;
    let dll = checked(LOADER_DLL, dll, arch)?;
    Ok(Payload::new(LOADER_DLL, dll, Rule::Owned))
}

fn compiler(cache: &Path, arch: Arch) -> Result<Payload> {
    let (bits, sum) = match arch {
        Arch::X86 => (32, COMPILER_X86),
        Arch::X64 => (64, COMPILER_X64),
    };
    let firefox = format!("{COMPILER}/win{bits}/ach/Firefox%20Setup%2062.0.3.exe");
    let firefox = web::kept(cache, &firefox, Some(sum))?;
    let found = archive::seven_zip(&firefox, |name| name == "core/d3dcompiler_47.dll")?;
    let dll = checked(COMPILER_DLL, only(found, COMPILER_DLL)?, arch)?;
    Ok(Payload::new(COMPILER_DLL, dll, Rule::KeepExisting))
}

pub fn place_reshade(folder: &Folder, package: Package, proxy: &str, replace: bool) -> Result<()> {
    let mut package = package;
    let beside = folder.installed()?.contains_key(&Component::OptiScaler);
    let reshade = package
        .files
        .first_mut()
        .ok_or_else(|| Error::format("ReShade is missing from the download"))?;
    // As a Vulkan layer it keeps the name its description gives.
    if proxy != LOADER_DLL {
        reshade.path = if beside { BESIDE_OPTISCALER } else { proxy }.into();
    }
    folder.install(&Component::ReShade, &package, replace, Some(proxy))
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
    let version = format!("snapshot {}", &files::sha256(&addon)[..8]);
    Ok(Package {
        version,
        files: vec![Payload::new(name, addon, Rule::Owned)],
    })
}

const OPTISCALER: &str = "optiscaler/OptiScaler";
const OPTISCALER_NIGHTLY: &str = "optiscaler/OptiScaler-nightly";

/// The nightly last heard of.
pub fn kept_optiscaler_nightly(cache: &Path) -> Option<String> {
    let kept = web::kept_releases(cache, OPTISCALER_NIGHTLY).into_iter();
    kept.map(|release| release.tag_name).next()
}

pub fn latest_optiscaler(cache: &Path, is_nightly: bool) -> Result<(String, web::Asset)> {
    let repository = if is_nightly {
        OPTISCALER_NIGHTLY
    } else {
        OPTISCALER
    };
    web::releases(cache, repository)?
        .into_iter()
        .filter(|release| is_nightly || !release.prerelease)
        .find_map(|release| {
            let asset = release
                .assets
                .into_iter()
                .find(|a| a.name.ends_with(".7z"))?;
            Some((release.tag_name, asset))
        })
        .ok_or_else(|| Error::format("No OptiScaler release is available to download"))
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
            "First choose the graphics API this game uses",
        )),
    }
}

/// `build` is the nightly, or the user's own archive, over the newest.
pub fn fetch_optiscaler(cache: &Path, proxy: &str, build: Option<&str>) -> Result<Package> {
    let (version, found) = match build {
        Some(own) if own != NIGHTLY => {
            let bytes = files::read(Path::new(own))?;
            let found = match own.to_ascii_lowercase().ends_with(".zip") {
                true => archive::zip(&bytes, is_for_the_game)?,
                false => archive::seven_zip(&bytes, is_for_the_game)?,
            };
            (format!("file {}", &files::sha256(&bytes)[..8]), found)
        }
        _ => {
            let (version, asset) = latest_optiscaler(cache, build.is_some())?;
            let bytes = web::kept(cache, &asset.browser_download_url, asset.sha256())?;
            (version, archive::seven_zip(&bytes, is_for_the_game)?)
        }
    };
    Ok(Package {
        version,
        files: optiscaler_files(found, proxy)?,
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
        } else if name.eq_ignore_ascii_case(optiscaler::INI) {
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
        false => Err(Error::format("OptiScaler.dll is missing from the download")),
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
    let placed = folder.install(&Component::OptiScaler, package, replace, None);
    if placed.is_err() && moved && !folder.installed()?.contains_key(&Component::OptiScaler) {
        reshade_to_its_name(folder)?;
    }
    placed
}

/// Luma's archive has a ReShade of its own, and the mod as an add-on of it; from Luma 2 on,
/// Luma itself loads that ReShade. Either way `dxgi.dll` is what the game loads.
pub fn fetch_luma(cache: &Path, found: &luma::Mod, arch: Arch) -> Result<Package> {
    let url = &found.asset.browser_download_url;
    let bytes = web::kept(cache, url, found.asset.sha256())?;
    let mut files = luma_files(archive::zip(&bytes, |_| true)?, arch)?;
    if let Some(dgvoodoo) = &found.dgvoodoo {
        let bytes = web::kept(cache, dgvoodoo, None)?;
        let bits = if arch == Arch::X86 { "x86" } else { "x64" };
        let inside = format!("MS/{bits}/D3D9.dll");
        let dll = only(archive::zip(&bytes, |name| name == inside)?, DGVOODOO_DLL)?;
        let dll = checked(DGVOODOO_DLL, dll, arch)?;
        files.push(Payload::new(DGVOODOO_DLL, dll, Rule::Owned));
        files.push(Payload::new("dgVoodoo.conf", DGVOODOO_CONF, Rule::Seed));
    }
    files.push(compiler(cache, arch)?);
    Ok(Package {
        version: found.version.clone(),
        files,
    })
}

fn luma_files(found: Vec<archive::Entry>, arch: Arch) -> Result<Vec<Payload>> {
    let mut files = Vec::new();
    for (name, contents) in found {
        let lower = name.to_ascii_lowercase();
        if lower.starts_with("licenses/") {
            continue;
        }
        let contents = match lower == LUMA_DLL {
            true => checked(&name, contents, arch)?,
            false => contents,
        };
        let is_settings = [".ini", ".toml"].iter().any(|end| lower.ends_with(end));
        let rule = if is_settings { Rule::Seed } else { Rule::Owned };
        files.push(Payload::new(name, contents, rule));
    }
    match files.iter().any(|f| f.path.eq_ignore_ascii_case(LUMA_DLL)) {
        true => Ok(files),
        false => Err(Error::format("dxgi.dll is missing from the Luma download")),
    }
}

pub fn latest_reframework(cache: &Path) -> Result<(String, web::Asset)> {
    let release = web::release_at(
        cache,
        "https://api.github.com/repos/praydog/REFramework-nightly/releases/latest",
    )?;
    // `nightly-01481-<commit>`.
    let version = release.tag_name.split('-').nth(1);
    let version = version.unwrap_or(&release.tag_name).to_string();
    let asset = release
        .assets
        .into_iter()
        .find(|a| a.name.eq_ignore_ascii_case("REFramework.zip"))
        .ok_or_else(|| Error::format("No RE Framework release is available to download"))?;
    Ok((version, asset))
}

pub fn fetch_reframework(cache: &Path) -> Result<Package> {
    let (version, asset) = latest_reframework(cache)?;
    let bytes = web::kept(cache, &asset.browser_download_url, asset.sha256())?;
    let dll = archive::zip(&bytes, |name| name == REFRAMEWORK_DLL)?;
    let dll = checked(REFRAMEWORK_DLL, only(dll, REFRAMEWORK_DLL)?, Arch::X64)?;
    Ok(Package {
        version,
        files: vec![Payload::new(REFRAMEWORK_DLL, dll, Rule::Owned)],
    })
}

/// Capcom's RE Engine, by its archive at the top of the game.
pub fn is_re_engine(root: &Path) -> bool {
    let has = |at: &Path| at.join("re_chunk_000.pak").is_file();
    let inside = std::fs::read_dir(root).into_iter().flatten().flatten();
    has(root) || inside.into_iter().any(|entry| has(&entry.path()))
}

/// Whether ReShade is there, by itself or with Luma.
pub fn has_reshade(installed: &BTreeMap<Component, String>) -> bool {
    installed.contains_key(&Component::ReShade) || installed.contains_key(&Component::Luma)
}

/// ReShade, or Luma with its own, and what needs it: in the order they can be removed in.
pub fn on_reshade(installed: &BTreeMap<Component, String>) -> Vec<Component> {
    if !has_reshade(installed) {
        return Vec::new();
    }
    let is_it = |one: &&Component| matches!(one, Component::ReShade | Component::Luma);
    let its = installed.keys().filter(is_it);
    let all = installed.keys().filter(|one| needs_reshade(one)).chain(its);
    all.cloned().collect()
}

fn needs_reshade(component: &Component) -> bool {
    matches!(
        component,
        Component::RenoDx | Component::Dxvk | Component::Addon(_)
    )
}

pub fn remove(folder: &Folder, component: &Component) -> Result<()> {
    let installed = folder.installed()?;
    if matches!(component, Component::ReShade | Component::Luma) {
        let addons = installed.keys().filter(|one| needs_reshade(one));
        let addons: Vec<_> = addons.map(Component::name).collect();
        if !addons.is_empty() {
            return Err(Error::refused(format!(
                "First remove everything that depends on it: {}",
                addons.join(", ")
            )));
        }
        folder.check(component)?;
        let setup = Setup::windows(folder.root());
        // Luma's archive has no settings for its ReShade, so these are Parasol's.
        if setup.leave()? && *component == Component::Luma {
            files::remove(&folder.root().join("ReShade.ini"))?;
        }
    }
    let has_asi = installed
        .keys()
        .any(|c| matches!(c, Component::Dll(name) if wrappers::is_asi(Path::new(name))));
    if *component == Component::AsiLoader && has_asi {
        return Err(Error::refused("First remove the .asi mods it loads"));
    }
    folder.remove(component)?;
    if *component == Component::Dxvk {
        wrappers::set_chain(folder, None)?;
    }
    if *component == Component::OptiScaler {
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
    let files = folder.files_of(&Component::ReShade)?;
    let names = [BESIDE_OPTISCALER, &proxy];
    let now = files
        .iter()
        .find(|f| names.iter().any(|name| f.eq_ignore_ascii_case(name)));
    match now {
        Some(now) if !now.eq_ignore_ascii_case(to) => {
            folder.rename(&Component::ReShade, now, to)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// The DLLs Wine must take from the game's folder over its own, without `.dll`.
pub fn dlls(folder: &Folder) -> Result<Vec<String>> {
    dlls_without(folder, &[])
}

/// Those that are still needed once these are gone.
pub fn dlls_without(folder: &Folder, gone: &[Component]) -> Result<Vec<String>> {
    let mut installed = folder.installed()?;
    installed.retain(|one, _| !gone.contains(one));
    let mut out: Vec<String> = Vec::new();
    if installed.contains_key(&Component::OptiScaler) {
        let files = folder.files_of(&Component::OptiScaler)?;
        let own = files
            .iter()
            .filter(|f| ["dxgi.dll", "winmm.dll"].contains(&f.as_str()));
        out.extend(own.map(|f| f.trim_end_matches(".dll").to_string()));
    }
    if installed.contains_key(&Component::ReShade)
        && !installed.contains_key(&Component::OptiScaler)
    {
        let proxy = folder.proxy()?;
        out.extend(proxy.map(|p| p.trim_end_matches(".dll").to_string()));
        let files = folder.files_of(&Component::ReShade)?;
        if files.iter().any(|f| f.eq_ignore_ascii_case(D3D8_DLL)) {
            out.push("d3d8".into());
        }
    }
    if installed.contains_key(&Component::Luma) {
        out.push("dxgi".into());
        let files = folder.files_of(&Component::Luma)?;
        if files.iter().any(|f| f.eq_ignore_ascii_case(DGVOODOO_DLL)) {
            out.push("d3d9".into());
        }
    }
    if has_reshade(&installed) {
        out.push("d3dcompiler_47".into());
    }
    if installed.contains_key(&Component::ReFramework) {
        out.push("dinput8".into());
    }
    for dll in wrappers::dlls(folder, installed.keys())? {
        if !out.contains(&dll) {
            out.push(dll);
        }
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

            remove(&folder, &Component::OptiScaler).unwrap();
            assert!(!at("ReShade64.dll"));
            let back = std::fs::read(dir.path().join("dxgi.dll")).unwrap();
            assert_eq!(back, b"reshade");
            remove(&folder, &Component::ReShade).unwrap();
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
            .install(&Component::RenoDx, &addon, false, None)
            .unwrap();
        assert!(remove(&folder, &Component::ReShade).is_err());
        remove(&folder, &Component::RenoDx).unwrap();
        remove(&folder, &Component::ReShade).unwrap();
    }

    #[test]
    fn luma_brings_its_own_reshade() {
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::of_game(dir.path());
        let found = [
            ("dxgi.dll", made_up(Arch::X64, &[], &[])),
            ("Luma-Prey.addon", b"addon".to_vec()),
            ("Luma/Global/a.hlsl", b"shader".to_vec()),
            ("Licenses/Luma_LICENSE.md", b"text".to_vec()),
        ];
        let found = found.map(|(name, contents)| (name.to_string(), contents));
        assert!(luma_files(found[1..].to_vec(), Arch::X64).is_err());
        assert!(luma_files(found.to_vec(), Arch::X86).is_err());
        let package = Package {
            version: "latest-1".into(),
            files: luma_files(found.to_vec(), Arch::X64).unwrap(),
        };
        folder
            .install(&Component::Luma, &package, false, None)
            .unwrap();
        assert!(!dir.path().join("Licenses").exists());
        assert_eq!(dlls(&folder).unwrap(), ["dxgi", "d3dcompiler_47"]);
        assert!(place_reshade(&folder, reshade(), "dxgi.dll", true).is_err());
        remove(&folder, &Component::Luma).unwrap();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn an_re_engine_game_is_known_by_its_archive() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!is_re_engine(dir.path()));
        std::fs::create_dir(dir.path().join("data")).unwrap();
        std::fs::write(dir.path().join("data/re_chunk_000.pak"), "").unwrap();
        assert!(is_re_engine(dir.path()));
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
