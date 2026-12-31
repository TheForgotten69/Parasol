//! The checksum each download is held to: GitHub's own of a release's file, or else one of
//! `checksums.json`, for what is published without any (`tools/checksums.py`).

use crate::Result;
use crate::base::error::Error;
use crate::base::feed::Feed;
use crate::base::web::{self, Asset};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

const SUMS: Feed = Feed {
    name: "checksums.json",
    url: "https://raw.githubusercontent.com/TheForgotten69/Parasol/main/crates/core/assets/lists/checksums.json",
    bundled: Some(include_str!("../../assets/lists/checksums.json")),
    is_ours: true,
};

/// By the address of the file.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Sums(BTreeMap<String, String>);

/// What a file is called that has no version of its own.
pub fn snapshot(sum: &str) -> String {
    let sum = sum.to_ascii_lowercase();
    format!("snapshot {}", sum.get(..8).unwrap_or(&sum))
}

fn named(release: web::Release, name: &str) -> Option<Asset> {
    release.assets.into_iter().find(|asset| asset.name == name)
}

impl Sums {
    pub fn load(cache: &Path) -> Self {
        SUMS.load_or_default(cache)
    }

    pub fn refresh(&mut self, cache: &Path) -> Result<()> {
        *self = SUMS.refresh(cache)?;
        Ok(())
    }

    fn of(&self, url: &str) -> Option<&str> {
        self.0.get(url).map(String::as_str)
    }

    fn of_asset<'a>(&'a self, asset: &'a Asset) -> Option<&'a str> {
        asset
            .sha256()
            .or_else(|| self.of(&asset.browser_download_url))
    }

    pub fn has(&self, url: &str) -> bool {
        self.of(url).is_some()
    }

    pub fn addresses(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// GitHub's address of what tells the checksum of the file at `url`; none for one known here.
    pub fn told_at(&self, url: &str) -> Option<String> {
        let release = web::release_with(url).filter(|_| !self.has(url));
        release.map(|(api, _)| api)
    }

    /// What the file at `url` was called when last heard of; none if it was never asked for.
    pub fn kept_snapshot(&self, cache: &Path, url: &str) -> Option<String> {
        if let Some(sum) = self.of(url) {
            return Some(snapshot(sum));
        }
        let (api, name) = web::release_with(url)?;
        let asset = named(web::kept_release(cache, &api)?, name)?;
        self.of_asset(&asset).map(snapshot)
    }
}

/// Where downloads are kept, and what each must be.
#[derive(Clone, Copy)]
pub struct Downloads<'a> {
    pub cache: &'a Path,
    pub sums: &'a Sums,
}

impl Downloads<'_> {
    pub fn asset(&self, asset: &Asset) -> Result<Vec<u8>> {
        let sum = self.sums.of_asset(asset);
        self.kept(&asset.name, &asset.browser_download_url, sum)
    }

    fn kept(&self, name: &str, url: &str, sum: Option<&str>) -> Result<Vec<u8>> {
        let sum = sum.ok_or_else(|| {
            Error::refused(format!(
                "No checksum was published for {name}, so it was not used"
            ))
        })?;
        web::kept(self.cache, url, sum)
    }

    /// The file at an address that a list gives.
    pub fn file(&self, url: &str) -> Result<Vec<u8>> {
        let (Some((api, name)), None) = (web::release_with(url), self.sums.of(url)) else {
            let name = url.rsplit('/').next().unwrap_or(url);
            return self.kept(name, url, self.sums.of(url));
        };
        let get = || {
            let asset = named(web::release_at(self.cache, &api)?, name);
            self.asset(&asset.ok_or_else(|| Error::Missing(url.into()))?)
        };
        // A snapshot is built anew under the same address, so what was heard of it may be old.
        get().or_else(|problem| match problem {
            Error::Format(_) | Error::Missing(_) => {
                web::ask_again(self.cache, &api)?;
                get()
            }
            problem => Err(problem),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_here_is_whole() {
        let sums = Sums::load(Path::new("/nowhere"));
        assert!(sums.0.len() > 50);
        let is_sum = |sum: &String| sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit());
        assert!(sums.0.values().all(is_sum));
    }

    #[test]
    fn a_file_without_a_checksum_is_not_used() {
        let dir = tempfile::tempdir().unwrap();
        let (cache, sums) = (dir.path(), Sums::default());
        let from = Downloads { cache, sums: &sums };
        // Refused before anything is asked of the network.
        let refused = from.file("https://example.invalid/a.zip").unwrap_err();
        assert!(matches!(refused, Error::Refused(_)), "{refused}");
    }

    #[test]
    fn a_snapshot_is_known_by_the_checksum_last_heard_of() {
        let dir = tempfile::tempdir().unwrap();
        let url = "https://a.github.io/renodx/renodx-c.addon64";
        let sums = Sums::default();
        assert_eq!(sums.kept_snapshot(dir.path(), url), None);
        let release = r#"{"tag_name": "snapshot", "assets": [{"name": "renodx-c.addon64",
            "browser_download_url": "https://x", "digest": "sha256:0123456789ABCDEF"}]}"#;
        let api = sums.told_at(url).unwrap();
        web::tests::answered(dir.path(), &api, release);
        let kept = sums.kept_snapshot(dir.path(), url);
        assert_eq!(kept.as_deref(), Some("snapshot 01234567"));
    }
}
