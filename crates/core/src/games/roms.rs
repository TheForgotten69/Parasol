//! The games an emulator runs, from the lists and folders it keeps itself.

use super::{Found, Launcher};
use crate::base::dirs::Dirs;
use crate::base::feed::Listed;
use crate::base::ini::Ini;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// By this name as serde takes a `&str` field for one that borrows from what is read.
type Name = &'static str;

/// What tells a game an emulator runs from the emulator.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rom {
    /// The emulator's id among the games, and its name.
    pub emulator: String,
    #[serde(deserialize_with = "known")]
    pub by: Name,
    #[serde(deserialize_with = "known")]
    pub console: Name,
    /// The game's own, as its console's maker counts them, where its file tells.
    pub number: Option<String>,
    pub file: PathBuf,
    /// Wide, where the emulator keeps one.
    pub picture: Option<PathBuf>,
}

/// The emulators and consoles there are here.
const NAMES: [&str; 9] = [
    "RPCS3",
    "PCSX2",
    "Dolphin",
    "Eden",
    "PlayStation 3",
    "PlayStation 2",
    "GameCube",
    "Wii",
    "Switch",
];

fn known<'de, D: Deserializer<'de>>(from: D) -> Result<&'static str, D::Error> {
    let name = String::deserialize(from)?;
    let known = NAMES.into_iter().find(|one| *one == name);
    known.ok_or_else(|| serde::de::Error::custom(format!("Unknown name: {name}")))
}

struct One {
    number: Option<String>,
    name: String,
    file: PathBuf,
    console: &'static str,
    picture: Option<PathBuf>,
}

/// Deep enough for a folder of each console with a folder of each game.
const DEEPEST: usize = 6;

pub fn games(emulator: &Found, dirs: &Dirs) -> Vec<Found> {
    let config = emulator.sandbox.user_config(dirs);
    type Start = fn(&str) -> Vec<&str>;
    let (by, found, start): (_, _, Start) = match emulator.name.as_str() {
        "RPCS3" => ("RPCS3", ps3(&config.join("rpcs3")), |file| {
            vec!["--no-gui", file]
        }),
        "PCSX2" => ("PCSX2", ps2(&config.join("PCSX2")), |file| {
            vec!["-batch", file]
        }),
        "Dolphin" => ("Dolphin", nintendo(&config.join("dolphin-emu")), |file| {
            vec!["-b", "-e", file]
        }),
        "Eden" => ("Eden", switch(&config.join("eden")), |file| {
            vec!["-g", file]
        }),
        _ => return Vec::new(),
    };
    let Launcher::Own(command) = &emulator.launcher else {
        return Vec::new();
    };
    let (mut files, mut ids) = (BTreeSet::new(), BTreeSet::new());
    let game = |one: One| {
        let file = one.file.to_str()?;
        // The folders of an emulator may lie in each other.
        if !files.insert(std::fs::canonicalize(&one.file).ok()?) {
            return None;
        }
        // By its number it is still known once moved. One changed by its fans has the same.
        let id = |by_what: &str| format!("rom:{by}:{by_what}");
        let numbered = one.number.as_deref().map(id);
        let id = numbered
            .filter(|numbered| !ids.contains(numbered))
            .unwrap_or_else(|| id(file));
        ids.insert(id.clone());
        let mut command = command.clone();
        command.extend(start(file).into_iter().map(String::from));
        Some(Found {
            id,
            name: one.name,
            launcher: Launcher::Own(command),
            root: one.file.parent()?.to_path_buf(),
            rom: Some(Rom {
                emulator: emulator.id.clone(),
                by,
                console: one.console,
                number: one.number,
                picture: one.picture,
                file: one.file,
            }),
            ..emulator.clone()
        })
    };
    found.into_iter().filter_map(game).collect()
}

fn read_ini(at: &Path) -> Ini {
    let text = std::fs::read(at).unwrap_or_default();
    Ini::parse(&String::from_utf8_lossy(&text)).unwrap_or_default()
}

fn within(folder: &Path, deep: usize, out: &mut Vec<PathBuf>) {
    let inside = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut inside: Vec<PathBuf> = inside.map(|entry| entry.path()).collect();
    inside.sort_unstable();
    for path in inside {
        match path.is_dir() {
            true if deep > 0 => within(&path, deep - 1, out),
            true => {}
            false => out.push(path),
        }
    }
}

