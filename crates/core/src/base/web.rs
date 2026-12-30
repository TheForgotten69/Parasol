use super::error::{Error, Result};
use super::files;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::time::Duration;

const PAGE: Duration = Duration::from_secs(20);
const FILE: Duration = Duration::from_secs(10 * 60);
const LARGE_FILE: Duration = Duration::from_secs(60 * 60);
const MOST_PAGE: u64 = 16 << 20;
const MOST_FILE: u64 = 512 << 20;
const MOST_LARGE_FILE: u64 = 4 << 30;
const AGENT: &str = concat!("Parasol/", env!("CARGO_PKG_VERSION"));

pub struct Page {
    pub text: String,
    pub tag: Option<String>,
}

fn failed(url: &str, e: ureq::Error) -> Error {
    let host = url.split('/').nth(2).unwrap_or(url);
    if matches!(e, ureq::Error::StatusCode(404)) {
        return Error::Missing(url.into());
    }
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

fn tag_of<T>(answer: &ureq::http::Response<T>) -> Option<String> {
    let tag = answer.headers().get("etag")?.to_str().ok()?;
    Some(tag.to_string())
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
    let tag = tag_of(&answer);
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

pub struct File {
    pub bytes: Vec<u8>,
    pub tag: Option<String>,
}

pub fn bytes(url: &str) -> Result<Vec<u8>> {
    file(url, None)?
        .map(|file| file.bytes)
        .ok_or_else(|| Error::Network(format!("{url}: no answer")))
}

/// None when the file is still the one `tag` names.
pub fn file(url: &str, tag: Option<&str>) -> Result<Option<File>> {
    let mut asked = agent(FILE).get(url);
    if let Some(tag) = tag {
        asked = asked.header("If-None-Match", tag);
    }
    // reshade.me gives its installer only to a visitor of its own page.
    if url.starts_with("https://reshade.me/") {
        asked = asked.header("Referer", "https://reshade.me/");
    }
    let mut answer = asked.call().map_err(|e| failed(url, e))?;
    if answer.status() == 304 {
        return Ok(None);
    }
    let tag = tag_of(&answer);
    let bytes = answer
        .body_mut()
        .with_config()
        .limit(MOST_FILE)
        .read_to_vec()
        .map_err(|e| failed(url, e))?;
    match bytes.is_empty() {
        true => Err(Error::Network(format!("{url}: an empty file"))),
        false => Ok(Some(File { bytes, tag })),
    }
}

/// A file too large to hold, written to `to`, and its tag. None when it is still the one `tag`
/// names.
pub fn download(url: &str, tag: Option<&str>, to: &Path) -> Result<Option<Option<String>>> {
    let mut asked = agent(LARGE_FILE).get(url);
    if let Some(tag) = tag {
        asked = asked.header("If-None-Match", tag);
    }
    let mut answer = asked.call().map_err(|e| failed(url, e))?;
    if answer.status() == 304 {
        return Ok(None);
    }
    let tag = tag_of(&answer);
    let broken = |e| Error::file(to, e);
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder).map_err(broken)?;
    }
    let mut file = std::fs::File::create(to).map_err(broken)?;
    let mut body = answer
        .body_mut()
        .with_config()
        .limit(MOST_LARGE_FILE)
        .reader();
    let size = std::io::copy(&mut body, &mut file)
        .map_err(|e| Error::Network(format!("{url} stopped half way: {e}")))?;
    match size {
        0 => Err(Error::Network(format!("{url}: an empty file"))),
        _ => Ok(Some(tag)),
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

/// `sha256` is none where the project gives no checksum.
pub fn check(name: &str, bytes: &[u8], sha256: Option<&str>) -> Result<()> {
    sha256.map_or(Ok(()), |sha256| checked(name, bytes, sha256))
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

/// What GitHub's API answers. It takes 60 questions an hour from an address, so an answer is
/// kept for a while, and used past that when there is no newer one to be had.
fn api(cache: &Path, url: &str) -> Result<String> {
    api_with(cache, url, FRESH, text)
}

fn answer_at(cache: &Path, url: &str) -> PathBuf {
    let name = files::sha256(url.as_bytes());
    cache.join("github").join(&name[..32])
}

/// The release last heard of, without asking.
pub fn kept_release(cache: &Path, url: &str) -> Option<Release> {
    serde_json::from_slice(&std::fs::read(answer_at(cache, url)).ok()?).ok()
}

const FRESH: Duration = Duration::from_secs(10 * 60);

fn api_with(
    cache: &Path,
    url: &str,
    fresh: Duration,
    ask: impl Fn(&str) -> Result<String>,
) -> Result<String> {
    let at = answer_at(cache, url);
    let kept = std::fs::read_to_string(&at).ok();
    let age = std::fs::metadata(&at)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|written| written.elapsed().ok());
    if let Some(kept) = &kept
        && age.is_some_and(|age| age < fresh)
    {
        return Ok(kept.clone());
    }
    match (ask(url), kept) {
        (Ok(answer), _) => {
            files::write(&at, answer.as_bytes())?;
            Ok(answer)
        }
        (Err(_), Some(kept)) => Ok(kept),
        (Err(e), None) => Err(e),
    }
}

/// The one that `url`, of GitHub's API, answers with: a release, or a list with it first.
pub fn release_at(cache: &Path, url: &str) -> Result<Release> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Answer {
        One(Release),
        Many(Vec<Release>),
    }
    let answer = serde_json::from_str(&api(cache, url)?)
        .map_err(|e| Error::format(format!("{url} is not a release: {e}")))?;
    match answer {
        Answer::One(release) => Some(release),
        Answer::Many(releases) => releases.into_iter().find(|r| !r.draft),
    }
    .ok_or_else(|| Error::format(format!("{url} has no release")))
}

/// Newest first, as GitHub gives them, drafts left out.
pub fn releases(cache: &Path, repository: &str) -> Result<Vec<Release>> {
    let url = format!("https://api.github.com/repos/{repository}/releases?per_page=10");
    let mut releases: Vec<Release> = serde_json::from_str(&api(cache, &url)?)
        .map_err(|e| Error::format(format!("{repository}'s releases: {e}")))?;
    releases.retain(|r| !r.draft);
    Ok(releases)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_is_asked_once_in_a_while() {
        let dir = tempfile::tempdir().unwrap();
        let ask = |fresh, answer: Result<&str>| {
            let answer = answer.map(String::from).map_err(|e| e.to_string());
            api_with(dir.path(), "https://x", fresh, |_| {
                answer.clone().map_err(Error::Network)
            })
        };
        let refused = || Err(Error::Network("refused".into()));
        let old = Duration::ZERO;
        assert!(ask(FRESH, refused()).is_err());
        assert_eq!(ask(FRESH, Ok("1")).unwrap(), "1");
        assert_eq!(ask(FRESH, Ok("2")).unwrap(), "1");
        assert_eq!(ask(old, Ok("2")).unwrap(), "2");
        assert_eq!(ask(old, refused()).unwrap(), "2");
    }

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
