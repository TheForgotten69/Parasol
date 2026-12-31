//! Archives read in memory. Nothing is unpacked to disk, so a path in one can do no harm until
//! `files::resolve` has checked it.

use super::error::{Error, Result};
use std::io::{Cursor, Read};
use std::path::Path;

/// A path with forward slashes, and what it holds.
pub type Entry = (String, Vec<u8>);

const MOST: u64 = 1 << 30;

fn broken(what: &str) -> impl Fn(&dyn std::fmt::Display) -> Error {
    move |e| Error::format(format!("the {what} archive could not be read: {e}"))
}

fn too_large() -> Error {
    Error::format("an archive exceeds the size limit for a component")
}

/// Each file of a zip on disk that `place` has a place for, one at a time: a shader pack may
/// hold more than fits in memory.
pub fn zip_file(
    path: &Path,
    place: impl Fn(&str) -> Option<String>,
    mut put: impl FnMut(&str, &mut dyn Read) -> Result<()>,
) -> Result<()> {
    const MOST_ON_DISK: u64 = 8 << 30;
    let broken = broken("zip");
    let file = std::fs::File::open(path).map_err(|e| Error::file(path, e))?;
    let mut archive =
        zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|e| broken(&e))?;
    let mut left = MOST_ON_DISK;
    for nth in 0..archive.len() {
        let file = archive.by_index(nth).map_err(|e| broken(&e))?;
        let name = file.name().map_err(|e| broken(&e))?.replace('\\', "/");
        let Some(at) = place(&name).filter(|_| !file.is_dir()) else {
            continue;
        };
        let mut contents = file.take(left);
        put(&at, &mut contents)?;
        left = contents.limit();
        if left == 0 {
            return Err(too_large());
        }
    }
    Ok(())
}

/// The archive may stand after a program, as in ReShade's installer.
pub fn zip(bytes: &[u8], wanted: impl Fn(&str) -> bool) -> Result<Vec<Entry>> {
    let broken = broken("zip");
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| broken(&e))?;
    let (mut out, mut total) = (Vec::new(), 0);
    for nth in 0..archive.len() {
        let file = archive.by_index(nth).map_err(|e| broken(&e))?;
        let name = file.name().map_err(|e| broken(&e))?.replace('\\', "/");
        if file.is_dir() || !wanted(&name) {
            continue;
        }
        let mut contents = Vec::new();
        file.take(MOST - total + 1)
            .read_to_end(&mut contents)
            .map_err(|e| broken(&e))?;
        total += contents.len() as u64;
        if total > MOST {
            return Err(too_large());
        }
        out.push((name, contents));
    }
    Ok(out)
}

/// The archive may stand after a program, as in Firefox's installer.
pub fn seven_zip(bytes: &[u8], wanted: impl Fn(&str) -> bool) -> Result<Vec<Entry>> {
    const SIGNATURE: &[u8] = b"7z\xbc\xaf\x27\x1c\x00";
    let broken = broken("7z");
    // The installer's own program may hold the signature as a constant, so each place is tried.
    let mut last = None;
    for start in memchr::memmem::find_iter(bytes, SIGNATURE) {
        let source = Cursor::new(&bytes[start..]);
        let mut reader =
            match sevenz_rust2::ArchiveReader::new(source, sevenz_rust2::Password::empty()) {
                Ok(reader) => reader,
                Err(e) => {
                    last = Some(broken(&e));
                    continue;
                }
            };
        let (mut out, mut total) = (Vec::new(), 0);
        reader
            .for_each_entries(|entry, contents| {
                let name = entry.name().replace('\\', "/");
                // A solid block is one stream: what is not wanted must still be read past.
                if entry.is_directory() || !wanted(&name) {
                    std::io::copy(contents, &mut std::io::sink())?;
                    return Ok(true);
                }
                let mut held = Vec::new();
                contents.take(MOST - total + 1).read_to_end(&mut held)?;
                total += held.len() as u64;
                out.push((name, held));
                Ok(total <= MOST)
            })
            .map_err(|e| broken(&e))?;
        return match total > MOST {
            true => Err(too_large()),
            false => Ok(out),
        };
    }
    Err(last.unwrap_or_else(|| Error::format("not a 7z archive")))
}

/// The files of a `.tar.xz` whose entries all stand in one folder, which is left out of their names.
pub fn tar_xz(bytes: &[u8]) -> Result<Vec<Entry>> {
    let broken = broken("tar.xz");
    let mut archive = tar::Archive::new(lzma_rust2::XzReader::new(bytes, true).take(MOST));
    let mut out = Vec::new();
    for entry in archive.entries().map_err(|e| broken(&e))? {
        let mut entry = entry.map_err(|e| broken(&e))?;
        let path = entry.path().map_err(|e| broken(&e))?;
        let path = path.to_string_lossy().replace('\\', "/");
        match entry.header().entry_type() {
            tar::EntryType::Regular => {}
            tar::EntryType::Directory => continue,
            _ => return Err(Error::format(format!("{path} is a link or a special file"))),
        }
        let Some((_, name)) = path.split_once('/') else {
            continue;
        };
        let name = name.to_string();
        let mut contents = Vec::new();
        entry.read_to_end(&mut contents).map_err(|e| broken(&e))?;
        out.push((name, contents));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zip_after_a_program_is_read() {
        use std::io::Write;
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for name in ["ReShade64.dll", "ReShade32.dll"] {
            writer.start_file(name, options).unwrap();
            writer.write_all(name.as_bytes()).unwrap();
        }
        let mut bytes = b"MZ a program before it".to_vec();
        bytes.extend(writer.finish().unwrap().into_inner());
        let found = zip(&bytes, |name| name == "ReShade64.dll").unwrap();
        assert_eq!(found, [("ReShade64.dll".into(), b"ReShade64.dll".to_vec())]);
    }

    #[test]
    fn what_is_not_an_archive_is_an_error() {
        assert!(zip(b"nothing", |_| true).is_err());
        assert!(seven_zip(b"nothing", |_| true).is_err());
        assert!(seven_zip(b"..7z\xbc\xaf\x27\x1c\x00", |_| true).is_err());
        assert!(tar_xz(b"nothing").is_err());
    }
}