fn files(folder: &Path, is_deep: bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    within(folder, if is_deep { DEEPEST } else { 0 }, &mut out);
    out
}

fn ending(file: &Path) -> String {
    let ending = file.extension().unwrap_or_default();
    ending.to_string_lossy().to_ascii_lowercase()
}

/// As much as there is of `most` bytes from `at`.
fn part(file: &Path, at: u64, most: u64) -> Vec<u8> {
    let mut out = Vec::new();
    let read = std::fs::File::open(file).and_then(|mut file| {
        file.seek(SeekFrom::Start(at))?;
        file.take(most).read_to_end(&mut out)
    });
    if read.is_err() {
        out.clear();
    }
    out
}

/// A file's name without what collections add: `Game (USA) (En,Fr) [v0]`. Its disc is kept.
fn title(file: &Path) -> String {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let (mut out, mut aside, mut deep) = (String::new(), String::new(), 0_usize);
    for c in stem.chars() {
        match c {
            '(' | '[' => {
                deep += 1;
                aside.push(c);
            }
            ')' | ']' if deep > 0 => {
                deep -= 1;
                aside.push(c);
                if deep == 0 {
                    let kept = std::mem::take(&mut aside);
                    if kept.to_ascii_lowercase().starts_with("(disc") {
                        out.push_str(&kept);
                    }
                }
            }
            _ if deep > 0 => aside.push(c),
            _ => out.push(c),
        }
    }
    let words: Vec<&str> = out.split_whitespace().collect();
    match words.is_empty() {
        true => stem.into_owned(),
        false => words.join(" "),
    }
}

/// The texts of a `PARAM.SFO`: a table of names, and one of values.
fn sfo(bytes: &[u8]) -> Option<BTreeMap<String, String>> {
    let long = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let short = |at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
    let text = |at: usize| {
        let rest = bytes.get(at..)?;
        let end = rest.iter().position(|byte| *byte == 0)?;
        Some(String::from_utf8_lossy(&rest[..end]).into_owned())
    };
    if !bytes.starts_with(b"\0PSF") {
        return None;
    }
    let (names, values) = (long(8)? as usize, long(12)? as usize);
    let mut out = BTreeMap::new();
    for nth in 0..(long(16)? as usize).min(256) {
        let at = 20 + nth * 16;
        const TEXT: u16 = 0x0204;
        if short(at + 2)? == TEXT {
            let name = text(names + usize::from(short(at)?))?;
            out.insert(name, text(values + long(at + 12)? as usize)?);
        }
    }
    Some(out)
}

fn told(folder: &Path) -> BTreeMap<String, String> {
    let bytes = std::fs::read(folder.join("PARAM.SFO")).unwrap_or_default();
    sfo(&bytes).unwrap_or_default()
}

fn ps3(config: &Path) -> Vec<One> {
    let console = "PlayStation 3";
    let there = |at: PathBuf| at.is_file().then_some(at);
    let icon = |id: &str| {
        there(
            config
                .join("Icons/game_icons")
                .join(id)
                .join("shortcut.png"),
        )
    };
    let list = std::fs::read_to_string(config.join("games.yml")).unwrap_or_default();
    let discs = list.lines().filter_map(|line| {
        let (id, path) = line.split_once(": ")?;
        let path = PathBuf::from(path.trim().trim_matches(['"', '\'']));
        let (file, name) = match path.is_dir() {
            true => {
                let folder = path.join("PS3_GAME");
                let name = told(&folder).remove("TITLE");
                (folder.join("USRDIR/EBOOT.BIN"), name)
            }
            false => (path.clone(), None),
        };
        Some(One {
            number: Some(id.trim().to_string()),
            name: name.unwrap_or_else(|| title(&path)),
            file: there(file)?,
            console,
            picture: icon(id.trim()),
        })
    });
    let installed = std::fs::read_dir(config.join("dev_hdd0/game"));
    let installed = installed.into_iter().flatten().flatten();
    let installed = installed.filter_map(|entry| {
        let folder = entry.path();
        let id = entry.file_name().into_string().ok()?;
        let mut told = told(&folder);
        // The updates of games on a disc are kept here too.
        if told.get("CATEGORY").is_none_or(|kind| kind == "GD") {
            return None;
        }
        Some(One {
            name: told.remove("TITLE")?,
            file: there(folder.join("USRDIR/EBOOT.BIN"))?,
            console,
            picture: there(folder.join("PIC1.PNG")).or_else(|| icon(&id)),
            number: Some(id),
        })
    });
    discs.chain(installed).collect()
}

