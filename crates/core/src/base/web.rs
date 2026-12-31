use super::error::{Error, Result};
use super::files;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};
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
            "GitHub is temporarily blocking further requests from this address. Try again in an \
             hour"
                .into()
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

/// What GitHub answers more often to, once the user gives it.
static TOKEN: RwLock<Option<String>> = RwLock::new(None);

pub fn set_token(token: Option<String>) {
    *TOKEN.write().unwrap_or_else(PoisonError::into_inner) = token;
}

/// A question to `url`; only GitHub's own address is ever told the token.
fn asked(url: &str, limit: Duration) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
    let asked = agent(limit).get(url);
    let token = TOKEN.read().unwrap_or_else(PoisonError::into_inner);
    match &*token {
        Some(token) if url.starts_with("https://api.github.com/") => {
            asked.header("Authorization", format!("Bearer {token}"))
        }
        _ => asked,
    }
}

fn tag_of<T>(answer: &ureq::http::Response<T>) -> Option<String> {
    let tag = answer.headers().get("etag")?.to_str().ok()?;
    Some(tag.to_string())
}

/// None when the page is still the one `tag` names.
pub fn page(url: &str, tag: Option<&str>) -> Result<Option<Page>> {
    let mut asked = asked(url, PAGE);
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

/// A text of SteamGridDB's, the only one that is told the user's key to it.
pub fn text_with(url: &str, key: &str) -> Result<String> {
    if !url.starts_with("https://www.steamgriddb.com/api/") {
        return Err(Error::refused("The key is for SteamGridDB only"));
    }
    let asked = agent(PAGE).get(url);
    let asked = asked.header("Authorization", format!("Bearer {key}"));
    let mut answer = asked.call().map_err(|e| match e {
        ureq::Error::StatusCode(401 | 403) => {
            Error::refused("SteamGridDB does not accept this key")
        }
        e => failed(url, e),
    })?;
    let body = answer.body_mut().with_config().limit(MOST_PAGE);
    body.read_to_string().map_err(|e| failed(url, e))
}

/// A text as it is written in an address.
pub fn encoded(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                out.push(byte.into());
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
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
    let mut asked = asked(url, FILE);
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
        true => Err(Error::Network(format!("{url}: the file is empty"))),
        false => Ok(Some(File { bytes, tag })),
    }
}

