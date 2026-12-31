use super::error::{Error, Result};
use super::files;
use super::version::numbers;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{PoisonError, RwLock};
use std::time::Duration;

const PAGE: Duration = Duration::from_secs(20);
const FILE: Duration = Duration::from_secs(10 * 60);
const LARGE_FILE: Duration = Duration::from_secs(60 * 60);
const MOST_PAGE: u64 = 16 << 20;
const MOST_FILE: u64 = 512 << 20;
const MOST_LARGE_FILE: u64 = 4 << 30;
const AGENT: &str = concat!("Parasol/", env!("CARGO_PKG_VERSION"));
const GITHUB: &str = "https://api.github.com/";
/// What GitHub's API tells of its repositories starts so.
pub const REPOSITORIES: &str = "https://api.github.com/repos/";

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
/// It refuses one that ran out, also for what it tells anyone.
static IS_REFUSED: AtomicBool = AtomicBool::new(false);

pub fn set_token(token: Option<String>) {
    *TOKEN.write().unwrap_or_else(PoisonError::into_inner) = token;
    IS_REFUSED.store(false, Ordering::Relaxed);
}

/// Whether GitHub no longer takes the user's token. It is asked without one then.
pub fn is_token_refused() -> bool {
    IS_REFUSED.load(Ordering::Relaxed)
}

/// A question to `url`; only GitHub's own address is ever told the token.
fn asked(url: &str, limit: Duration) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
    let asked = agent(limit).get(url);
    let token = TOKEN.read().unwrap_or_else(PoisonError::into_inner);
    match &*token {
        Some(token) if url.starts_with(GITHUB) && !is_token_refused() => {
            asked.header("Authorization", format!("Bearer {token}"))
        }
        _ => asked,
    }
}

/// The answer to a question, which is empty (304) when it is still the one `tag` names.
fn answer_of(
    url: &str,
    limit: Duration,
    tag: Option<&str>,
) -> Result<ureq::http::Response<ureq::Body>> {
    let ask = || {
        let mut asked = asked(url, limit);
        if let Some(tag) = tag {
            asked = asked.header("If-None-Match", tag);
        }
        // reshade.me gives its installer only to a visitor of its own page.
        if url.starts_with("https://reshade.me/") {
            asked = asked.header("Referer", "https://reshade.me/");
        }
        asked.call()
    };
    let answer = match ask() {
        Err(ureq::Error::StatusCode(401)) if url.starts_with(GITHUB) => {
            IS_REFUSED.store(true, Ordering::Relaxed);
            ask()
        }
        answer => answer,
    };
    answer.map_err(|e| failed(url, e))
}

fn tag_of<T>(answer: &ureq::http::Response<T>) -> Option<String> {
    let tag = answer.headers().get("etag")?.to_str().ok()?;
    Some(tag.to_string())
}

/// None when the page is still the one `tag` names.
pub fn page(url: &str, tag: Option<&str>) -> Result<Option<Page>> {
    let mut answer = answer_of(url, PAGE, tag)?;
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
    let mut answer = answer_of(url, FILE, tag)?;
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
    let mut answer = answer_of(url, LARGE_FILE, tag)?;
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
    same(name, &files::sha256(bytes), sha256)
}

/// The same for a file on disk.
pub fn checked_file(name: &str, path: &Path, sha256: &str) -> Result<()> {
    same(name, &files::sha256_of(path)?, sha256)
}

