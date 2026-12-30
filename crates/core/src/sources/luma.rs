//! Luma Framework's mods (github.com/Filoppi/Luma-Framework): one archive for each game, in the
//! release's own list.

use crate::Result;
use crate::base::files::plain_name;
use crate::base::pe::Arch;
use crate::base::web::{self, Asset, Release};
use crate::parasol::Listed;
use crate::rhi::{Manifest, of_game};
use std::path::Path;

const RELEASE: &str = "https://api.github.com/repos/Filoppi/Luma-Framework/releases/latest";

#[derive(Clone, Debug, Default)]
pub struct Luma(Option<Release>);

#[derive(Clone, Debug)]
pub struct Mod {
    pub version: String,
    pub asset: Asset,
    /// Where to get dgVoodoo, for a DirectX 9 game: Luma works on DirectX 11.
    pub dgvoodoo: Option<String>,
}

impl Luma {
    pub fn load(cache: &Path) -> Self {
        Self(web::kept_release(cache, RELEASE))
    }

    pub fn refresh(&mut self, cache: &Path) -> Result<()> {
        self.0 = Some(web::release_at(cache, RELEASE)?);
        Ok(())
    }

    pub fn listed(&self) -> Vec<Listed> {
        let assets = self.0.iter().flat_map(|release| &release.assets);
        let names = assets.filter_map(|asset| {
            let name = asset.name.strip_prefix("Luma-")?.strip_suffix(".zip")?;
            Some(name.strip_suffix("-x32").unwrap_or(name)).filter(|name| !name.ends_with("Test"))
        });
        let mut names: Vec<&str> = names.collect();
        names.sort_unstable();
        names.dedup();
        let of = |name: &str| Listed {
            game: name.replace(['_', '-'], " "),
            by: "Luma",
            author: None,
            in_progress: false,
            page: Some("https://github.com/Filoppi/Luma-Framework/wiki".into()),
        };
        names.into_iter().map(of).collect()
    }

    pub fn of(&self, game: &str, arch: Option<Arch>, manifest: &Manifest) -> Option<Mod> {
        let release = self.0.as_ref()?;
        let named = of_game(&manifest.luma_name_overrides, game).map_or(game, String::as_str);
        if named == "none" {
            return None;
        }
        // RHI's names are the wiki's, which say more than the file's: `Metro Redux (2033 and …)`.
        let short = named.split([':', '(', '+']).next().unwrap_or(named);
        let ending = if arch == Some(Arch::X86) {
            "-x32.zip"
        } else {
            ".zip"
        };
        let find = |name: &str| {
            let name = plain_name(name);
            release.assets.iter().find(|asset| {
                asset
                    .name
                    .strip_prefix("Luma-")
                    .and_then(|rest| rest.strip_suffix(ending))
                    .is_some_and(|game| !game.ends_with("-x32") && plain_name(game) == name)
            })
        };
        let whole = find(named).or_else(|| find(game));
        // A subtitle dropped may leave another game's name, so only for a name RHI gave.
        let asset = whole.or_else(|| find(short).filter(|_| named != game))?;
        Some(Mod {
            version: release.tag_name.clone(),
            asset: asset.clone(),
            dgvoodoo: manifest
                .luma_requires_dg_voodoo
                .iter()
                .any(|g| plain_name(g) == plain_name(game))
                .then(|| manifest.dg_voodoo_versions.values().next_back().cloned())
                .flatten(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rhi::Data;

    #[test]
    fn a_game_is_matched_to_its_archive() {
        let asset = |name: &str| Asset {
            name: name.into(),
            browser_download_url: String::new(),
            digest: None,
        };
        let release = Release {
            tag_name: "latest-917".into(),
            draft: false,
            prerelease: false,
            assets: [
                "Luma-Metro_Redux.zip",
                "Luma-Mafia_III.zip",
                "Luma-Mafia_III-Test.zip",
                "Luma-Vanquish-x32.zip",
                "Luma-Prey.zip",
            ]
            .map(asset)
            .to_vec(),
        };
        let luma = Luma(Some(release));
        let dir = tempfile::tempdir().unwrap();
        let manifest = Data::load(dir.path()).manifest;
        let of = |game: &str, arch| luma.of(game, Some(arch), &manifest).map(|m| m.asset.name);
        let x64 = |game: &str| of(game, Arch::X64);
        assert_eq!(x64("Mafia III").as_deref(), Some("Luma-Mafia_III.zip"));
        assert_eq!(
            x64("Metro 2033 Redux").as_deref(),
            Some("Luma-Metro_Redux.zip")
        );
        assert_eq!(x64("Prey: Another Game"), None);
        assert_eq!(x64("Vanquish"), None);
        assert_eq!(
            of("Vanquish", Arch::X86).as_deref(),
            Some("Luma-Vanquish-x32.zip")
        );
        let vanquish = luma.of("Vanquish", Some(Arch::X86), &manifest).unwrap();
        assert!(vanquish.dgvoodoo.unwrap().ends_with("dgVoodoo2_87_6.zip"));
        let mafia = luma.of("Mafia III", Some(Arch::X64), &manifest).unwrap();
        assert_eq!(mafia.dgvoodoo, None);
    }
}
