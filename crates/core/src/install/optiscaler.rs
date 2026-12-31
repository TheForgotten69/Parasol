//! The few of OptiScaler's settings that decide whether it does anything. The rest are in its
//! own menu, in the game.

use super::folder::Folder;
use super::windows::{checked, only};
use super::{Component, Payload, Rule};
use crate::base::error::{Error, Result};
use crate::base::pe::{Api, Arch};
use crate::base::{archive, files, ini, web};
use crate::rhi::{Dlss, Preset, Presets};
use std::path::Path;

pub const INI: &str = "OptiScaler.ini";

/// A setting, its choices, and what each writes. `auto` is OptiScaler's own default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    pub name: &'static str,
    pub about: &'static str,
    pub choices: Vec<Choice>,
    /// None when the file says something else.
    pub chosen: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub name: &'static str,
    values: Vec<(&'static str, &'static str, &'static str)>,
}

fn choice(name: &'static str, values: &[(&'static str, &'static str, &'static str)]) -> Choice {
    Choice {
        name,
        values: values.to_vec(),
    }
}

fn settings(api: Option<Api>) -> Vec<Setting> {
    let upscaler = |key: &'static str, fsr: &'static str, xess: &'static str| {
        [
            ("Automatic", "auto"),
            ("DLSS", "dlss"),
            ("FSR", fsr),
            ("XeSS", xess),
        ]
        .map(|(name, value)| choice(name, &[("Upscalers", key, value)]))
        .to_vec()
    };
    let choices = match api {
        Some(Api::Dx11) => upscaler("Dx11Upscaler", "fsr31_12", "xess_12"),
        Some(Api::Vulkan) => upscaler("VulkanUpscaler", "fsr31", "xess"),
        _ => upscaler("Dx12Upscaler", "fsr31", "xess"),
    };
    let mut out = vec![Setting {
        name: "Upscaler",
        about: "This upscaler renders the image no matter which upscaler you select in the game",
        choices,
        chosen: None,
    }];
    if api == Some(Api::Dx12) {
        let frames = |name, enabled, input, output, fix| {
            choice(
                name,
                &[
                    ("FrameGen", "Enabled", enabled),
                    ("FrameGen", "FGInput", input),
                    ("FrameGen", "FGOutput", output),
                    ("OptiFG", "HUDFix", fix),
                ],
            )
        };
        out.push(Setting {
            name: "Frame generation",
            about: "Extra frames generated between frames using data from the upscaler. The game \
                    interface may flicker",
            choices: vec![
                frames("Off", "auto", "auto", "auto", "auto"),
                frames("FSR", "true", "upscaler", "fsrfg", "true"),
                frames("XeSS", "true", "upscaler", "xefg", "true"),
            ],
            chosen: None,
        });
    }
    out
}

pub fn read(folder: &Path, api: Option<Api>) -> Result<Vec<Setting>> {
    let text = files::read_text(&folder.join(INI))?;
    let holds = |(section, key, value): &(&str, &str, &str)| {
        let now = ini::get(&text, section, key).unwrap_or_else(|| "auto".into());
        now.eq_ignore_ascii_case(value)
    };
    let mut out = settings(api);
    for setting in &mut out {
        setting.chosen = setting
            .choices
            .iter()
            .position(|choice| choice.values.iter().all(holds));
    }
    Ok(out)
}

pub fn write(folder: &Path, api: Option<Api>, setting: &str, choice: usize) -> Result<()> {
    let at = folder.join(INI);
    let mut text = files::read_text(&at)?;
    let settings = settings(api);
    let chosen = settings
        .iter()
        .find(|s| s.name == setting)
        .and_then(|s| s.choices.get(choice));
    for (section, key, value) in chosen.into_iter().flat_map(|choice| &choice.values) {
        text = ini::set(&text, section, key, Some(value));
    }
    files::write(&at, text.as_bytes())
}