/// `SLUS-21503`, by the program that a disc's `SYSTEM.CNF` has the console start:
/// `BOOT2 = cdrom0:\SLUS_215.03;1`.
fn ps2_number(file: &Path) -> Option<String> {
    const SECTOR: u64 = 2048;
    if ending(file) != "iso" {
        return None;
    }
    let long = |bytes: &[u8], at: usize| {
        let four = bytes.get(at..at + 4)?.try_into().ok()?;
        Some(u64::from(u32::from_le_bytes(four)))
    };
    // ISO 9660: the main descriptor holds the entry of the root folder.
    let main = part(file, 16 * SECTOR, SECTOR);
    if main.get(1..6)? != b"CD001" {
        return None;
    }
    let root = part(
        file,
        long(&main, 158)? * SECTOR,
        long(&main, 166)?.min(1 << 20),
    );
    let mut at = 0;
    let settings = loop {
        let length = usize::from(*root.get(at)?);
        if length == 0 {
            // No entry goes over the end of a sector.
            at = (at / SECTOR as usize + 1) * SECTOR as usize;
            continue;
        }
        let entry = root.get(at..at + length)?;
        if entry.get(33..)?.starts_with(b"SYSTEM.CNF") {
            break part(file, long(entry, 2)? * SECTOR, 512);
        }
        at += length;
    };
    let text = String::from_utf8_lossy(&settings).into_owned();
    let program = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("BOOT2"))?;
    let name = program.rsplit(['\\', '/', ':']).next()?.split(';').next()?;
    let (letters, digits) = name.trim().split_once('_')?;
    let digits = digits.replace('.', "");
    let is_one = letters.len() == 4 && digits.len() == 5;
    let is_plain = name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.');
    (is_one && is_plain).then(|| format!("{letters}-{digits}"))
}

fn ps2(config: &Path) -> Vec<One> {
    /// How each sector of a CD's raw image starts.
    const RAW: [u8; 12] = [0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0];
    let ini = read_ini(&config.join("inis/PCSX2.ini"));
    let lists = ini.0.iter().filter(|section| section.name == "GameList");
    let folders = lists.flat_map(|section| &section.entries);
    let found = folders.flat_map(|(key, at)| match key.as_str() {
        "RecursivePaths" => files(Path::new(at), true),
        "Paths" => files(Path::new(at), false),
        _ => Vec::new(),
    });
    // A folder may hold the games of other consoles too.
    let is_game = |file: &PathBuf| match ending(file).as_str() {
        "iso" => disc(file).is_none() && !part(file, 0x800, 12).starts_with(b"PlayStation3"),
        "bin" => part(file, 0, 12) == RAW,
        "chd" | "cso" | "zso" => true,
        _ => false,
    };
    found
        .filter(is_game)
        .map(|file| One {
            number: ps2_number(&file),
            name: title(&file),
            file,
            console: "PlayStation 2",
            picture: None,
        })
        .collect()
}

/// The console a GameCube's or Wii's disc is for, and the game's number where it can be read.
fn disc(file: &Path) -> Option<(&'static str, Option<String>)> {
    const CUBE: &str = "GameCube";
    const WII: &str = "Wii";
    let head = part(file, 0, 0x80);
    let long = |head: &[u8], at: usize| {
        let four = head.get(at..at + 4)?.try_into().ok()?;
        Some(u32::from_be_bytes(four))
    };
    // Six letters, and which of its discs it is.
    let number = |head: &[u8]| {
        let id = std::str::from_utf8(head.get(..6)?).ok()?;
        let is_id = id.bytes().all(|byte| byte.is_ascii_alphanumeric());
        let nth = head.get(6)?;
        is_id.then(|| format!("{id}-{nth}"))
    };
    match head.get(..4)? {
        b"RVZ\x01" | b"WIA\x01" => {
            let console = match long(&head, 0x48)? {
                1 => CUBE,
                2 => WII,
                _ => return None,
            };
            return Some((console, number(head.get(0x58..)?)));
        }
        [0x01, 0xc0, 0x0b, 0xb1] => {
            let console = if long(&head, 4)? == 0 { CUBE } else { WII };
            return Some((console, None));
        }
        _ => {}
    }
    let at = match head.get(..4)? {
        b"WBFS" => 0x200,
        b"CISO" => 0x8000,
        _ => 0,
    };
    let head = part(file, at, 0x20);
    let console = match (long(&head, 0x18)?, long(&head, 0x1c)?) {
        (0x5d1c_9ea3, _) => WII,
        (_, 0xc233_9f3d) => CUBE,
        _ => return None,
    };
    Some((console, number(&head)))
}