/// A file too large to hold, written to `to`, and its tag. None when it is still the one `tag`
/// names.
pub fn download(url: &str, tag: Option<&str>, to: &Path) -> Result<Option<Option<String>>> {
    let mut asked = asked(url, LARGE_FILE);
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
    let size = std::io::copy(&mut body, &mut file).map_err(|e| {
        Error::Network(format!(
            "The download from {url} stopped before it finished: \
                                             {e}"
        ))
    })?;
    match size {
        0 => Err(Error::Network(format!("{url}: the file is empty"))),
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

fn picture_at(cache: &Path, url: &str) -> PathBuf {
    let ending = url.rsplit('.').next().filter(|e| e.len() <= 4);
    let name = files::sha256(url.as_bytes());
    cache
        .join("pictures")
        .join(format!("{}.{}", &name[..32], ending.unwrap_or("jpg")))
}

/// The first of these that is here.
pub fn picture_kept(cache: &Path, urls: &[String]) -> Option<PathBuf> {
    let mut places = urls.iter().map(|url| picture_at(cache, url));
    places.find(|at| at.is_file())
}

/// The first of these there is, downloaded where it is not here. One that is not there is not
/// asked for again for a month.
pub fn first_picture(cache: &Path, urls: &[String]) -> Option<PathBuf> {
    const MONTH: Duration = Duration::from_secs(30 * 24 * 60 * 60);
    for url in urls {
        let to = picture_at(cache, url);
        if to.is_file() {
            return Some(to);
        }
        let gone = to.with_extension("none");
        let asked = gone.metadata().and_then(|told| told.modified()).ok();
        if asked.is_some_and(|at| at.elapsed().is_ok_and(|since| since < MONTH)) {
            continue;
        }
        match bytes(url) {
            // A page that says there is none may be given as if it were one.
            Ok(bytes) if is_picture(&bytes) => {
                return files::write(&to, &bytes).is_ok().then_some(to);
            }
            Ok(_) | Err(Error::Missing(_)) => {
                let _ = files::write(&gone, b"");
            }
            // The next would be a worse one, and kept in its place.
            Err(_) => return None,
        }
    }
    None
}

fn is_picture(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG") || bytes.starts_with(b"\xff\xd8\xff")
}

/// A picture, kept once downloaded, as a file to show.
pub fn picture(cache: &Path, url: &str) -> Result<PathBuf> {
    let to = picture_at(cache, url);
    if !to.is_file() {
        files::write(&to, &bytes(url)?)?;
    }
    Ok(to)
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

/// What GitHub's API answers. It takes 60 questions an hour from an address.
fn api(cache: &Path, url: &str) -> Result<String> {
    answer(cache, url, FRESH)
}

/// The text at `url`, kept while it is `fresh`, and past that when there is no newer one to be had.
pub fn answer(cache: &Path, url: &str, fresh: Duration) -> Result<String> {
    answer_with(cache, url, fresh, text)
}

/// The same, asked for in another way than by its address alone.
pub fn answer_by(
    cache: &Path,
    url: &str,
    fresh: Duration,
    ask: impl Fn(&str) -> Result<String>,
) -> Result<String> {
    answer_with(cache, url, fresh, ask)
}

fn answer_at(cache: &Path, url: &str) -> PathBuf {
    let name = files::sha256(url.as_bytes());
    cache.join("answers").join(&name[..32])
}

/// The release last heard of, without asking.
pub fn kept_release(cache: &Path, url: &str) -> Option<Release> {
    kept_tagged(cache, url, "")
}

/// The first release of a list whose tag starts with `tag`, for a repository of many things.
pub fn kept_tagged(cache: &Path, url: &str, tag: &str) -> Option<Release> {
    read_release(
        url,
        &std::fs::read_to_string(answer_at(cache, url)).ok()?,
        tag,
    )
    .ok()
}

const FRESH: Duration = Duration::from_secs(10 * 60);

fn answer_with(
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
    tagged(cache, url, "")
}

pub fn tagged(cache: &Path, url: &str, tag: &str) -> Result<Release> {
    read_release(url, &api(cache, url)?, tag)
}

fn read_release(url: &str, answer: &str, tag: &str) -> Result<Release> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Answer {
        One(Release),
        Many(Vec<Release>),
    }
    let answer = serde_json::from_str(answer)
        .map_err(|e| Error::format(format!("{url} is not a release: {e}")))?;
    match answer {
        Answer::One(release) => Some(release).filter(|r| r.tag_name.starts_with(tag)),
        Answer::Many(releases) => releases
            .into_iter()
            .find(|r| !r.draft && r.tag_name.starts_with(tag)),
    }
    .ok_or_else(|| Error::format(format!("{url} has no release")))
}

/// Newest first, as GitHub gives them, drafts left out.
pub fn releases(cache: &Path, repository: &str) -> Result<Vec<Release>> {
    read_releases(repository, &api(cache, &releases_of(repository))?)
}

/// Those last heard of, without asking.
pub fn kept_releases(cache: &Path, repository: &str) -> Vec<Release> {
    let kept = std::fs::read_to_string(answer_at(cache, &releases_of(repository)));
    kept.ok()
        .and_then(|text| read_releases(repository, &text).ok())
        .unwrap_or_default()
}

fn releases_of(repository: &str) -> String {
    format!("https://api.github.com/repos/{repository}/releases?per_page=10")
}

fn read_releases(repository: &str, text: &str) -> Result<Vec<Release>> {
    let mut releases: Vec<Release> = serde_json::from_str(text)
        .map_err(|e| Error::format(format!("Releases for {repository}: {e}")))?;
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
            answer_with(dir.path(), "https://x", fresh, |_| {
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