/// One of RHI's ready settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    pub id: String,
    pub name: String,
    pub about: String,
    pub is_chosen: bool,
    /// Only OptiScaler 10 has what it sets.
    pub can_choose: bool,
}

/// RHI's names for what they set, and OptiScaler's.
const READY: [(&str, &str, &str); 8] = [
    ("fgEnabled", "FrameGen", "Enabled"),
    ("fgInput", "FrameGen", "FGInput"),
    ("fgOutput", "FrameGen", "FGOutput"),
    ("fgNvngxReplacement", "FrameGen", "FGNvngxReplacement"),
    ("hudFix", "OptiFG", "HUDFix"),
    ("forceReflex", "fakenvapi", "ForceReflex"),
    ("useGamesReflexMarkers", "DLSSG", "UseGamesReflexMarkers"),
    ("dxgiSpoofing", "Spoofing", "Dxgi"),
];
const STREAMLINE: &str = "streamlineVersion";

/// Those Parasol can do whole: one that installs something else, or sets what is not known here,
/// is left out.
pub fn presets(all: &Presets) -> Vec<Preset> {
    let is_known = |(key, value): (&String, &serde_json::Value)| {
        let is_setting = READY.iter().any(|(name, ..)| name == key) || key == STREAMLINE;
        match value.as_str() {
            Some(text) => is_setting && !text.contains(['\r', '\n']),
            None => value.is_null() || *value == false,
        }
    };
    let all = all.presets.iter().chain(&all.newer);
    let known = all.filter(|one| !one.id.is_empty() && one.rest.iter().all(is_known));
    known.cloned().collect()
}

/// Whether OptiScaler 10 is there, which has a folder of its own.
pub fn is_new(folder: &Folder) -> Result<bool> {
    let files = folder.files_of(&Component::OptiScaler)?;
    Ok(files.iter().any(|file| is_in_its_folder(file)))
}

pub fn is_in_its_folder(file: &str) -> bool {
    file.to_ascii_lowercase().starts_with("optiscaler/")
}

/// The first release of RHI's own repository that is of DLSS Enabler.
const ENABLER: &str = "https://api.github.com/repos/RankFTW/rhi-repo/releases?per_page=100";
const ENABLER_TAG: &str = "DLSS-Enabler-";

/// The files a preset needs beside OptiScaler's own.
pub fn fetch_for(cache: &Path, preset: &Preset, dlss: &Dlss) -> Result<Vec<Payload>> {
    let mut out = Vec::new();
    let mut put = |name: &str, contents: Vec<u8>| -> Result<()> {
        let contents = checked(name, contents, Arch::X64)?;
        let to = format!("OptiScaler/{name}");
        out.push(Payload::new(to, contents, Rule::Owned));
        Ok(())
    };
    if preset.deploy_streamline {
        let wanted = preset.rest.get(STREAMLINE).and_then(|v| v.as_str());
        let mut all = dlss.streamline.iter();
        let streamline = all.find(|one| match wanted {
            None | Some("latest") => true,
            Some(version) => one.version == version,
        });
        let missing = || Error::format("RHI does not list a Streamline version for this preset");
        let streamline = streamline.ok_or_else(missing)?;
        let bytes = web::kept(cache, &streamline.url, None)?;
        for (name, contents) in archive::zip(&bytes, |name| name.ends_with(".dll"))? {
            let name = name.rsplit('/').next().unwrap_or(&name);
            put(&format!("Streamline/{name}"), contents)?;
        }
        let frames = dlss.dlssg.first().ok_or_else(missing)?;
        let bytes = web::kept(cache, &frames.url, None)?;
        const FRAMES: &str = "nvngx_dlssg.dll";
        let dll = only(archive::zip(&bytes, |name| name.ends_with(FRAMES))?, FRAMES)?;
        put(&format!("Streamline/{FRAMES}"), dll)?;
    }
    if preset.deploy_dlss_enabler {
        let release = web::tagged(cache, ENABLER, ENABLER_TAG)?;
        let mut assets = release.assets.iter();
        let asset = assets
            .find(|asset| asset.name.ends_with(".zip"))
            .ok_or_else(|| Error::format("No DLSS Enabler release is available to download"))?;
        let bytes = web::kept(cache, &asset.browser_download_url, asset.sha256())?;
        let dll = archive::zip(&bytes, |name| name.ends_with("version.dll"))?;
        put("dlss-enabler-headless.dll", only(dll, "DLSS Enabler")?)?;
    }
    Ok(out)
}

