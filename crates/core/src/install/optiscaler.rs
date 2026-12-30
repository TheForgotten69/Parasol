//! The few of OptiScaler's settings that decide whether it does anything. The rest are in its
//! own menu, in the game.

use crate::base::error::Result;
use crate::base::pe::Api;
use crate::base::{files, ini};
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
        about: "What draws the picture, whichever one is chosen in the game",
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
            about: "Frames made in between, from the upscaler's own data. The game's interface may flicker",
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

#[cfg(test)]
mod tests {
    use super::*;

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
