//! The shader packs to choose from. RHI's are in its source (`pack_source`); its manifest changes
//! them, and crosire's list, the one of ReShade's own installer, tells which effects each holds.

use super::pack_source;
use crate::Result;
use crate::base::feed::{Feed, Listed};
use crate::base::files::plain_name;
use crate::base::ini::Ini;
use crate::base::web;
use crate::rhi::Manifest;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::Path;

const RHI: Feed = Feed {
    name: "ShaderPackService.cs",
    url: "https://raw.githubusercontent.com/RankFTW/RHI/main/RenoDXCommander/Services/ShaderPackService.cs",
    bundled: Some(include_str!("../../assets/rhi/ShaderPackService.cs")),
    is_ours: false,
};
const CROSIRE: Feed = Feed {
    name: "EffectPackages.ini",
    url: "https://raw.githubusercontent.com/crosire/reshade-shaders/list/EffectPackages.ini",
    bundled: Some(include_str!("../../assets/lists/EffectPackages.ini")),
    is_ours: false,
};

/// `ReShade.fxh` and `ReShadeUI.fxh`, which nearly every effect includes, come with this one.
pub const HEADERS: &str = "CrosireMaster";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// `url` is the file.
    #[default]
    File,
    /// `url` is GitHub's answer about a release, and `asset` the end of the file's name.
    Release,
}

impl Kind {
    /// By RHI's name for it.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "GhRelease" => Some(Self::Release),
            "DirectUrl" => Some(Self::File),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub url: String,
    pub asset: Option<String>,
    pub about: String,
    pub category: String,
    pub requires: Vec<String>,
    /// Chosen for a game until the user chooses.
    pub default: bool,
    /// The effects known to be in it.
    pub effects: Vec<String>,
    /// Another list's address of the same pack, for a release without a file.
    pub other_url: Option<String>,
}

impl Pack {
    /// Where to read about it.
    pub fn page(&self) -> Option<String> {
        repository(&self.url).map(|at| format!("https://github.com/{at}"))
    }
}

#[derive(Default)]
struct Rhi(Vec<Pack>);

impl Listed for Rhi {
    fn parse(text: &str) -> Result<Self> {
        pack_source::read(text).map(Self)
    }
}

/// RHI's manifest names only what it adds or changes.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Change {
    pub display_name: Option<String>,
    pub kind: Option<String>,
    pub url: Option<String>,
    pub asset_ext: Option<String>,
    pub description: Option<String>,
    pub category: Option<String>,
    pub requires: Option<Vec<String>>,
    pub disabled: bool,
}

impl Change {
    fn apply(&self, pack: &mut Pack) {
        fn set<T: Clone>(to: &mut T, from: &Option<T>) {
            if let Some(from) = from {
                to.clone_from(from);
            }
        }
        set(&mut pack.name, &self.display_name);
        set(&mut pack.url, &self.url);
        set(&mut pack.about, &self.description);
        set(&mut pack.category, &self.category);
        set(&mut pack.requires, &self.requires);
        if let Some(kind) = &self.kind {
            pack.kind = Kind::named(kind).unwrap_or_default();
        }
        if self.asset_ext.is_some() {
            pack.asset.clone_from(&self.asset_ext);
        }
    }
}

/// `owner/name` in lower case, of an address at GitHub.
pub(super) fn repository(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("https://api.github.com/repos/"))
        .or_else(|| url.strip_prefix("https://raw.githubusercontent.com/"))?;
    let mut parts = rest.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    Some(format!("{owner}/{name}").to_lowercase())
}

/// One repository may hold a pack in each of two branches, as crosire's does.
fn source(url: &str) -> Option<String> {
    let legacy = url.contains("legacy");
    repository(url).map(|at| if legacy { at + "#legacy" } else { at })
}

#[derive(Clone, Debug, Default)]
pub struct Packs {
    rhi: Vec<Pack>,
    crosire: Ini,
}

impl Packs {
    pub fn load(cache: &Path) -> Self {
        Self {
            rhi: RHI.load_or_default::<Rhi>(cache).0,
            crosire: CROSIRE.load_or_default(cache),
        }
    }

    pub fn refresh(&mut self, cache: &Path) -> Result<()> {
        let rhi = RHI.refresh::<Rhi>(cache).map(|read| self.rhi = read.0);
        let crosire = CROSIRE.refresh(cache).map(|read| self.crosire = read);
        rhi.and(crosire)
    }

