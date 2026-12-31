//! What Steam itself says of its apps, of which only Valve's anti-cheat is read here. One file up
//! to version 41, and 256 since 42 (November 2026). After xPaw's description of both
//! (github.com/xPaw/SteamAppInfo).

use crate::base::vdf::{self, Node};
use std::collections::BTreeSet;
use std::path::Path;

const ONE_FILE: u32 = 0x0756_4429;
const SHARDS: u32 = 0x0756_442a;

fn number(bytes: &[u8], at: usize) -> Option<usize> {
    let four = bytes.get(at..at.checked_add(4)?)?;
    usize::try_from(u32::from_le_bytes(four.try_into().ok()?)).ok()
}

fn names(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|byte| *byte == 0)
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect()
}

fn has_vac(app: &[u8], names: &[String]) -> bool {
    let read = vdf::parse_binary(app, Some(names)).ok();
    let flag = read.as_ref().and_then(|read: &Node| {
        read.at(&["appinfo", "common", "category"])?
            .text("category_8")
    });
    flag == Some("1")
}

/// Which of the 256 files an app is in.
fn shard(app: u32) -> u32 {
    let mut hash = app;
    hash ^= hash >> 16;
    hash = hash.wrapping_mul(0x85eb_ca6b);
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(0xc2b2_ae35);
    hash ^= hash >> 16;
    hash & 0xff
}

fn in_shard(bytes: &[u8], app: u32) -> Option<bool> {
    const HEADER: usize = 44;
    const CHECKSUM: usize = 20;
    if number(bytes, 0)? != SHARDS as usize {
        return None;
    }
    let (apps, index) = (number(bytes, 16)?, number(bytes, 20)?);
    let names_at = HEADER + index;
    let data = names_at + number(bytes, 28)?;
    let mut at = HEADER;
    for _ in 0..apps {
        if number(bytes, at)? == app as usize {
            let start = data + number(bytes, at + 4)?;
            let app = bytes.get(start + CHECKSUM..start + number(bytes, at + 8)?)?;
            return Some(has_vac(app, &names(bytes.get(names_at..data)?)));
        }
        at += 16 + number(bytes, at + 12)?;
    }
    None
}

fn in_one_file(bytes: &[u8], apps: &BTreeSet<u32>) -> Option<BTreeSet<u32>> {
    const ENTRY: usize = 8;
    /// The app's state, dates, checksums and numbers, before its data.
    const TOLD: usize = 60;
    if number(bytes, 0)? != ONE_FILE as usize {
        return None;
    }
    let names_at = usize::try_from(u64::from_le_bytes(bytes.get(8..16)?.try_into().ok()?)).ok()?;
    let names = names(bytes.get(names_at + 4..)?);
    let mut out = BTreeSet::new();
    let mut at = 16;
    while let Some(app) = number(bytes, at).filter(|app| *app != 0) {
        let end = at + ENTRY + number(bytes, at + 4)?;
        if let Some(app) = u32::try_from(app).ok().filter(|app| apps.contains(app))
            && has_vac(bytes.get(at + ENTRY + TOLD..end)?, &names)
        {
            out.insert(app);
        }
        at = end;
    }
    Some(out)
}

/// Those of these apps that Valve Anti-Cheat guards. One that Steam tells nothing of is left out.
pub fn with_vac(root: &Path, apps: &BTreeSet<u32>) -> BTreeSet<u32> {
    let kept = root.join("appcache");
    if let Ok(bytes) = std::fs::read(kept.join("appinfo.vdf")) {
        return in_one_file(&bytes, apps).unwrap_or_default();
    }
    let guarded = |app: &u32| {
        let file = format!("appinfo/appinfo_{:02x}.vdf", shard(*app));
        let bytes = std::fs::read(kept.join(file)).ok();
        bytes.and_then(|bytes| in_shard(&bytes, *app)) == Some(true)
    };
    apps.iter().copied().filter(guarded).collect()
}

#[cfg(test)]
mod tests {
    use super::super::steam::tests::put;
    use super::*;

    const NAMES: &[u8] = b"appinfo\0common\0category\0category_8\0";

    fn data(vac: u8) -> Vec<u8> {
        let mut out = Vec::new();
        for name in 0..3_u32 {
            out.push(0);
            out.extend(name.to_le_bytes());
        }
        out.push(2);
        out.extend(3_u32.to_le_bytes());
        out.extend(u32::from(vac).to_le_bytes());
        out.extend([8; 4]);
        out
    }

    fn numbers(all: &[usize]) -> Vec<u8> {
        let four = |number: &usize| u32::try_from(*number).unwrap().to_le_bytes();
        all.iter().flat_map(four).collect()
    }

    #[test]
    fn valves_anti_cheat_is_read_from_the_files_of_today() {
        let steam = tempfile::tempdir().unwrap();
        // Steam's own place for this app, as seen in its folder on 2026-12-30.
        assert_eq!(shard(0x0023_4fe3), 0xe3);
        for (app, vac) in [(730_u32, 1), (228_980, 0)] {
            let data = data(vac);
            let mut index = numbers(&[1, 0, 9, 4, 0]);
            index.extend(numbers(&[app as usize, 0, 20 + data.len(), 5]));
            index.extend([0; 5]);
            let mut file = numbers(&[
                SHARDS as usize,
                1,
                shard(app) as usize,
                256,
                2,
                index.len(),
                4,
                NAMES.len(),
                20 + data.len(),
                0,
                0,
            ]);
            file.extend(index);
            file.extend(NAMES);
            file.extend([0; 20]);
            file.extend(data);
            let at = format!("appcache/appinfo/appinfo_{:02x}.vdf", shard(app));
            let at = steam.path().join(at);
            put(at.clone(), "");
            std::fs::write(at, file).unwrap();
        }
        let apps = BTreeSet::from([730, 228_980, 5]);
        assert_eq!(with_vac(steam.path(), &apps), BTreeSet::from([730]));
    }

    #[test]
    fn and_from_the_one_file_of_before() {
        let steam = tempfile::tempdir().unwrap();
        let mut apps = Vec::new();
        for (app, vac) in [(730, 1), (10, 1), (20, 0)] {
            let data = data(vac);
            apps.extend(numbers(&[app, 60 + data.len()]));
            apps.extend([0; 60]);
            apps.extend(data);
        }
        apps.extend(numbers(&[0]));
        let mut file = numbers(&[ONE_FILE as usize, 1, 16 + apps.len(), 0]);
        file.extend(apps);
        file.extend(numbers(&[4]));
        file.extend(NAMES);
        let at = steam.path().join("appcache/appinfo.vdf");
        put(at.clone(), "");
        std::fs::write(&at, &file).unwrap();
        let apps = BTreeSet::from([730, 20]);
        assert_eq!(with_vac(steam.path(), &apps), BTreeSet::from([730]));
        std::fs::write(&at, &file[..40]).unwrap();
        assert_eq!(with_vac(steam.path(), &apps), BTreeSet::new());
    }
}