fn nintendo(config: &Path) -> Vec<One> {
    let ini = read_ini(&config.join("Dolphin.ini"));
    let general = ini.0.iter().find(|section| section.name == "General");
    let Some(general) = general else {
        return Vec::new();
    };
    let is_deep = general.get("RecursiveISOPaths") == Some("True");
    let folders = general.entries.iter().filter(|(key, _)| {
        let nth = key.strip_prefix("ISOPath");
        nth.is_some_and(|nth| nth.parse::<u32>().is_ok())
    });
    folders
        .flat_map(|(_, at)| files(Path::new(at), is_deep))
        .filter_map(|file| {
            let (console, number) = match ending(&file).as_str() {
                "iso" | "gcm" | "rvz" | "wia" | "wbfs" | "ciso" | "gcz" => disc(&file)?,
                "wad" => ("Wii", None),
                _ => return None,
            };
            Some(One {
                number,
                name: title(&file),
                file,
                console,
                picture: None,
            })
        })
        .collect()
}

/// A value as Qt writes it: in quotes where it holds a comma, letters past ASCII by number.
fn qt(value: &str) -> String {
    let inside = value.strip_prefix('"').and_then(|v| v.strip_suffix('"'));
    let value = inside.unwrap_or(value);
    let mut out = String::new();
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('\\', Some('x')) => {
                chars.next();
                let mut code = 0;
                for _ in 0..4 {
                    let Some(digit) = chars.peek().and_then(|c| c.to_digit(16)) else {
                        break;
                    };
                    code = code * 16 + digit;
                    chars.next();
                }
                out.extend(char::from_u32(code));
            }
            ('\\', Some(_)) => out.extend(chars.next()),
            _ => out.push(c),
        }
    }
    out
}

/// The number of the title in a Switch file: by the ticket in it, or by its name.
fn switch_number(file: &Path) -> Option<u64> {
    let number = |text: &str| {
        let is_one = text.len() >= 16 && text.bytes().all(|byte| byte.is_ascii_hexdigit());
        is_one.then(|| u64::from_str_radix(&text[..16], 16).ok())?
    };
    let ticket = || {
        let head = part(file, 0, 16);
        let long = |at: usize| Some(u32::from_le_bytes(head.get(at..at + 4)?.try_into().ok()?));
        if !head.starts_with(b"PFS0") {
            return None;
        }
        let (files, names) = (u64::from(long(4)?), u64::from(long(8)?));
        let names = part(file, 16 + files * 24, names.min(1 << 20));
        let mut names = names.split(|byte| *byte == 0);
        names.find_map(|name| number(std::str::from_utf8(name).ok()?.strip_suffix(".tik")?))
    };
    let named = || {
        let stem = file.file_stem()?.to_str()?;
        stem.split(['[', ']']).find_map(number)
    };
    ticket().or_else(named)
}

