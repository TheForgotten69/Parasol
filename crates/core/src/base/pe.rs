//! What a Windows program is built for and which graphics API it loads, from its headers.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arch {
    X86,
    X64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Api {
    // In the order of preference when a program imports several.
    Dx8,
    Dx9,
    OpenGl,
    Dx10,
    Dx11,
    Vulkan,
    Dx12,
}

impl Api {
    pub const ALL: [Api; 7] = [
        Api::Dx8,
        Api::Dx9,
        Api::Dx10,
        Api::Dx11,
        Api::Dx12,
        Api::OpenGl,
        Api::Vulkan,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Api::Dx8 => "DirectX 8",
            Api::Dx9 => "DirectX 9",
            Api::Dx10 => "DirectX 10",
            Api::Dx11 => "DirectX 11",
            Api::Dx12 => "DirectX 12",
            Api::OpenGl => "OpenGL",
            Api::Vulkan => "Vulkan",
        }
    }

    /// As RHI's manifest writes it: `DX11`, `DX11/DX12`, `VLK`, `OGL`.
    pub fn from_manifest(text: &str) -> Option<Self> {
        text.split(['/', ',', '+'])
            .filter_map(|one| match one.trim().to_ascii_uppercase().as_str() {
                "DX8" => Some(Api::Dx8),
                "DX9" => Some(Api::Dx9),
                "DX10" => Some(Api::Dx10),
                "DX11" => Some(Api::Dx11),
                "DX12" => Some(Api::Dx12),
                "OGL" | "OPENGL" => Some(Api::OpenGl),
                "VLK" | "VULKAN" => Some(Api::Vulkan),
                _ => None,
            })
            .max()
    }

    fn of_dll(name: &str) -> Option<Self> {
        Some(match name {
            "d3d8.dll" => Api::Dx8,
            "d3d9.dll" => Api::Dx9,
            "d3d10.dll" | "d3d10_1.dll" => Api::Dx10,
            "d3d11.dll" => Api::Dx11,
            "d3d12.dll" => Api::Dx12,
            "vulkan-1.dll" => Api::Vulkan,
            "opengl32.dll" => Api::OpenGl,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub arch: Arch,
    /// Lower case, those loaded on first use apart.
    pub imports: Vec<String>,
    pub delayed: Vec<String>,
}

impl Program {
    /// None for an engine that loads its graphics API itself (Unity, some launchers).
    pub fn api(&self) -> Option<Api> {
        let best = |dlls: &[String]| dlls.iter().filter_map(|d| Api::of_dll(d)).max();
        let direct = best(&self.imports);
        // Direct3D 11 named outright is the default even where 12 is loaded on demand.
        if direct >= Some(Api::Dx11) {
            return direct;
        }
        // DXGI alone: Direct3D 12 made without importing d3d12.dll.
        if self.imports.iter().any(|d| d == "dxgi.dll") {
            return Some(Api::Dx12);
        }
        direct.max(best(&self.delayed))
    }
}

const HEADERS: usize = 4096;
const TABLE: usize = 64 << 10;
const MOST_NAME: usize = 256;

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

struct Section {
    name: [u8; 8],
    address: u32,
    size: u32,
    raw: u32,
    raw_size: u32,
}

/// The machine a program or DLL held in memory is built for.
pub fn arch(bytes: &[u8]) -> Option<Arch> {
    let pe = u32_at(bytes, 0x3c)? as usize;
    if bytes.get(..2)? != b"MZ" || bytes.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    match u16_at(bytes, pe + 4)? {
        0x14c => Some(Arch::X86),
        0x8664 => Some(Arch::X64),
        _ => None,
    }
}

fn sections(head: &[u8]) -> Option<Vec<Section>> {
    let pe = u32_at(head, 0x3c)? as usize;
    let count = u16_at(head, pe + 6)? as usize;
    let table = pe + 24 + u16_at(head, pe + 20)? as usize;
    let read = (0..count).map_while(|nth| {
        let at = table + nth * 40;
        Some(Section {
            name: head.get(at..at + 8)?.try_into().ok()?,
            size: u32_at(head, at + 8)?,
            address: u32_at(head, at + 12)?,
            raw_size: u32_at(head, at + 16)?,
            raw: u32_at(head, at + 20)?,
        })
    });
    Some(read.collect())
}

/// The file version in its resources, without a last part of 0.
pub fn version(path: &Path) -> Option<String> {
    const MOST_RESOURCES: usize = 64 << 20;
    // `VS_FIXEDFILEINFO`'s signature.
    const FIXED: [u8; 4] = 0xfeef_04bd_u32.to_le_bytes();
    let mut file = File::open(path).ok()?;
    let head = chunk(&mut file, 0, HEADERS)?;
    arch(&head)?;
    let sections = sections(&head)?;
    let resources = sections.iter().find(|s| &s.name == b".rsrc\0\0\0")?;
    let size = (resources.raw_size as usize).min(MOST_RESOURCES);
    let bytes = chunk(&mut file, resources.raw.into(), size)?;
    let at = memchr::memmem::find(&bytes, &FIXED)?;
    let (high, low) = (u32_at(&bytes, at + 8)?, u32_at(&bytes, at + 12)?);
    let parts = [high >> 16, high & 0xffff, low >> 16, low & 0xffff];
    let shown = if parts[3] == 0 { &parts[..3] } else { &parts };
    let shown: Vec<_> = shown.iter().map(u32::to_string).collect();
    Some(shown.join("."))
}

pub fn read(path: &Path) -> Option<Program> {
    let mut file = File::open(path).ok()?;
    let head = chunk(&mut file, 0, HEADERS)?;
    let arch = arch(&head)?;
    let optional = u32_at(&head, 0x3c)? as usize + 24;
    // The data directories start after the optional header's fixed part: import is the 2nd,
    // delayed import the 14th.
    let directories = optional
        + match u16_at(&head, optional)? {
            0x10b => 96,
            0x20b => 112,
            _ => return None,
        };
    let sections = sections(&head)?;
    let mut names = |directory: usize, entry: usize, name_at: usize| {
        let Some(table) = u32_at(&head, directories + directory * 8)
            .filter(|at| *at != 0)
            .and_then(|at| offset(&sections, at))
            .and_then(|at| chunk(&mut file, at, TABLE))
        else {
            return Vec::new();
        };
        (0..)
            .map_while(|nth| u32_at(&table, nth * entry + name_at).filter(|at| *at != 0))
            .filter_map(|at| {
                let text = chunk(&mut file, offset(&sections, at)?, MOST_NAME)?;
                let end = text.iter().position(|b| *b == 0)?;
                Some(String::from_utf8_lossy(&text[..end]).to_ascii_lowercase())
            })
            .collect()
    };
    Some(Program {
        arch,
        imports: names(1, 20, 12),
        delayed: names(13, 32, 4),
    })
}

fn offset(sections: &[Section], address: u32) -> Option<u64> {
    sections
        .iter()
        .find(|s| address >= s.address && address - s.address < s.size)
        .map(|s| u64::from(address - s.address) + u64::from(s.raw))
}

fn chunk(file: &mut File, at: u64, most: usize) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut bytes = Vec::with_capacity(most);
    file.take(most as u64).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A program with nothing but headers and an import table.
    pub(crate) fn made_up(arch: Arch, imports: &[&str], delayed: &[&str]) -> Vec<u8> {
        let mut out = vec![0; 0x400];
        let mut put = |at: usize, bytes: &[u8]| out[at..at + bytes.len()].copy_from_slice(bytes);
        let (machine, magic, fixed) = match arch {
            Arch::X86 => (0x14c_u16, 0x10b_u16, 96),
            Arch::X64 => (0x8664, 0x20b, 112),
        };
        put(0, b"MZ");
        put(0x3c, &0x80_u32.to_le_bytes());
        put(0x80, b"PE\0\0");
        put(0x84, &machine.to_le_bytes());
        put(0x86, &1_u16.to_le_bytes());
        put(0x94, &240_u16.to_le_bytes());
        put(0x98, &magic.to_le_bytes());
        let (base, raw) = (0x1000_u32, 0x400_u32);
        put(0x98 + fixed + 8, &base.to_le_bytes());
        put(0x98 + fixed + 13 * 8, &(base + 0x400).to_le_bytes());
        let section = 0x98 + 240;
        put(section + 8, &0x2000_u32.to_le_bytes());
        put(section + 12, &base.to_le_bytes());
        put(section + 20, &raw.to_le_bytes());
        let mut body = vec![0; 0x2000];
        let mut text = 0x800;
        for (names, table, entry, at) in [(imports, 0, 20, 12), (delayed, 0x400, 32, 4)] {
            for (nth, name) in names.iter().enumerate() {
                body[text..text + name.len()].copy_from_slice(name.as_bytes());
                let place = table + nth * entry + at;
                let address = base + text as u32;
                body[place..place + 4].copy_from_slice(&address.to_le_bytes());
                text += name.len() + 1;
            }
        }
        out.extend(body);
        out
    }

    fn api(imports: &[&str], delayed: &[&str]) -> Option<Api> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("game.exe");
        std::fs::write(&path, made_up(Arch::X64, imports, delayed)).unwrap();
        let program = read(&path).unwrap();
        assert_eq!(program.arch, Arch::X64);
        program.api()
    }

    #[test]
    fn the_api_is_the_newest_one_loaded() {
        assert_eq!(api(&["KERNEL32.dll", "d3d9.dll"], &[]), Some(Api::Dx9));
        assert_eq!(api(&["d3d9.dll", "D3D11.dll"], &[]), Some(Api::Dx11));
        assert_eq!(api(&["d3d11.dll"], &["d3d12.dll"]), Some(Api::Dx11));
        assert_eq!(api(&["dxgi.dll", "opengl32.dll"], &[]), Some(Api::Dx12));
        assert_eq!(api(&["kernel32.dll"], &["d3d12.dll"]), Some(Api::Dx12));
        assert_eq!(api(&["unityplayer.dll"], &[]), None);
    }

    /// A DLL with nothing but headers and a version.
    pub(crate) fn versioned(parts: [u16; 4]) -> Vec<u8> {
        let mut out = made_up(Arch::X64, &[], &[]);
        let section = 0x98 + 240;
        out[section..section + 5].copy_from_slice(b".rsrc");
        out[section + 16..section + 20].copy_from_slice(&0x2000_u32.to_le_bytes());
        let mut put = |at: usize, value: u32| {
            out[0x500 + at..0x504 + at].copy_from_slice(&value.to_le_bytes());
        };
        put(0, 0xfeef_04bd);
        put(8, u32::from(parts[0]) << 16 | u32::from(parts[1]));
        put(12, u32::from(parts[2]) << 16 | u32::from(parts[3]));
        out
    }

    #[test]
    fn the_version_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.dll");
        for (parts, shown) in [([310, 9, 16, 0], "310.9.16"), ([1, 0, 0, 7], "1.0.0.7")] {
            std::fs::write(&path, versioned(parts)).unwrap();
            assert_eq!(version(&path).as_deref(), Some(shown));
        }
        std::fs::write(&path, made_up(Arch::X64, &[], &[])).unwrap();
        assert_eq!(version(&path), None);
    }

    #[test]
    fn the_machine_is_told_apart() {
        assert_eq!(arch(&made_up(Arch::X86, &[], &[])), Some(Arch::X86));
        assert_eq!(arch(b"MZ"), None);
        assert_eq!(arch(b"\x7fELF"), None);
    }

    #[test]
    fn the_manifests_names_are_read() {
        assert_eq!(Api::from_manifest("DX11/DX12"), Some(Api::Dx12));
        assert_eq!(Api::from_manifest("VLK"), Some(Api::Vulkan));
        assert_eq!(Api::from_manifest("Metal"), None);
    }
}
