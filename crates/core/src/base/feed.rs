//! A list read from the network, kept for when there is none.

use super::error::{Error, Result};
use super::{files, web};
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};

/// What a list's text is read as.
pub trait Listed: Sized {
    fn parse(text: &str) -> Result<Self>;
}

impl<T: DeserializeOwned> Listed for T {
    fn parse(text: &str) -> Result<Self> {
        serde_json::from_str(text).map_err(|e| Error::format(e.to_string()))
    }
}

pub struct Feed {
    pub name: &'static str,
    pub url: &'static str,
    /// Used until the first download.
    pub bundled: Option<&'static str>,
    /// Kept in Parasol's own repository, where a list added since the last merge is not yet.
    pub is_ours: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    Bundled,
    Kept,
    Fetched,
}

impl Feed {
    fn at(&self, cache: &Path) -> PathBuf {
        cache.join("feeds").join(self.name)
    }

    fn tag_at(&self, cache: &Path) -> PathBuf {
        self.at(cache).with_extension("etag")
    }

    fn parse<T: Listed>(&self, text: &str) -> Result<T> {
        T::parse(text).map_err(|e| Error::format(format!("{}: {e}", self.name)))
    }

    fn kept<T: Listed>(&self, cache: &Path) -> Option<T> {
        self.parse(&std::fs::read_to_string(self.at(cache)).ok()?)
            .ok()
    }

    /// What is on this computer: the last good download, or the bundled copy.
    pub fn load<T: Listed>(&self, cache: &Path) -> Option<(T, Origin)> {
        if let Some(kept) = self.kept(cache) {
            return Some((kept, Origin::Kept));
        }
        Some((self.parse(self.bundled?).ok()?, Origin::Bundled))
    }

    /// The same, or an empty list.
    pub fn load_or_default<T: Listed + Default>(&self, cache: &Path) -> T {
        self.load(cache).map(|(read, _)| read).unwrap_or_default()
    }

    /// A download that does not parse is an error, and the last good one stays.
    pub fn refresh<T: Listed>(&self, cache: &Path) -> Result<T> {
        match self.refresh_with(cache, |tag| web::page(self.url, tag)) {
            Err(Error::Missing(url)) => self
                .load(cache)
                .filter(|_| self.is_ours)
                .map(|(read, _)| read)
                .ok_or(Error::Missing(url)),
            read => read,
        }
    }

    fn refresh_with<T: Listed>(
        &self,
        cache: &Path,
        ask: impl Fn(Option<&str>) -> Result<Option<web::Page>>,
    ) -> Result<T> {
        let kept = self.kept(cache);
        let tag = kept
            .as_ref()
            .and_then(|_: &T| std::fs::read_to_string(self.tag_at(cache)).ok());
        match (ask(tag.as_deref())?, kept) {
            (None, Some(kept)) => Ok(kept),
            (None, None) => Err(Error::Network(format!("{}: no answer", self.name))),
            (Some(page), _) => {
                let read = self.parse(&page.text)?;
                // The tag goes first and comes back last: one that names a file never written
                // would keep the old one for good.
                files::remove(&self.tag_at(cache))?;
                files::write(&self.at(cache), page.text.as_bytes())?;
                if let Some(tag) = page.tag {
                    files::write(&self.tag_at(cache), tag.as_bytes())?;
                }
                Ok(read)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEED: Feed = Feed {
        name: "numbers.json",
        url: "https://example.invalid/numbers.json",
        bundled: Some("[1]"),
        is_ours: false,
    };

    fn page(text: &str, tag: &str) -> Result<Option<web::Page>> {
        Ok(Some(web::Page {
            text: text.into(),
            tag: Some(tag.into()),
        }))
    }

    #[test]
    fn the_last_good_download_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let load = || FEED.load::<Vec<u32>>(dir.path()).unwrap();
        assert_eq!(load(), (vec![1], Origin::Bundled));

        let read: Vec<u32> = FEED
            .refresh_with(dir.path(), |tag| {
                assert_eq!(tag, None);
                page("[1, 2]", "a")
            })
            .unwrap();
        assert_eq!(read, [1, 2]);
        assert_eq!(load(), (vec![1, 2], Origin::Kept));

        let broken = FEED.refresh_with::<Vec<u32>>(dir.path(), |tag| {
            assert_eq!(tag, Some("a"));
            page("{\"not\": \"numbers\"}", "b")
        });
        assert!(broken.is_err());
        assert_eq!(load(), (vec![1, 2], Origin::Kept));

        let same: Vec<u32> = FEED
            .refresh_with(dir.path(), |tag| {
                assert_eq!(tag, Some("a"));
                Ok(None)
            })
            .unwrap();
        assert_eq!(same, [1, 2]);
    }

    #[test]
    fn a_damaged_copy_is_passed_over_and_asked_for_whole() {
        let dir = tempfile::tempdir().unwrap();
        files::write(&FEED.at(dir.path()), b"[1, 2").unwrap();
        files::write(&FEED.tag_at(dir.path()), b"a").unwrap();
        assert_eq!(
            FEED.load::<Vec<u32>>(dir.path()),
            Some((vec![1], Origin::Bundled))
        );
        let read: Vec<u32> = FEED
            .refresh_with(dir.path(), |tag| {
                assert_eq!(tag, None);
                page("[3]", "b")
            })
            .unwrap();
        assert_eq!(read, [3]);
    }
}