/// Sets what a preset does, after taking back what the one before it did.
pub fn write_preset(folder: &Path, before: Option<&Preset>, now: Option<&Preset>) -> Result<()> {
    let at = folder.join(INI);
    let mut text = files::read_text(&at)?;
    for (is_back, preset) in [(true, before), (false, now)] {
        let Some(preset) = preset else { continue };
        for (name, section, key) in READY {
            if let Some(value) = preset.rest.get(name).and_then(|v| v.as_str()) {
                let value = if is_back { "auto" } else { value };
                text = ini::set(&text, section, key, Some(value));
            }
        }
    }
    files::write(&at, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preset_is_written_and_taken_back() {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join(INI);
        std::fs::write(&at, "[FrameGen]\r\nFGOutput=auto\r\nKept=1\r\n").unwrap();
        let of = |text: &str| -> Presets { serde_json::from_str(text).unwrap() };
        let all = of(r#"{"presets": [
            {"id": "a", "fgOutput": "dlssg", "forceReflex": "2", "installX": false},
            {"id": "b", "fgOutput": "xefg", "installUniversalMfg": true},
            {"id": "c", "fgOutput": "x\nLoadReshade=false"}],
            "presetsV2": [{"id": "d", "unheardOf": "1"}, {"id": "e", "hudFix": "true"}]}"#);
        let known = presets(&all);
        let ids: Vec<_> = known.iter().map(|one| one.id.as_str()).collect();
        assert_eq!(ids, ["a", "e"]);
        let get = |section: &str, key: &str| {
            ini::get(&std::fs::read_to_string(&at).unwrap(), section, key).unwrap_or_default()
        };
        write_preset(dir.path(), None, Some(&known[0])).unwrap();
        assert_eq!(get("FrameGen", "FGOutput"), "dlssg");
        assert_eq!(get("fakenvapi", "ForceReflex"), "2");
        write_preset(dir.path(), Some(&known[0]), Some(&known[1])).unwrap();
        assert_eq!(get("FrameGen", "FGOutput"), "auto");
        assert_eq!(get("OptiFG", "HUDFix"), "true");
        assert_eq!(get("FrameGen", "Kept"), "1");
    }

    #[test]
    fn a_choice_is_written_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join(INI);
        let text = "; x\r\n[Upscalers]\r\nDx12Upscaler=auto\r\n[FrameGen]\r\nEnabled=auto\r\n";
        std::fs::write(&at, text).unwrap();
        let api = Some(Api::Dx12);
        let chosen = || {
            let read = read(dir.path(), api).unwrap();
            read.iter().map(|s| s.chosen).collect::<Vec<_>>()
        };
        assert_eq!(chosen(), [Some(0), Some(0)]);
        write(dir.path(), api, "Upscaler", 2).unwrap();
        write(dir.path(), api, "Frame generation", 1).unwrap();
        assert_eq!(chosen(), [Some(2), Some(1)]);
        let text = std::fs::read_to_string(&at).unwrap();
        assert!(text.starts_with("; x\r\n[Upscalers]\r\nDx12Upscaler=fsr31\r\n"));
        std::fs::write(&at, text.replace("fsr31", "fsr22")).unwrap();
        assert_eq!(chosen(), [None, Some(1)]);
        assert_eq!(read(dir.path(), Some(Api::Dx11)).unwrap().len(), 1);
    }
}
