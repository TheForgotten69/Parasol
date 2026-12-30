use super::error::{Error, Result};
use super::files;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::time::Duration;

const PAGE: Duration = Duration::from_secs(20);
const FILE: Duration = Duration::from_secs(10 * 60);
const MOST_PAGE: u64 = 16 << 20;
const MOST_FILE: u64 = 512 << 20;
const AGENT: &str = concat!("Parasol/", env!("CARGO_PKG_VERSION"));

pub struct Page {
    pub text: String,
    pub tag: Option<String>,
}

fn failed(url: &str, e: ureq::Error) -> Error {
    let host = url.split('/').nth(2).unwrap_or(url);
    Error::Network(match e {
        ureq::Error::StatusCode(403 | 429) if host == "api.github.com" => {
            "GitHub refuses more requests from this address for now; try again in an hour".into()
        }
        e => format!("{host}: {e}"),
    })
}

fn agent(limit: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(limit))
        .https_only(true)
        .user_agent(AGENT)
        .build()
        .into()
}

/// None when the page is still the one `tag` names.
pub fn page(url: &str, tag: Option<&str>) -> Result<Option<Page>> {
    let mut asked = agent(PAGE).get(url);
    if let Some(tag) = tag {
        asked = asked.header("If-None-Match", tag);
    }
    let mut answer = asked.call().map_err(|e| failed(url, e))?;
    if answer.status() == 304 {
        return Ok(None);
    }
    let tag = answer
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    let text = answer
        .body_mut()
        .with_config()
        .limit(MOST_PAGE)
        .read_to_string()
        .map_err(|e| failed(url, e))?;
    Ok(Some(Page { text, tag }))
}

pub fn text(url: &str) -> Result<String> {
    page(url, None)?
        .map(|page| page.text)
        .ok_or_else(|| Error::Network(format!("{url}: no answer")))
}

pub fn bytes(url: &str) -> Result<Vec<u8>> {
    let mut asked = agent(FILE).get(url);
    // reshade.me gives its installer only to a visitor of its own page.
    if url.starts_with("https://reshade.me/") {
        asked = asked.header("Referer", "https://reshade.me/");
    }
    let mut answer = asked.call().map_err(|e| failed(url, e))?;
    let bytes = answer
        .body_mut()
        .with_config()
        .limit(MOST_FILE)
        .read_to_vec()
        .map_err(|e| failed(url, e))?;
    match bytes.is_empty() {
        true => Err(Error::Network(format!("{url}: an empty file"))),
        false => Ok(bytes),
    }
}

fn checked(name: &str, bytes: &[u8], sha256: &str) -> Result<()> {
    match files::sha256(bytes).eq_ignore_ascii_case(sha256) {
        true => Ok(()),
        false => Err(Error::format(format!(
            "{name} does not match its checksum, so it was not used"
        ))),
    }
}

/// A file whose address names one version of it, kept in `cache` once downloaded.
pub fn kept(cache: &Path, url: &str, sha256: Option<&str>) -> Result<Vec<u8>> {
    let name = url.rsplit('/').next().unwrap_or(url);
    let path: PathBuf = cache
        .join("downloads")
        .join(&files::sha256(url.as_bytes())[..32]);
    if let Ok(bytes) = std::fs::read(&path)
        && sha256.is_none_or(|sha256| checked(name, &bytes, sha256).is_ok())
    {
        return Ok(bytes);
    }
    let bytes = self::bytes(url)?;
    if let Some(sha256) = sha256 {
        checked(name, &bytes, sha256)?;
    }
    files::write(&path, &bytes)?;
    Ok(bytes)
}

#[derive(Clone, Debug, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
    /// `sha256:…`; absent on files uploaded before GitHub kept one.
    #[serde(default)]
    pub digest: Option<String>,
}

impl Asset {
    pub fn sha256(&self) -> Option<&str> {
        self.digest.as_deref()?.strip_prefix("sha256:")
    }
}

/// Newest first, as GitHub gives them, drafts left out.
pub fn releases(repository: &str) -> Result<Vec<Release>> {
    let url = format!("https://api.github.com/repos/{repository}/releases?per_page=10");
    let mut releases: Vec<Release> = serde_json::from_str(&text(&url)?)
        .map_err(|e| Error::format(format!("{repository}'s releases: {e}")))?;
    releases.retain(|r| !r.draft);
    Ok(releases)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_download_that_changed_is_not_used() {
        let dir = tempfile::tempdir().unwrap();
        // Refused by `https_only`, so nothing is asked of the network.
        let url = "http://localhost/file-1.zip";
        let at = dir
            .path()
            .join("downloads")
            .join(&files::sha256(url.as_bytes())[..32]);
        files::write(&at, b"right").unwrap();
        let sum = files::sha256(b"right");
        assert_eq!(kept(dir.path(), url, Some(&sum)).unwrap(), b"right");
        files::write(&at, b"wrong").unwrap();
        assert!(kept(dir.path(), url, Some(&sum)).is_err());
    }
}
