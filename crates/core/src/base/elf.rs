//! Which Linux files are programs, and whether one can draw with Vulkan.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const HEADER: usize = 64;
const X86_64: u16 = 0x3e;
const INTERPRETER: u32 = 3;
const DYNAMIC: u32 = 2;
const LOAD: u32 = 1;

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}

struct Segment {
    kind: u32,
    offset: u64,
    address: u64,
    size: u64,
}

/// A program or library for 64-bit x86, from its first bytes.
pub fn is_x86_64(head: &[u8]) -> bool {
    head.starts_with(b"\x7fELF\x02\x01\x01")
        && matches!(u16_at(head, 16), Some(2 | 3))
        && u16_at(head, 18) == Some(X86_64)
}

fn segments(file: &mut File) -> Option<Vec<Segment>> {
    let mut head = [0; HEADER];
    file.seek(SeekFrom::Start(0)).ok()?;
    file.read_exact(&mut head).ok()?;
    if !is_x86_64(&head) || u16_at(&head, 54)? != 56 {
        return None;
    }
    let count = usize::from(u16_at(&head, 56)?);
    let table = chunk(file, u64_at(&head, 32)?, count * 56)?;
    (0..count)
        .map(|nth| {
            let at = nth * 56;
            Some(Segment {
                kind: u32_at(&table, at)?,
                offset: u64_at(&table, at + 8)?,
                address: u64_at(&table, at + 16)?,
                size: u64_at(&table, at + 32)?,
            })
        })
        .collect()
}

fn chunk(file: &mut File, at: u64, size: usize) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut bytes = Vec::new();
    file.take(size as u64).read_to_end(&mut bytes).ok()?;
    (bytes.len() == size).then_some(bytes)
}

/// A 64-bit x86 program: only a program names the loader that starts it, a library does not.
pub fn is_program(path: &Path) -> bool {
    File::open(path)
        .ok()
        .and_then(|mut file| segments(&mut file))
        .is_some_and(|s| s.iter().any(|s| s.kind == INTERPRETER))
}

/// The libraries it is linked with.
pub fn needed(path: &Path) -> Vec<String> {
    read_needed(path).unwrap_or_default()
}

fn read_needed(path: &Path) -> Option<Vec<String>> {
    const MOST: u64 = 16 << 20;
    let mut file = File::open(path).ok()?;
    let segments = segments(&mut file)?;
    let dynamic = segments.iter().find(|s| s.kind == DYNAMIC)?;
    let table = chunk(&mut file, dynamic.offset, dynamic.size.min(MOST) as usize)?;
    let entries: Vec<(u64, u64)> = (0..table.len() / 16)
        .map_while(|nth| Some((u64_at(&table, nth * 16)?, u64_at(&table, nth * 16 + 8)?)))
        .take_while(|(tag, _)| *tag != 0)
        .collect();
    let value = |tag: u64| entries.iter().find(|(t, _)| *t == tag).map(|(_, v)| *v);
    let (names, size) = (value(5)?, value(10)?);
    let place = segments
        .iter()
        .find(|s| s.kind == LOAD && names >= s.address && names - s.address < s.size)?;
    let names = chunk(
        &mut file,
        names - place.address + place.offset,
        size.min(MOST) as usize,
    )?;
    let name = |at: u64| {
        let rest = names.get(at as usize..)?;
        let end = rest.iter().position(|b| *b == 0)?;
        Some(String::from_utf8_lossy(&rest[..end]).into_owned())
    };
    Some(
        entries
            .iter()
            .filter(|(tag, _)| *tag == 1)
            .filter_map(|(_, at)| name(*at))
            .collect(),
    )
}

/// Whether `text` stands anywhere in the file.
pub fn mentions(path: &Path, text: &str) -> bool {
    const PIECE: usize = 1 << 20;
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let finder = memchr::memmem::Finder::new(text);
    let mut held = Vec::with_capacity(PIECE + text.len());
    loop {
        // The end of the last piece is searched again with the next: the text may straddle them.
        let kept = held.len().min(text.len() - 1);
        held.drain(..held.len() - kept);
        match (&mut file).take(PIECE as u64).read_to_end(&mut held) {
            Ok(0) | Err(_) => return false,
            Ok(_) if finder.find(&held).is_some() => return true,
            Ok(_) => {}
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Told for a library by its first bytes, and nothing more.
    pub(crate) fn made_up() -> Vec<u8> {
        let mut out = vec![0; HEADER];
        out[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        (out[16], out[18]) = (3, X86_64 as u8);
        out
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn this_test_is_a_program_linked_with_libc() {
        let me = std::env::current_exe().unwrap();
        assert!(is_program(&me));
        assert!(needed(&me).iter().any(|l| l.starts_with("libc.so")));
    }

    #[test]
    fn other_files_are_not_programs() {
        let dir = tempfile::tempdir().unwrap();
        for (name, bytes) in [("a", &b"#!/bin/sh"[..]), ("b", b"\x7fELF"), ("c", b"")] {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            assert!(!is_program(&path));
            assert!(needed(&path).is_empty());
        }
    }

    #[test]
    fn a_text_across_two_pieces_is_found() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big");
        let mut bytes = vec![0; (1 << 20) - 5];
        bytes.extend(b"libvulkan.so.1");
        std::fs::write(&path, &bytes).unwrap();
        assert!(mentions(&path, "libvulkan.so"));
        assert!(!mentions(&path, "libGL.so"));
    }
}