    pub fn all(&self, manifest: &Manifest) -> Vec<Pack> {
        let mut out = self.rhi.clone();
        for (id, change) in &manifest.shader_packs {
            if change.disabled {
                out.retain(|pack| &pack.id != id);
                continue;
            }
            match out.iter_mut().find(|pack| &pack.id == id) {
                Some(pack) => change.apply(pack),
                None => {
                    let mut pack = Pack {
                        id: id.clone(),
                        ..Pack::default()
                    };
                    change.apply(&mut pack);
                    out.push(pack);
                }
            }
        }
        // It is asked with the user's token, and only GitHub's answer is trusted for a checksum.
        out.retain(|pack| pack.kind == Kind::File || pack.url.starts_with(web::REPOSITORIES));
        for package in &self.crosire.0 {
            let (Some(name), Some(url)) = (package.get("PackageName"), package.get("DownloadUrl"))
            else {
                continue;
            };
            let effects = package.get("EffectFiles").unwrap_or_default();
            let effects: Vec<String> = effects.split(',').map(|e| e.trim().into()).collect();
            let known = out.iter_mut().find(|pack| source(&pack.url) == source(url));
            match known {
                Some(pack) => {
                    pack.effects = effects;
                    pack.other_url = Some(url.into());
                }
                None => out.push(Pack {
                    id: plain_name(name),
                    name: name.into(),
                    url: url.into(),
                    about: package.get("PackageDescription").unwrap_or_default().into(),
                    effects,
                    ..Pack::default()
                }),
            }
        }
        // The name is a folder's too.
        let plain = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
        out.retain(|p| {
            !p.id.is_empty() && p.id.chars().all(plain) && p.url.starts_with("https://")
        });
        for pack in &mut out {
            if pack.name.is_empty() {
                pack.name.clone_from(&pack.id);
            }
            if pack.category.is_empty() {
                pack.category = "More".into();
            }
        }
        // As RHI lists them: the few most people want first.
        const FIRST: [&str; 3] = ["Essential", "Recommended", "More"];
        let place = |c: &str| FIRST.iter().position(|f| *f == c).unwrap_or(FIRST.len());
        out.sort_by_cached_key(|p| (place(&p.category), p.name.to_lowercase()));
        out
    }
}

/// `chosen` with what each needs, and the headers when there is any.
pub fn with_required(chosen: &BTreeSet<String>, packs: &[Pack]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut left: Vec<String> = chosen.iter().rev().cloned().collect();
    if !chosen.is_empty() {
        left.push(HEADERS.into());
    }
    while let Some(id) = left.pop() {
        let Some(pack) = packs.iter().find(|pack| pack.id == id) else {
            continue;
        };
        if !out.contains(&id) {
            left.extend(pack.requires.iter().cloned());
            out.push(id);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rhi::Data;

    fn all() -> Vec<Pack> {
        let dir = tempfile::tempdir().unwrap();
        Packs::load(dir.path()).all(&Data::load(dir.path()).manifest)
    }

    #[test]
    fn the_three_lists_become_one() {
        let packs = all();
        let one = |id: &str| packs.iter().find(|p| p.id == id).unwrap();
        assert!(packs.len() > 75, "{}", packs.len());
        assert_eq!(packs[0].id, "Lilium");
        assert_eq!(one("Lilium").kind, Kind::Release);
        assert!(one(HEADERS).default);
        assert!(one(HEADERS).effects.contains(&"DisplayDepth.fx".into()));
        assert!(
            one("CrosireLegacy")
                .effects
                .contains(&"MagicBloom.fx".into())
        );
        // Added by the manifest, and changed by it.
        assert_eq!(one("UltrawideSideGlass").asset.as_deref(), Some(".fx"));
        assert_eq!(one("CrosireLegacy").requires, [HEADERS]);
        let ids: BTreeSet<_> = packs.iter().map(|p| &p.id).collect();
        assert_eq!(ids.len(), packs.len());
        let sources: Vec<_> = packs.iter().filter_map(|p| source(&p.url)).collect();
        let crosire = sources.iter().filter(|s| s.starts_with("crosire/"));
        assert_eq!(crosire.count(), 2);
    }

    #[test]
    fn a_pack_brings_what_it_needs() {
        let packs = all();
        let chosen = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect();
        assert_eq!(
            with_required(&chosen(&["Azen", "Gone"]), &packs),
            [HEADERS, "Azen", "SmolbbsoopShaders"]
        );
        assert!(with_required(&BTreeSet::new(), &packs).is_empty());
    }
}
