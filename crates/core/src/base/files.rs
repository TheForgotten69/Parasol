use super::error::{Error, Result};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A lock only one has at a time, also between two Parasols; let go of when dropped.
pub struct Held(std::fs::File);

impl Held {
    fn open(at: &Path) -> Result<std::fs::File> {
        let failed = |e| Error::file(at, e);
        if let Some(folder) = at.parent() {
            std::fs::create_dir_all(folder).map_err(failed)?;
        }
        std::fs::File::create(at).map_err(failed)
    }

    /// None while another has it.
    pub fn now(at: &Path) -> Result<Option<Self>> {
        let file = Self::open(at)?;
        Ok(file.try_lock().is_ok().then(|| Self(file)))
    }

    pub fn wait(at: &Path) -> Result<Self> {
        let file = Self::open(at)?;
        file.lock().map_err(|e| Error::file(at, e))?;
        Ok(Self(file))
    }
}

impl Drop for Held {
    /// Closing it is not enough: a program that is just being started holds a copy of it.
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

pub fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| Error::file(path, e))
}

pub fn read_text(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|e| Error::file(path, e))
}

/// `path` holds all of `contents` or what it held before. A link is followed, not replaced.
pub fn write(path: &Path, contents: &[u8]) -> Result<()> {
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let failed = |e| Error::file(path, e);
    if let Some(folder) = real.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    let partial = partial_beside(&real);
    let before = std::fs::metadata(&real).ok().map(|m| m.permissions());
    let written = std::fs::File::create(&partial).and_then(|mut file| {
        file.write_all(contents)?;
        // Without the sync a power cut can leave an empty file behind the rename.
        file.sync_all()?;
        drop(file);
        if let Some(before) = before {
            std::fs::set_permissions(&partial, before)?;
        }
        std::fs::rename(&partial, &real)
    });
    if written.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    written.map_err(failed)
}

pub fn partial_beside(path: &Path) -> PathBuf {
    static NTH: AtomicU64 = AtomicU64::new(0);
    let mut name = path.as_os_str().to_os_string();
    let nth = NTH.fetch_add(1, Ordering::Relaxed);
    name.push(format!(".parasol-{}-{nth}", std::process::id()));
    name.into()
}

pub fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let text = serde_json::to_vec_pretty(value)
        .map_err(|e| Error::format(format!("{}: {e}", path.display())))?;
    write(path, &text)
}

/// Changes a launcher's settings, and keeps the file as it was beside it.
pub fn change_json(path: &Path, change: impl FnOnce(&mut Value) -> Result<()>) -> Result<()> {
    let before = read(path)?;
    let mut all = serde_json::from_slice(&before)
        .map_err(|e| Error::format(format!("{}: {e}", path.display())))?;
    change(&mut all)?;
    write(&path.with_extension("json.parasol-backup"), &before)?;
    write_json(path, &all)
}

/// Nothing when there is no such file.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let text = match std::fs::read(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::file(path, e)),
    };
    serde_json::from_slice(&text)
        .map(Some)
        .map_err(|e| Error::format(format!("{}: {e}", path.display())))
}

pub fn remove(path: &Path) -> Result<()> {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    match std::fs::remove_file(path) {
        Err(e) if !matches!(e.kind(), NotFound | NotADirectory) => Err(Error::file(path, e)),
        _ => Ok(()),
    }
}

pub fn sha256(contents: &[u8]) -> String {
    hex(&Sha256::digest(contents))
}

pub fn sha256_of(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    let failed = |e| Error::file(path, e);
    let mut file = std::fs::File::open(path).map_err(failed)?;
    let mut piece = vec![0; 1 << 20];
    loop {
        match std::io::Read::read(&mut file, &mut piece).map_err(failed)? {
            0 => return Ok(hex(&hash.finalize())),
            size => hash.update(&piece[..size]),
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// `name`, refused where it is more than the name of one file.
pub fn plain(name: &str) -> Result<&str> {
    let is_plain = matches!(
        Path::new(name).components().collect::<Vec<_>>()[..],
        [Component::Normal(_)]
    );
    match is_plain && !name.contains([':', '/', '\\']) {
        true => Ok(name),
        false => Err(Error::refused(format!(
            "Path is not inside a game folder: {name}"
        ))),
    }
}

/// `relative` below `root`, each part matched whatever its case: Wine finds `DXGI.dll` where
/// `dxgi.dll` is asked for, so writing both would leave two files it takes for one.
pub fn resolve(root: &Path, relative: &str) -> Result<PathBuf> {
    let mut at = root.to_path_buf();
    for part in relative.replace('\\', "/").split('/') {
        if part.is_empty() {
            continue;
        }
        at = existing(&at, plain(part)?)?.unwrap_or_else(|| at.join(part));
    }
    // A link inside the game may lead out of it, also to where nothing is yet.
    let real = |path: &Path| std::fs::canonicalize(path).ok();
    if let (Some(root), Some(found)) = (real(root), at.ancestors().find_map(real))
        && !found.starts_with(&root)
    {
        return Err(Error::refused(format!(
            "{relative} points outside {}",
            root.display()
        )));
    }
    Ok(at)
}

fn existing(folder: &Path, name: &str) -> Result<Option<PathBuf>> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Ok(None);
    };
    let mut same = entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))
        .map(|e| e.path());
    match (same.next(), same.next()) {
        (Some(a), Some(b)) => Err(Error::refused(format!(
            "{} and {} differ only in uppercase and lowercase letters. Remove one",
            a.display(),
            b.display()
        ))),
        (found, _) => Ok(found),
    }
}

/// Letters and digits only, in lower case: stores and RHI differ in marks like ™ and in spacing.
pub fn plain_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_found_whatever_its_case() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("Bin/Win64")).unwrap();
        std::fs::write(dir.path().join("Bin/Win64/DXGI.DLL"), "x").unwrap();
        let found = resolve(dir.path(), "bin\\win64\\dxgi.dll").unwrap();
        assert_eq!(found, dir.path().join("Bin/Win64/DXGI.DLL"));
        let new = resolve(dir.path(), "bin/new.dll").unwrap();
        assert_eq!(new, dir.path().join("Bin/new.dll"));
    }

    #[test]
    fn a_path_out_of_the_game_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        for path in ["../x", "a/../../x", "C:\\x", "./x"] {
            assert!(resolve(dir.path(), path).is_err(), "{path}");
        }
    }

    #[test]
    fn a_link_out_of_the_game_is_refused() {
        let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::os::unix::fs::symlink(out.path(), dir.path().join("mods")).unwrap();
        assert!(resolve(dir.path(), "mods").is_err());
        assert!(resolve(dir.path(), "mods/new.dll").is_err());
        assert!(resolve(dir.path(), "mods/sub/new.dll").is_err());
        assert!(resolve(dir.path(), "new/new.dll").is_ok());
    }

    #[test]
    fn two_names_that_differ_in_case_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.dll"), "").unwrap();
        std::fs::write(dir.path().join("A.dll"), "").unwrap();
        assert!(resolve(dir.path(), "a.dll").is_err());
    }

    #[test]
    fn a_write_leaves_only_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/file");
        write(&path, b"one").unwrap();
        write(&path, b"two").unwrap();
        assert_eq!(read(&path).unwrap(), b"two");
        assert_eq!(
            std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
            1
        );
    }
}
