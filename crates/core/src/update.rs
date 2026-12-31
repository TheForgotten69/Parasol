//! Parasol's own updates, for an AppImage: a package is updated by what installed it.

use crate::base::error::{Error, Result};
use crate::base::{files, web};
use std::path::{Path, PathBuf};

pub(crate) const REPOSITORY: &str = "TheForgotten69/Parasol";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct Update {
    pub version: String,
    asset: web::Asset,
}

fn numbers(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.trim_start_matches('v').split('.').map(str::parse);
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(Ok(a)), Some(Ok(b)), Some(Ok(c)), None) => Some([a, b, c]),
        _ => None,
    }
}

/// The AppImage this program runs from.
pub fn image() -> Option<PathBuf> {
    let image = PathBuf::from(std::env::var_os("APPIMAGE")?);
    // Set for every program an AppImage starts, so it may be another's.
    let own = std::env::var_os("APPDIR").map(PathBuf::from)?;
    let inside = std::env::current_exe().is_ok_and(|exe| exe.starts_with(own));
    (inside && image.is_file()).then_some(image)
}

/// The newer version last heard of, for a Parasol that can update itself.
pub fn available(cache: &Path) -> Option<Update> {
    image()?;
    newer(web::kept_releases(cache, REPOSITORY), VERSION)
}

fn newer(releases: Vec<web::Release>, than: &str) -> Option<Update> {
    let than = numbers(than)?;
    releases
        .into_iter()
        .filter(|release| !release.prerelease)
        .filter_map(|release| Some((numbers(&release.tag_name)?, release)))
        .filter(|(version, _)| *version > than)
        .max_by_key(|(version, _)| *version)
        .and_then(|(_, release)| {
            let asset = release
                .assets
                .into_iter()
                .find(|a| a.name.starts_with("Parasol-") && a.name.ends_with("-x86_64.AppImage"))?;
            Some(Update {
                version: release.tag_name.trim_start_matches('v').to_string(),
                asset,
            })
        })
}

/// The new one is used from the next start: this one keeps running from the file it opened.
pub fn install(update: &Update, image: &Path) -> Result<()> {
    let sum = update
        .asset
        .sha256()
        .ok_or_else(|| Error::format("The update has no checksum, so it was not used"))?;
    let bytes = web::bytes(&update.asset.browser_download_url)?;
    if files::sha256(&bytes) != sum.to_ascii_lowercase() || !bytes.starts_with(b"\x7fELF") {
        return Err(Error::format(
            "The update does not match its checksum, so it was not used",
        ));
    }
    files::write(image, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, prerelease: bool) -> web::Release {
        serde_json::from_value(serde_json::json!({
            "tag_name": tag, "prerelease": prerelease, "assets": [{
                "name": format!("Parasol-{tag}-x86_64.AppImage"),
                "browser_download_url": "https://x", "digest": "sha256:00"
            }]
        }))
        .unwrap()
    }

    #[test]
    fn only_a_newer_release_is_offered() {
        let releases = || {
            vec![
                release("v0.9.0", false),
                release("v0.10.0", false),
                release("v1.0.0", true),
                release("nightly", false),
            ]
        };
        assert_eq!(newer(releases(), "0.9.0").unwrap().version, "0.10.0");
        assert!(newer(releases(), "0.10.0").is_none());
        assert!(newer(releases(), "0.11.0").is_none());
    }
}
