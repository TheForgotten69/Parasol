//! The ReShade add-ons to choose from, for each of the two ReShades: a Windows one does not load
//! in a native game, nor the other way round.

use super::packs::repository;
use super::sums::Sums;
use crate::Result;
use crate::base::feed::Feed;
use crate::base::files::plain_name;
use crate::base::ini::Ini;
use crate::base::pe::Arch;
use crate::base::web;
use crate::rhi::{Manifest, REPOSITORY};
use serde::Deserialize;
use std::path::Path;

/// The list of ReShade's own installer.
const WINDOWS: Feed = Feed {
    name: "Addons.ini",
    url: "https://raw.githubusercontent.com/crosire/reshade-shaders/list/Addons.ini",
    bundled: Some(include_str!("../../assets/lists/Addons.ini")),
    is_ours: false,
};
const NATIVE: Feed = Feed {
    name: "native-addons.json",
    url: "https://raw.githubusercontent.com/TheForgotten69/Parasol/main/crates/core/assets/lists/native-addons.json",
    bundled: Some(include_str!("../../assets/lists/native-addons.json")),
    is_ours: true,
};

const RELIMITER: &str = "RankFTW/ReLimiter";
/// Two of these would each hold the frames back.
const LIMITERS: [&str; 3] = ["rankftw/relimiter", "pmnoxx/display-commander", "fps_limit"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Native,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// Addresses of an add-on or a zip, by what the game is built for.
    Files {
        x86: Option<String>,
        x64: Option<String>,
    },
    /// GitHub's answer about a release that has them.
    Release(String),
    /// The same about all of a repository, and how the tags of its releases start.
    Tagged(String, &'static str),
    /// In the native ReShade's own download.
    Runtime(String),
}

impl Source {
    fn file(&self, arch: Option<Arch>) -> Option<&str> {
        match (self, arch) {
            (Self::Files { x86, .. }, Some(Arch::X86)) => x86.as_deref(),
            (Self::Files { x64, .. }, _) => x64.as_deref(),
            _ => None,
        }
    }

    /// Its newest version as last asked for; none for one that has none, or was never asked for.
    pub fn kept_version(&self, cache: &Path, sums: &Sums, arch: Option<Arch>) -> Option<String> {
        let release = match self {
            Self::Release(url) => web::kept_release(cache, url),
            Self::Tagged(url, tag) => web::kept_tagged(cache, url, tag),
            Self::Files { .. } => return sums.kept_snapshot(cache, self.file(arch)?),
            Self::Runtime(_) => None,
        };
        release.map(|release| release.tag_name)
    }

    /// GitHub's address of what tells whether there is a newer one.
    pub fn told_at(&self, sums: &Sums, arch: Option<Arch>) -> Option<String> {
        match self {
            Self::Release(url) | Self::Tagged(url, _) => Some(url.clone()),
            Self::Files { .. } => sums.told_at(self.file(arch)?),
            Self::Runtime(_) => None,
        }
    }

    /// GitHub's release with it; none for one that is in no release.
    pub fn release(&self, cache: &Path) -> Option<Result<web::Release>> {
        match self {
            Self::Release(url) => Some(web::release_at(cache, url)),
            Self::Tagged(url, tag) => Some(web::tagged(cache, url, tag)),
            _ => None,
        }
    }
}

/// The fix of depth of field that RHI has for Unreal Engine 5 with RenoDX.
pub const DOF_FIX: &str = "uedoffix";

/// Whether RHI gives a game that fix: Unreal Engine 5.0 to 5.6, and those it names.
pub fn needs_dof_fix(name: &str, engine: Option<&str>, manifest: &Manifest) -> bool {
    let named = |list: &[String]| list.iter().any(|one| plain_name(one) == plain_name(name));
    if named(&manifest.dof_fix_force_games) {
        return true;
    }
    let version = engine.and_then(|engine| engine.strip_prefix("Unreal Engine 5"));
    let is_in = version.is_some_and(|rest| {
        let minor = rest.trim_start_matches('.').split('.').next();
        // Where the files do not tell, it is given.
        minor.is_none_or(|minor| minor.parse::<u32>().map_or(true, |minor| minor <= 6))
    });
    is_in && !named(&manifest.dof_fix_skip_games)
}

/// Those the manifest names without an address, which RHI has in its code.
fn known_files(id: &str) -> Option<Source> {
    const SNAPSHOT: &str = "https://github.com/clshortfuse/renodx/releases/download/snapshot";
    let at = |file: &str| Some(format!("{SNAPSHOT}/{file}"));
    let (x86, x64) = match id {
        "renodxdlssfix" => (None, at("renodx-dlssfix.addon64")),
        "renodxdevkit" => (at("renodx-devkit.addon32"), at("renodx-devkit.addon64")),
        _ => return None,
    };
    Some(Source::Files { x86, x64 })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Addon {
    pub id: String,
    pub name: String,
    pub about: String,
    pub platform: Platform,
    pub source: Source,
    pub page: Option<String>,
    /// Its download has effects too, which it does not work without.
    pub has_effects: bool,
    pub is_limiter: bool,
}

impl Addon {
    pub fn runs_in(&self, platform: Platform, arch: Option<Arch>) -> bool {
        self.platform == platform
            && match (&self.source, arch) {
                (Source::Files { x86, .. }, Some(Arch::X86)) => x86.is_some(),
                (Source::Files { x64, .. }, _) => x64.is_some(),
                (Source::Tagged(..), arch) => arch != Some(Arch::X86),
                _ => true,
            }
    }
}

/// As RHI's manifest writes one.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rhi {
    pub package_name: Option<String>,
    pub description: Option<String>,
    pub download_url: Option<String>,
    pub download_url32: Option<String>,
    pub download_url64: Option<String>,
    pub release_api_url: Option<String>,
    pub repository_url: Option<String>,
    pub disabled: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct Native {
    addons: Vec<NativeAddon>,
}

#[derive(Clone, Debug, Deserialize)]
struct NativeAddon {
    id: String,
    name: String,
    about: String,
    /// In the native ReShade's download; else `repository` has a release with it.
    #[serde(default)]
    file: Option<String>,
    #[serde(default)]
    repository: Option<String>,
    /// A zip with effects, and a preset that puts them in order.
    #[serde(default)]
    effects: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Addons {
    windows: Ini,
    native: Native,
}

fn files(both: Option<&str>, x86: Option<&str>, x64: Option<&str>) -> Option<Source> {
    let one = |own: Option<&str>| own.or(both).map(String::from);
    let (x86, x64) = (one(x86), one(x64));
    (x86.is_some() || x64.is_some()).then_some(Source::Files { x86, x64 })
}

impl Addons {
    pub fn load(cache: &Path) -> Self {
        Self {
            windows: WINDOWS.load_or_default(cache),
            native: NATIVE.load_or_default(cache),
        }
    }

    pub fn refresh(&mut self, cache: &Path) -> Result<()> {
        let windows = WINDOWS.refresh(cache).map(|read| self.windows = read);
        let native = NATIVE.refresh(cache).map(|read| self.native = read);
        windows.and(native)
    }

    /// Those with a download: the rest are installed by hand from their own page.
    pub fn all(&self, manifest: &Manifest) -> Vec<Addon> {
        let mut out: Vec<Addon> = Vec::new();
        let mut add =
            |platform, id: String, name: &str, about: &str, source: Option<Source>, page| {
                let Some(source) = source else {
                    return;
                };
                if id.is_empty() || out.iter().any(|addon| addon.id == id) {
                    return;
                }
                out.push(Addon {
                    is_limiter: false,
                    has_effects: false,
                    platform,
                    id,
                    name: name.into(),
                    about: about.into(),
                    source,
                    page,
                });
            };
        let windows = Platform::Windows;
        add(
            windows,
            "relimiter".into(),
            "ReLimiter by RankFTW",
            "Frame limiter with even frame times and low latency, by the creator of RHI",
            Some(Source::Release(web::release_of(RELIMITER, "latest"))),
            Some(format!("https://github.com/{RELIMITER}")),
        );
        add(
            windows,
            DOF_FIX.into(),
            "DOF Fix",
            "Fixes depth of field with RenoDX in Unreal Engine 5 games",
            Some(Source::Tagged(
                web::all_releases_of(REPOSITORY),
                "ue-dof-fix-",
            )),
            Some(format!("https://github.com/{REPOSITORY}/releases")),
        );
        for (id, rhi) in manifest.addon_packs.iter().filter(|(_, rhi)| !rhi.disabled) {
            let direct = files(
                rhi.download_url.as_deref(),
                rhi.download_url32.as_deref(),
                rhi.download_url64.as_deref(),
            );
            let release = rhi.release_api_url.clone();
            let release = release.filter(|url| url.starts_with(web::REPOSITORIES));
            add(
                windows,
                plain_name(id),
                rhi.package_name.as_deref().unwrap_or(id),
                rhi.description.as_deref().unwrap_or_default(),
                direct
                    .or_else(|| release.map(Source::Release))
                    .or_else(|| known_files(&plain_name(id))),
                rhi.repository_url.clone(),
            );
        }
        let mut with_effects = Vec::new();
        for package in &self.windows.0 {
            let Some(name) = package.get("PackageName") else {
                continue;
            };
            let id = plain_name(name);
            if package.get("EffectInstallPath").is_some() {
                with_effects.push(id.clone());
            }
            add(
                windows,
                id,
                name,
                package.get("PackageDescription").unwrap_or_default(),
                files(
                    package.get("DownloadUrl"),
                    package.get("DownloadUrl32"),
                    package.get("DownloadUrl64"),
                ),
                package.get("RepositoryUrl").map(String::from),
            );
        }
        for native in &self.native.addons {
            if native.effects {
                with_effects.push(native.id.clone());
            }
            let release = native.repository.as_deref();
            let release = release.map(|at| web::release_of(at, "latest"));
            let source = native.file.clone().map(Source::Runtime);
            add(
                Platform::Native,
                native.id.clone(),
                &native.name,
                &native.about,
                source.or(release.map(Source::Release)),
                native
                    .repository
                    .as_ref()
                    .map(|at| format!("https://github.com/{at}")),
            );
        }
        for addon in &mut out {
            let at = addon.page.as_deref().and_then(repository);
            let of = at.as_deref().unwrap_or(&addon.id);
            addon.is_limiter = LIMITERS.contains(&of);
            addon.has_effects = with_effects.contains(&addon.id);
        }
        out.sort_by_cached_key(|a| (!a.is_limiter, a.name.to_lowercase()));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rhi::Data;

    #[test]
    fn the_dof_fix_is_for_the_engines_rhi_gives_it() {
        let manifest = Manifest {
            dof_fix_force_games: vec!["Forced".into()],
            dof_fix_skip_games: vec!["Skipped".into()],
            ..Manifest::default()
        };
        let needs = |name, engine| needs_dof_fix(name, engine, &manifest);
        assert!(needs("A", Some("Unreal Engine 5.4.2")) && needs("A", Some("Unreal Engine 5")));
        assert!(!needs("A", Some("Unreal Engine 5.7")) && !needs("A", Some("Unreal Engine 4.27")));
        assert!(!needs("A", Some("Unreal Engine")) && !needs("A", None));
        assert!(needs("Forced", None) && !needs("Skipped", Some("Unreal Engine 5.1")));
    }

    #[test]
    fn each_platform_has_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let addons = Addons::load(dir.path()).all(&Data::load(dir.path()).manifest);
        let of = |platform, arch| {
            let fits = addons.iter().filter(|a| a.runs_in(platform, Some(arch)));
            fits.map(|a| a.id.as_str()).collect::<Vec<_>>()
        };
        let native = of(Platform::Native, Arch::X64);
        assert_eq!(native.len(), 10);
        assert_eq!(native[0], "fps_limit");
        let windows = of(Platform::Windows, Arch::X64);
        assert!(windows.len() > 20, "{windows:?}");
        assert!(windows.contains(&"relimiter") && windows.contains(&"restbadassbaboon"));
        assert!(!windows.iter().any(|id| native.contains(id)));
        assert!(windows.contains(&"reshadehdrmetadata"));
        assert!(windows.contains(&"renodxdlssfix") && windows.contains(&DOF_FIX));
        assert!(!of(Platform::Windows, Arch::X86).contains(&DOF_FIX));
        let one_only = Addon {
            source: files(None, None, Some("https://x/a.addon64")).unwrap(),
            ..addons[0].clone()
        };
        assert!(one_only.runs_in(Platform::Windows, Some(Arch::X64)));
        assert!(!one_only.runs_in(Platform::Windows, Some(Arch::X86)));
        let limiters = addons.iter().filter(|a| a.is_limiter);
        assert_eq!(limiters.count(), 3);
        // Known by a page alone.
        assert!(!windows.contains(&"renodxbyshortfuse"));
    }
}
