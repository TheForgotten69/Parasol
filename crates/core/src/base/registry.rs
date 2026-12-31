//! A Wine prefix's registry, as the text file it is while nothing runs in the prefix. Wine's own
//! `regedit` is not used: a Wine other than the game's would convert the prefix to its version.

use super::error::{Error, Result};
use super::{files, process};
use crate::base::pe::Arch;
use std::path::{Path, PathBuf};

const HEADER: &str = "WINE REGISTRY Version 2";

/// Where the Vulkan loader reads the layers to load from. It ignores the user's own ones, and the
/// environment, in a program run as administrator, as Wine runs all of them.
fn section(arch: Arch) -> &'static str {
    match arch {
        Arch::X86 => r"[Software\\Wow6432Node\\Khronos\\Vulkan\\ImplicitLayers]",
        Arch::X64 => r"[Software\\Khronos\\Vulkan\\ImplicitLayers]",
    }
}

fn file(prefix: &Path) -> PathBuf {
    prefix.join("system.reg")
}

/// Wine shows the whole disk as `Z:`, and writes what is not ASCII by its UTF-16 numbers, in four
/// digits where the next letter would be read as one more.
fn value(layer: &Path) -> String {
    let path: Vec<u16> = layer.to_string_lossy().encode_utf16().collect();
    let mut out = String::from("\"Z:");
    for (nth, unit) in path.iter().enumerate() {
        let next = path.get(nth + 1).and_then(|next| u8::try_from(*next).ok());
        match u8::try_from(*unit).ok().filter(u8::is_ascii) {
            Some(b'/' | b'\\') => out.push_str(r"\\"),
            Some(b'"') => out.push_str("\\\""),
            Some(letter) => out.push(letter.into()),
            None if next.is_some_and(|next| next.is_ascii_hexdigit()) => {
                out.push_str(&format!("\\x{unit:04x}"));
            }
            None => out.push_str(&format!("\\x{unit:x}")),
        }
    }
    out + "\"=dword:00000000"
}

fn read(prefix: &Path) -> Result<String> {
    let text = files::read_text(&file(prefix))?;
    match text.starts_with(HEADER) {
        true => Ok(text),
        false => Err(Error::format(format!(
            "Parasol cannot read {} as a registry",
            file(prefix).display()
        ))),
    }
}

/// The prefix's folder, once the game was started in it.
pub fn is_there(prefix: &Path) -> bool {
    file(prefix).is_file()
}

/// Wine writes its own copy over the file when the last program in the prefix ends.
pub fn check_unused(prefix: &Path) -> Result<()> {
    match process::uses_prefix(prefix) {
        true => Err(Error::refused(
            "Wine is still running for this game. Close the game, wait a few seconds and try again",
        )),
        false => Ok(()),
    }
}

pub fn has_layer(prefix: &Path, arch: Arch, layer: &Path) -> bool {
    let (section, value) = (section(arch), value(layer));
    read(prefix).is_ok_and(|text| {
        let lines = text.lines().skip_while(|line| !is_section(line, section));
        let mut inside = lines.skip(1).take_while(|line| !line.starts_with('['));
        inside.any(|line| line.eq_ignore_ascii_case(&value))
    })
}

fn is_section(line: &str, section: &str) -> bool {
    // A time follows the name.
    line.get(..section.len())
        .is_some_and(|name| name.eq_ignore_ascii_case(section))
}

pub fn set_layer(prefix: &Path, arch: Arch, layer: &Path, on: bool) -> Result<()> {
    if has_layer(prefix, arch, layer) == on {
        return Ok(());
    }
    check_unused(prefix)?;
    let text = read(prefix)?;
    let changed = changed(&text, section(arch), &value(layer), on);
    files::write(&file(prefix), changed.as_bytes())
}

fn changed(text: &str, section: &str, value: &str, on: bool) -> String {
    let mut out = String::with_capacity(text.len() + section.len() + value.len() + 4);
    let (mut inside, mut done) = (false, false);
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end();
        if bare.starts_with('[') {
            inside = is_section(bare, section);
        }
        if inside && !on && bare.eq_ignore_ascii_case(value) {
            continue;
        }
        out.push_str(line);
        if inside && on && !done && bare.starts_with('[') {
            out.push_str(&format!("{value}\n"));
            done = true;
        }
    }
    if on && !done {
        out.push_str(&format!("\n{section}\n{value}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "WINE REGISTRY Version 2\n;; All keys\n\n#arch=win64\n\n\
        [Software\\\\Khronos\\\\Vulkan\\\\Drivers] 1796087066\n#time=1dd\n\"C:\\\\a.json\"=dword:00000000\n";

    #[test]
    fn a_layer_is_added_and_taken_out_with_nothing_else_moved() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(file(dir.path()), TEXT).unwrap();
        let (one, two) = (Path::new("/g/A b/R.json"), Path::new("/g/c/R.json"));
        let has = |layer| has_layer(dir.path(), Arch::X64, layer);
        let set = |layer, on| set_layer(dir.path(), Arch::X64, layer, on).unwrap();
        set(one, true);
        assert!(has(one) && !has(two) && !has_layer(dir.path(), Arch::X86, one));
        let text = std::fs::read_to_string(file(dir.path())).unwrap();
        assert!(text.starts_with(TEXT));
        assert!(text.contains("\"Z:\\\\g\\\\A b\\\\R.json\"=dword:00000000\n"));
        set(two, true);
        set(two, true);
        assert!(has(one) && has(two));
        let text = std::fs::read_to_string(file(dir.path())).unwrap();
        assert_eq!(text.matches("ImplicitLayers").count(), 1);
        assert_eq!(text.matches("\\\\c\\\\").count(), 1);
        set(one, false);
        assert!(!has(one) && has(two));
    }

    #[test]
    fn letters_are_written_as_wine_writes_them() {
        let is = |path: &str, expected: &str| {
            let expected = format!("\"Z:{expected}\"=dword:00000000");
            assert_eq!(value(Path::new(path)), expected);
        };
        is("/a b/R.json", r"\\a b\\R.json");
        is("/é/éa/éz/ł", r"\\\xe9\\\x00e9a\\\xe9z\\\x142");
        is("/🎮", r"\\\xd83c\xdfae");
    }

    #[test]
    fn a_file_that_is_no_registry_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(file(dir.path()), "something else").unwrap();
        assert!(set_layer(dir.path(), Arch::X64, Path::new("/a"), true).is_err());
        assert_eq!(
            std::fs::read_to_string(file(dir.path())).unwrap(),
            "something else"
        );
    }
}
