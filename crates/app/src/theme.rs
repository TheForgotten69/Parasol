use gpui::{App, Global, Hsla, SharedString, Window, WindowAppearance, rgb};

/// gpui takes a family's own name only; `sans-serif` and `monospace` are fontconfig's to answer.
pub struct Fonts {
    pub text: SharedString,
    pub mono: SharedString,
}

impl Global for Fonts {}

impl Fonts {
    pub fn install(cx: &mut App) {
        let (text, mono) = match std::env::consts::OS {
            "linux" => (family("sans-serif"), family("monospace")),
            "macos" => (None, Some("Menlo".into())),
            _ => (None, Some("Consolas".into())),
        };
        let usual: SharedString = ".SystemUIFont".into();
        cx.set_global(Self {
            mono: mono.unwrap_or_else(|| usual.clone()),
            text: text.unwrap_or(usual),
        });
    }
}

fn family(generic: &str) -> Option<SharedString> {
    let told = std::process::Command::new("fc-match")
        .args(["-f", "%{family[0]}", generic])
        .output()
        .ok()?;
    let name = String::from_utf8(told.stdout).ok()?.trim().to_string();
    (!name.is_empty()).then(|| name.into())
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub window: Hsla,
    pub side: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub dim: Hsla,
    pub control: Hsla,
    pub control_hover: Hsla,
    pub chosen: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub on_accent: Hsla,
    pub focus: Hsla,
    pub good: Hsla,
    pub warn: Hsla,
    pub warn_ground: Hsla,
    pub bad: Hsla,
    pub bad_ground: Hsla,
}

impl Theme {
    pub fn of(window: &Window) -> Self {
        match window.appearance() {
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::light(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
        }
    }

    fn dark() -> Self {
        let c = |hex: u32| -> Hsla { rgb(hex).into() };
        Self {
            window: c(0x161b26),
            side: c(0x1b2130),
            card: c(0x1f2636),
            line: c(0x323b50),
            ink: c(0xf0ece3),
            dim: c(0xaab1c0),
            control: c(0x2f384d),
            control_hover: c(0x3b465f),
            chosen: c(0x37435c),
            accent: c(0xf2a541),
            accent_hover: c(0xf7b765),
            on_accent: c(0x1d1606),
            focus: c(0xfbd38f),
            good: c(0x86d39a),
            warn: c(0xf5c26b),
            warn_ground: c(0x352c1b),
            bad: c(0xff9384),
            bad_ground: c(0x3a2126),
        }
    }

    fn light() -> Self {
        let c = |hex: u32| -> Hsla { rgb(hex).into() };
        Self {
            window: c(0xfaf8f4),
            side: c(0xf1ede5),
            card: c(0xffffff),
            line: c(0xd8d2c5),
            ink: c(0x1f2430),
            dim: c(0x565d6d),
            control: c(0xe7e1d6),
            control_hover: c(0xdad3c5),
            chosen: c(0xe3d9c6),
            accent: c(0x9a5200),
            accent_hover: c(0x7f4300),
            on_accent: c(0xffffff),
            focus: c(0x9a5200),
            good: c(0x1d6b35),
            warn: c(0x7a4b00),
            warn_ground: c(0xfbedcf),
            bad: c(0xa3271b),
            bad_ground: c(0xfadfdb),
        }
    }
}