fn same(name: &str, is: &str, wanted: &str) -> Result<()> {
    match is.eq_ignore_ascii_case(wanted) {
        true => Ok(()),
        false => Err(Error::format(format!(
            "{name} does not match its checksum, so it was not used"
        ))),
    }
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

/// The file at `url` with this checksum, kept in `cache` once downloaded.
pub fn kept(cache: &Path, url: &str, sha256: &str) -> Result<Vec<u8>> {
    let name = url.rsplit('/').next().unwrap_or(url);
    let path: PathBuf = cache
        .join("downloads")
        .join(&files::sha256(url.as_bytes())[..32]);
    if let Ok(bytes) = std::fs::read(&path)
        && checked(name, &bytes, sha256).is_ok()
    {
        return Ok(bytes);
    }
    let bytes = self::bytes(url)?;
    checked(name, &bytes, sha256)?;
    files::write(&path, &bytes)?;
    Ok(bytes)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
    /// `sha256:…`; absent on files uploaded before GitHub kept one.
    #[serde(default)]
    pub digest: Option<String>,
}

/// The checksum in GitHub's `sha256:…`.
pub fn sha256_in(digest: &str) -> Option<&str> {
    digest.strip_prefix("sha256:")
}

impl Asset {
    pub fn sha256(&self) -> Option<&str> {
        sha256_in(self.digest.as_deref()?)
    }
}

/// What GitHub's API answers. It takes 60 questions an hour from an address.
pub fn api(cache: &Path, url: &str) -> Result<String> {
    answer(cache, url, FRESH)
}

/// The text at `url`, kept while it is `fresh`, and past that when there is no newer one to be had.
pub fn answer(cache: &Path, url: &str, fresh: Duration) -> Result<String> {
    answer_with(cache, url, fresh, text_of)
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

/// The highest version among the releases whose tag starts with `tag`, for a repository of many
/// things.
pub fn kept_tagged(cache: &Path, url: &str, tag: &str) -> Option<Release> {
    read_release(
        url,
        &std::fs::read_to_string(answer_at(cache, url)).ok()?,
        tag,
    )
    .ok()
}

const FRESH: Duration = Duration::from_secs(10 * 60);
/// The end of an address that is read to its last page.
const EVERY: &str = "/releases?per_page=100";

/// GitHub's address of all releases there are of a repository.
pub fn all_releases_of(repository: &str) -> String {
    format!("{REPOSITORIES}{repository}{EVERY}")
}

/// The text at `url`; of `all_releases_of`, what Parasol reads of every page, as one list.
fn text_of(url: &str) -> Result<String> {
    match url.ends_with(EVERY) {
        true => every_page(url, text),
        false => text(url),
    }
}

fn every_page(url: &str, ask: impl Fn(&str) -> Result<String>) -> Result<String> {
    const IN_A_PAGE: usize = 100;
    const MOST_PAGES: usize = 30;
    let failed = |e| Error::format(format!("{url} is not a list of releases: {e}"));
    let mut all: Vec<Release> = Vec::new();
    for nth in 1..=MOST_PAGES {
        let page = ask(&format!("{url}&page={nth}"))?;
        let page: Vec<Release> = serde_json::from_str(&page).map_err(failed)?;
        let is_last = page.len() < IN_A_PAGE;
        all.extend(page);
        if is_last {
            break;
        }
    }
    serde_json::to_string(&all).map_err(failed)
}

/// Has what is kept of `url` be `fresh`. Where that fails, what was kept stays.
fn renew(
    cache: &Path,
    url: &str,
    fresh: Duration,
    ask: impl Fn(&str) -> Result<String>,
) -> Result<()> {
    let at = answer_at(cache, url);
    let written = std::fs::metadata(&at).and_then(|m| m.modified()).ok();
    let age = written.and_then(|written| written.elapsed().ok());
    if age.is_some_and(|age| age < fresh) {
        return Ok(());
    }
    files::write(&at, ask(url)?.as_bytes())
}

fn answer_with(
    cache: &Path,
    url: &str,
    fresh: Duration,
    ask: impl Fn(&str) -> Result<String>,
) -> Result<String> {
    let renewed = renew(cache, url, fresh, ask);
    let kept = files::read_text(&answer_at(cache, url));
    kept.or_else(|unread| renewed.and(Err(unread)))
}

/// Asks what `kept_release` and `kept_releases` tell from then on. Unlike `release_at`, it tells
/// when there was no answer.
pub fn ask(cache: &Path, url: &str) -> Result<()> {
    renew(cache, url, FRESH, text_of)
}

/// The same, however lately it was asked.
pub fn ask_again(cache: &Path, url: &str) -> Result<()> {
    renew(cache, url, Duration::ZERO, text_of)
}

/// The one that `url`, of GitHub's API, answers with: a release, or a list with it first.
pub fn release_at(cache: &Path, url: &str) -> Result<Release> {
    tagged(cache, url, "")
}

pub fn tagged(cache: &Path, url: &str, tag: &str) -> Result<Release> {
    read_release(url, &api(cache, url)?, tag)
}

fn read_release(url: &str, answer: &str, tag: &str) -> Result<Release> {
    // Not one type for both: serde would hold all of an answer, which may be 1 MB, to choose.
    let failed = |e| Error::format(format!("{url} is not a release: {e}"));
    let releases: Vec<Release> = match answer.trim_start().starts_with('[') {
        true => serde_json::from_str(answer).map_err(failed)?,
        false => vec![serde_json::from_str(answer).map_err(failed)?],
    };
    let mut found = releases
        .into_iter()
        .filter(|r| !r.draft && r.tag_name.starts_with(tag));
    let found = match tag.is_empty() {
        true => found.next(),
        // GitHub goes by date, which is not always the order of the versions.
        false => found.rev().max_by_key(|r| {
            let version = &r.tag_name[tag.len()..];
            numbers(version.trim_start_matches(|c: char| !c.is_ascii_digit()))
        }),
    };
    found.ok_or_else(|| Error::format(format!("{url} has no release")))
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

/// GitHub's address of a release: `latest`, or `tags/` and its tag.
pub fn release_of(repository: &str, release: &str) -> String {
    format!("{REPOSITORIES}{repository}/releases/{release}")
}

/// GitHub's address of the release a file is in, and the file's name there. RenoDX's forks put
/// the same files on their pages and in a release called `snapshot`, and only that has checksums.
pub fn release_with(url: &str) -> Option<(String, &str)> {
    if let Some(rest) = url.strip_prefix("https://github.com/") {
        let (repository, rest) = rest.split_once("/releases/")?;
        return match rest.split('/').collect::<Vec<_>>()[..] {
            ["download", tag, name] => Some((release_of(repository, &format!("tags/{tag}")), name)),
            ["latest", "download", name] => Some((release_of(repository, "latest"), name)),
            _ => None,
        };
    }
    let (owner, rest) = url.strip_prefix("https://")?.split_once(".github.io/")?;
    let (project, name) = rest.split_once('/')?;
    let is_file = !owner.contains(['.', '/']) && !name.contains('/');
    is_file.then(|| {
        (
            release_of(&format!("{owner}/{project}"), "tags/snapshot"),
            name,
        )
    })
}

/// Where `releases` asks.
pub fn releases_of(repository: &str) -> String {
    format!("{REPOSITORIES}{repository}/releases?per_page=10")
}

fn read_releases(repository: &str, text: &str) -> Result<Vec<Release>> {
    let mut releases: Vec<Release> = serde_json::from_str(text)
        .map_err(|e| Error::format(format!("Releases for {repository}: {e}")))?;
    releases.retain(|r| !r.draft);
    Ok(releases)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// As if GitHub had said this just now.
    pub(crate) fn answered(cache: &Path, url: &str, answer: &str) {
        files::write(&answer_at(cache, url), answer.as_bytes()).unwrap();
    }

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
        // The same, where it matters whether there was an answer.
        let failed = renew(dir.path(), "https://x", old, |_| {
            Err(Error::Network("refused".into()))
        });
        assert!(failed.is_err());
    }

    #[test]
    fn the_highest_version_of_all_pages_is_found() {
        let url = all_releases_of("a/b");
        let page = |tags: &[String]| {
            let all = tags
                .iter()
                .map(|tag| serde_json::json!({ "tag_name": tag, "body": "long" }));
            serde_json::Value::from(all.collect::<Vec<_>>()).to_string()
        };
        let first: Vec<String> = (0..100).map(|nth| format!("other-{nth}")).collect();
        let second = ["fix-1.9", "fix-1.10.2", "fix-1.10", "fixed-2"].map(String::from);
        let every = every_page(&url, |asked| match asked.rsplit_once("&page=") {
            Some((_, "1")) => Ok(page(&first)),
            Some((_, "2")) => Ok(page(&second)),
            _ => Err(Error::Missing(asked.into())),
        })
        .unwrap();
        let found = |tag| read_release(&url, &every, tag).map(|release| release.tag_name);
        assert_eq!(found("fix-").unwrap(), "fix-1.10.2");
        assert_eq!(found("").unwrap(), "other-0");
        assert!(found("none-").is_err());
        // A page that is not there is told, not taken for the end.
        assert!(every_page(&url, |_| Err(Error::Missing("x".into()))).is_err());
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
        assert_eq!(kept(dir.path(), url, &sum).unwrap(), b"right");
        files::write(&at, b"wrong").unwrap();
        assert!(kept(dir.path(), url, &sum).is_err());
    }

    #[test]
    fn a_files_release_is_told_by_its_address() {
        let api = |rest: &str| format!("https://api.github.com/repos/{rest}");
        for (url, expected) in [
            (
                "https://github.com/a/b/releases/download/v1/c.zip",
                Some((api("a/b/releases/tags/v1"), "c.zip")),
            ),
            (
                "https://github.com/a/b/releases/latest/download/c.zip",
                Some((api("a/b/releases/latest"), "c.zip")),
            ),
            (
                "https://a.github.io/renodx/renodx-c.addon64",
                Some((api("a/renodx/releases/tags/snapshot"), "renodx-c.addon64")),
            ),
            ("https://github.com/a/b/archive/refs/heads/main.zip", None),
            ("https://a.b/github.io/renodx/c.addon64", None),
            ("https://reshade.me/downloads/c.exe", None),
        ] {
            assert_eq!(release_with(url), expected, "{url}");
        }
    }
}
