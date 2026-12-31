//! What NVIDIA's driver is told of DLSS in a game. On Linux DXVK-NVAPI, which Proton has, reads it
//! from variables (github.com/jp7677/dxvk-nvapi/wiki/Passing-driver-settings).

use serde::{Deserialize, Serialize};

pub const PREFIX: &str = "DXVK_NVAPI_DRS_";

/// The models NVIDIA has for each, by letter; `latest` is the one it recommends.
pub const LATEST: &str = "latest";
pub const UPSCALING: [&str; 7] = [LATEST, "M", "L", "K", "J", "F", "E"];
pub const RECONSTRUCTION: [&str; 4] = [LATEST, "F", "E", "D"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scale {
    Native,
    Quality,
    Balanced,
    Performance,
    UltraPerformance,
    /// Of the screen's own size, in hundredths of each side: 33 to 100.
    Percent(u8),
}

impl Scale {
    pub const ALL: [Self; 7] = [
        Self::Native,
        Self::Percent(85),
        Self::Percent(75),
        Self::Quality,
        Self::Balanced,
        Self::Performance,
        Self::UltraPerformance,
    ];
}

/// What stands over the game's own settings; none leaves those.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Render {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upscaling: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reconstruction: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<Scale>,
    /// Frames shown for each that the game draws: 2 to 6.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frames: Option<u8>,
}

impl Render {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn variables(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        let mut set = |name: &str, value: String| out.push((format!("{PREFIX}{name}"), value));
        if self.is_empty() {
            return out;
        }
        for (part, preset) in [("SR", &self.upscaling), ("RR", &self.reconstruction)] {
            if let Some(preset) = preset {
                let preset = preset.to_lowercase();
                set(&format!("NGX_DLSS_{part}_OVERRIDE"), "on".into());
                set(
                    &format!("NGX_DLSS_{part}_OVERRIDE_RENDER_PRESET_SELECTION"),
                    format!("render_preset_{preset}"),
                );
            }
            let Some(scale) = self.scale else { continue };
            let mode = match scale {
                Scale::Native => "dlaa",
                Scale::Quality => "quality",
                Scale::Balanced => "balanced",
                Scale::Performance => "performance",
                Scale::UltraPerformance => "ultra_performance",
                Scale::Percent(_) => "custom",
            };
            set(&format!("NGX_DLSS_{part}_MODE"), mode.into());
            if let Scale::Percent(percent) = scale {
                set(
                    &format!("NGX_DLSS_{part}_OVERRIDE_SCALING_RATIO"),
                    percent.clamp(33, 100).to_string(),
                );
            }
        }
        if let Some(frames) = self.frames {
            set("NGX_DLSS_FG_OVERRIDE", "on".into());
            // It counts those made, not those shown.
            let made = frames.clamp(2, 6) - 1;
            set("NGX_DLSSG_MULTI_FRAME_COUNT", made.to_string());
        }
        // Without it the games that have DLSS through Streamline do not follow.
        set("SL_DLSS_OVERRIDE", "on".into());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_choice_has_its_variables() {
        assert_eq!(Render::default().variables(), []);
        let told = |render: Render| {
            let pairs = render.variables().into_iter();
            let pairs = pairs.map(|(name, value)| {
                let name = name.strip_prefix(PREFIX).unwrap().to_string();
                format!("{name}={value}")
            });
            pairs.collect::<Vec<_>>()
        };
        let render = Render {
            upscaling: Some("K".into()),
            frames: Some(4),
            ..Render::default()
        };
        assert_eq!(
            told(render),
            [
                "NGX_DLSS_SR_OVERRIDE=on",
                "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION=render_preset_k",
                "NGX_DLSS_FG_OVERRIDE=on",
                "NGX_DLSSG_MULTI_FRAME_COUNT=3",
                "SL_DLSS_OVERRIDE=on",
            ]
        );
        let render = Render {
            scale: Some(Scale::Percent(75)),
            ..Render::default()
        };
        assert_eq!(
            told(render),
            [
                "NGX_DLSS_SR_MODE=custom",
                "NGX_DLSS_SR_OVERRIDE_SCALING_RATIO=75",
                "NGX_DLSS_RR_MODE=custom",
                "NGX_DLSS_RR_OVERRIDE_SCALING_RATIO=75",
                "SL_DLSS_OVERRIDE=on",
            ]
        );
    }
}