fn switch(config: &Path) -> Vec<One> {
    let ini = read_ini(&config.join("qt-config.ini"));
    let set: BTreeMap<&str, &str> = ini
        .0
        .iter()
        .flat_map(|section| &section.entries)
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let folders = (1..).map_while(|nth| {
        let of = |name: &str| set.get(format!("Paths\\gamedirs\\{nth}\\{name}").as_str());
        Some((qt(of("path")?), of("deep_scan") == Some(&"true")))
    });
    folders
        // The emulated console's own memory is named here too (`SDMC`).
        .filter(|(at, _)| at.starts_with('/'))
        .flat_map(|(at, is_deep)| files(Path::new(&at), is_deep))
        .filter(|file| matches!(ending(file).as_str(), "nsp" | "xci"))
        .filter_map(|file| {
            let number = switch_number(&file);
            // Updates and what is sold beside a game are counted up from its own number.
            if number.is_some_and(|number| number & 0x1fff != 0) {
                return None;
            }
            Some(One {
                number: number.map(|number| format!("{number:016X}")),
                name: title(&file),
                file,
                console: "Switch",
                picture: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::steam::tests::put;
    use super::super::{Kind, Played, Sandbox};
    use super::*;

    fn found(home: &Path, name: &str) -> Vec<Found> {
        let emulator = Found {
            id: format!("emulator:/bin/{name}"),
            name: name.into(),
            launcher: Launcher::Own(vec![format!("/bin/{name}")]),
            sandbox: Sandbox::None,
            root: "/bin".into(),
            executable: Some(format!("/bin/{name}").into()),
            kind: Some(Kind::Emulator),
            prefix: None,
            played: Played::default(),
            rom: None,
        };
        games(&emulator, &Dirs::under(home))
    }

    fn write(at: PathBuf, bytes: &[u8]) {
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, bytes).unwrap();
    }

    fn param(texts: &[(&str, &str)]) -> Vec<u8> {
        let (mut names, mut values, mut entries) = (Vec::new(), Vec::new(), Vec::new());
        for (name, value) in texts {
            entries.extend((names.len() as u16).to_le_bytes());
            entries.extend(0x0204_u16.to_le_bytes());
            entries.extend([0; 8]);
            entries.extend((values.len() as u32).to_le_bytes());
            names.extend(name.bytes().chain([0]));
            values.extend(value.bytes().chain([0]));
        }
        let start = 20 + entries.len() as u32;
        let mut out = b"\0PSF\x01\x01\0\0".to_vec();
        out.extend(start.to_le_bytes());
        out.extend((start + names.len() as u32).to_le_bytes());
        out.extend((texts.len() as u32).to_le_bytes());
        [out, entries, names, values].concat()
    }

    /// A disc whose root folder, in sector 17, names the settings in 18.
    fn numbered(program: &str) -> Vec<u8> {
        let mut out = vec![0; 19 * 2048];
        out[16 * 2048 + 1..][..5].copy_from_slice(b"CD001");
        out[16 * 2048 + 158] = 17;
        out[16 * 2048 + 167] = 8;
        let (entry, name) = (17 * 2048, b"SYSTEM.CNF;1");
        out[entry] = 46;
        out[entry + 2] = 18;
        out[entry + 33..][..name.len()].copy_from_slice(name);
        let text = format!("BOOT2 = cdrom0:\\{program};1\r\nVER = 1.00\r\n");
        out[18 * 2048..][..text.len()].copy_from_slice(text.as_bytes());
        out
    }

    #[test]
    fn a_name_loses_what_collections_add_to_it() {
        let named = |name: &str| title(Path::new(name));
        assert_eq!(named("Demon's Souls (USA) (En,Fr).iso"), "Demon's Souls");
        assert_eq!(named("Twin (USA) (Disc 2).rvz"), "Twin (Disc 2)");
        assert_eq!(named("Kart [0100152000022000][v0](eShop).nsp"), "Kart");
        assert_eq!(named("(Homebrew).iso"), "(Homebrew)");
        assert_eq!(named("Half (open.iso"), "Half");
    }

    #[test]
    fn rpcs3s_discs_and_installed_games_are_found() {
        let home = tempfile::tempdir().unwrap();
        let config = home.path().join(".config/rpcs3");
        let disc = home.path().join("ps3/Tekken 6 (USA).iso");
        put(disc.clone(), "");
        let list = format!(
            "BLUS30359: {}\nBCUS1: /gone/a.iso\nBCUS2: \"{}\"\n",
            disc.display(),
            home.path().join("ps3/folder").display()
        );
        put(config.join("games.yml"), &list);
        let folder = home.path().join("ps3/folder/PS3_GAME");
        write(
            folder.join("PARAM.SFO"),
            &param(&[("TITLE", "In a Folder")]),
        );
        put(folder.join("USRDIR/EBOOT.BIN"), "");
        for (id, kind) in [("NPUA1", "HG"), ("BLUS30359", "GD")] {
            let at = config.join("dev_hdd0/game").join(id);
            let told = [("CATEGORY", kind), ("TITLE", "inFamous")];
            write(at.join("PARAM.SFO"), &param(&told));
            put(at.join("USRDIR/EBOOT.BIN"), "");
        }
        let games = found(home.path(), "RPCS3");
        let names: Vec<_> = games
            .iter()
            .map(|g| (g.id.as_str(), g.name.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("rom:RPCS3:BLUS30359", "Tekken 6"),
                ("rom:RPCS3:BCUS2", "In a Folder"),
                ("rom:RPCS3:NPUA1", "inFamous"),
            ]
        );
        let disc = disc.display().to_string();
        let command = vec!["/bin/RPCS3".into(), "--no-gui".into(), disc];
        assert_eq!(games[0].launcher, Launcher::Own(command));
    }

    #[test]
    fn each_emulator_takes_its_own_games_from_a_folder_of_all() {
        let home = tempfile::tempdir().unwrap();
        let all = home.path().join("roms");
        let mut cube = vec![0; 0x20];
        cube[..6].copy_from_slice(b"GGSEA4");
        cube[0x1c..].copy_from_slice(&[0xc2, 0x33, 0x9f, 0x3d]);
        write(all.join("cube/Twin (USA).iso"), &cube);
        let mut wii = b"RVZ\x01".to_vec();
        wii.resize(0x80, 0);
        wii[0x4b] = 2;
        wii[0x58..0x5e].copy_from_slice(b"SOJP41");
        write(all.join("Rayman.rvz"), &wii);
        let mut three = vec![0; 0x800];
        three.extend(b"PlayStation3");
        write(all.join("ps3/Souls.iso"), &three);
        put(all.join("ps5/eboot.bin"), "x");
        write(
            all.join("ps2/God Hand/God Hand.iso"),
            &numbered("SLUS_215.03"),
        );
        // A fan's own of the same disc.
        write(
            all.join("ps2/God Hand/God Mod.iso"),
            &numbered("SLUS_215.03"),
        );
        put(
            home.path().join(".config/PCSX2/inis/PCSX2.ini"),
            &format!(
                "[UI]\na=b\n[GameList]\nRecursivePaths = {}\n",
                all.display()
            ),
        );
        put(
            home.path().join(".config/dolphin-emu/Dolphin.ini"),
            &format!(
                "[General]\nISOPath0 = /gone\nISOPath1 = {}\nISOPaths = 2\nRecursiveISOPaths = True\n",
                all.display()
            ),
        );
        let names = |by: &str| -> Vec<_> {
            let games = found(home.path(), by).into_iter();
            games
                .map(|g| (g.id, g.name, g.rom.unwrap().console))
                .collect()
        };
        let file = all.join("ps2/God Hand/God Mod.iso");
        let console = "PlayStation 2";
        assert_eq!(
            names("PCSX2"),
            [
                ("rom:PCSX2:SLUS-21503".into(), "God Hand".into(), console),
                (
                    format!("rom:PCSX2:{}", file.display()),
                    "God Mod".into(),
                    console
                ),
            ]
        );
        assert_eq!(
            names("Dolphin"),
            [
                ("rom:Dolphin:SOJP41-0".into(), "Rayman".to_string(), "Wii"),
                ("rom:Dolphin:GGSEA4-0".into(), "Twin".into(), "GameCube"),
            ]
        );
    }

    #[test]
    fn a_switch_games_updates_are_not_games() {
        let home = tempfile::tempdir().unwrap();
        let all = home.path().join("Pok\u{e9}, all");
        let pack = |ticket: &str| {
            let name = format!("a.cnmt.nca\0{ticket}.tik\0");
            let mut out = b"PFS0".to_vec();
            out.extend(2_u32.to_le_bytes());
            out.extend((name.len() as u32).to_le_bytes());
            out.extend([0; 4 + 48]);
            out.extend(name.bytes());
            out
        };
        let ticket = "01001520000220000000000000000004";
        write(all.join("Kart.nsp"), &pack(ticket));
        write(
            all.join("Kart v3.nsp"),
            &pack(&ticket.replace("22000", "22800")),
        );
        put(all.join("Kart [0100152000023001][v0].nsp"), "");
        put(all.join("Cart [01006F8002326000].xci"), "");
        put(all.join("deep/Other.xci"), "");
        let named = home.path().join("Pok\\xe9, all");
        put(
            home.path().join(".config/eden/qt-config.ini"),
            &format!(
                "[UI]\nPaths\\gamedirs\\size=2\nPaths\\gamedirs\\1\\path=SDMC\nPaths\\gamedirs\\2\\path=\"{}\"\nPaths\\gamedirs\\2\\deep_scan=false\n",
                named.display()
            ),
        );
        let games = found(home.path(), "Eden");
        let ids: Vec<_> = games.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(
            ids,
            ["rom:Eden:01006F8002326000", "rom:Eden:0100152000022000"]
        );
    }
}
