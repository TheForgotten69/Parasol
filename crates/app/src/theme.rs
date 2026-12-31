use gpui::{App, Global, Hsla, SharedString, rgb};
use parasol_core::base::desktop::Colours;
use std::cell::Cell;

/// The sizes text has.
pub mod text {
    use gpui::{Pixels, px};

    pub const CAPTION: Pixels = px(11.);
    pub const SMALL: Pixels = px(12.);
    pub const BODY: Pixels = px(13.);
    pub const LABEL: Pixels = px(14.);
    pub const HEADING: Pixels = px(16.);
    pub const TITLE: Pixels = px(18.);
    pub const DISPLAY: Pixels = px(22.);
}

/// How round corners are, but for what is a circle or a pill.
pub mod corner {
    use gpui::{Pixels, px};

    pub const SMALL: Pixels = px(6.);
    pub const CONTROL: Pixels = px(8.);
    pub const MEDIUM: Pixels = px(10.);
    pub const CARD: Pixels = px(12.);
    pub const PANEL: Pixels = px(16.);
}

/// gpui takes a family's own name only; `monospace` is fontconfig's to answer.
pub struct Fonts {
    pub text: SharedString,
    pub mono: SharedString,
}

impl Global for Fonts {}

impl Fonts {
    /// The desktop's own fonts.
    pub fn install(cx: &mut App) {
        let usual: SharedString = ".SystemUIFont".into();
        let text = chosen().or_else(|| known("sans-serif"));
        let mono = known("monospace");
        cx.set_global(Self {
            text: text.unwrap_or_else(|| usual.clone()),
            mono: mono.unwrap_or(usual),
        });
    }
}

fn told(program: &str, arguments: &[&str]) -> Option<String> {
    let told = std::process::Command::new(program)
        .args(arguments)
        .output()
        .ok()
        .filter(|told| told.status.success())?;
    Some(String::from_utf8(told.stdout).ok()?.trim().to_string())
}

fn known(family: &str) -> Option<SharedString> {
    let name = told("fc-match", &["-f", "%{family[0]}", family])?;
    (!name.is_empty()).then(|| name.into())
}

/// The font chosen in the desktop's settings; KDE keeps it here too.
fn chosen() -> Option<SharedString> {
    let desktop = ["get", "org.gnome.desktop.interface", "font-name"];
    let family = family(&told("gsettings", &desktop)?)?;
    // One that is not installed is answered with another.
    known(&family).filter(|name| name.eq_ignore_ascii_case(&family))
}

/// The family in `'Noto Sans, Bold 10'`.
fn family(font: &str) -> Option<String> {
    let font = font.trim_matches('\'');
    let is_size = |word: &str| word.parse::<f32>().is_ok();
    let name = match font.rsplit_once(' ') {
        Some((name, size)) if is_size(size) => name,
        _ => font,
    };
    let name = name.split(',').next()?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

#[derive(Clone, Copy)]
pub struct Paint {
    pub ground: Hsla,
    pub hover: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
}

/// The colours shown: RHI's Spotlight layout's own (its `TabsTheme.cs`), or made from one of its
/// themes. All are dark, as the game launchers are: the games' pictures carry the colour.
#[derive(Clone, Copy)]
pub struct Theme {
    pub window: Hsla,
    /// Behind the cards of a game's page.
    pub page: Hsla,
    /// The bars, the list of games and the panels.
    pub side: Hsla,
    pub card: Hsla,
    pub card_hover: Hsla,
    pub line: Hsla,
    /// Around a cover pointed at.
    pub cover_hover: Hsla,
    pub ink: Hsla,
    /// Text to read, under a title.
    pub text: Hsla,
    pub dim: Hsla,
    pub accent: Hsla,
    pub link: Hsla,
    pub focus: Hsla,
    /// What is installed or set.
    pub good: Hsla,
    pub warn: Hsla,
    pub warn_ground: Hsla,
    pub bad: Hsla,
    pub bad_ground: Hsla,
    /// Behind an open panel.
    pub shade: Hsla,
    pub plain: Paint,
    pub chip: Paint,
    pub chosen: Paint,
    pub action: Paint,
    pub add: Paint,
    pub launch: Paint,
    /// Something newer is out.
    pub update: Paint,
    /// A switch beside the launch button that is on.
    pub on: Paint,
    /// Beside something that is not there, that is, and that has a newer version.
    pub dots: [Hsla; 3],
    /// The part of the launch button that opens its menu.
    pub launch_more: Hsla,
    pub bar: Hsla,
    pub bar_ground: Hsla,
    /// Behind an achievement still to be earned.
    pub locked: Hsla,
    pub starred: Paint,
    pub remove: Paint,
}

thread_local! {
    static NOW: Cell<Theme> = Cell::new(Theme::usual());
    static DESKTOP: Cell<Option<Colours>> = const { Cell::new(None) };
}

/// One of RHI's themes (its `ThemePalette.cs`).
pub struct Preset {
    pub name: &'static str,
    ground: u32,
    panel: u32,
    line: u32,
    dim: u32,
    ink: u32,
    accent: u32,
    button: u32,
    good: u32,
    update: u32,
    warn: u32,
    bad: u32,
}

const fn preset(name: &'static str, of: [u32; 11]) -> Preset {
    Preset {
        name,
        ground: of[0],
        panel: of[1],
        line: of[2],
        dim: of[3],
        ink: of[4],
        accent: of[5],
        button: of[6],
        good: of[7],
        update: of[8],
        warn: of[9],
        bad: of[10],
    }
}

/// RHI's own colours, which are used too where the desktop does not tell its.
pub const USUAL: &str = "Default";

#[rustfmt::skip]
pub const PRESETS: [Preset; 8] = [
    preset("OLED Black", [0x000000, 0x0A0C0F, 0x1E242C, 0x66717F, 0xE8ECF2, 0x4DC9E6, 0x7AACDD, 0x5ECB7D, 0xB898E8, 0xD4A856, 0xE07070]),
    preset("Midnight Blue", [0x0B1020, 0x111830, 0x22305A, 0x6A7BA8, 0xE6ECFF, 0x6AA8FF, 0x8AB4FF, 0x5ECB7D, 0xB898E8, 0xD4A856, 0xE07070]),
    preset("Ember", [0x161210, 0x1E1814, 0x3A2E26, 0x8A7A6E, 0xF2EAE4, 0xFF9A4D, 0xE8A070, 0x5ECB7D, 0xC8A0E8, 0xE8D060, 0xE87070]),
    preset("Forest", [0x0F1512, 0x141C17, 0x24332A, 0x6E8577, 0xE6F0EA, 0x7FD6C2, 0x9CC4A8, 0x5ECB7D, 0xB898E8, 0xD4A856, 0xE07070]),
    preset("Kiro", [0x19161D, 0x211D25, 0x38343B, 0x938F9B, 0xF4F2F7, 0xA97AF4, 0x9E61FF, 0x80FFB5, 0xF38BC8, 0xF1C587, 0xE5737A]),
    preset("Slate", [0x141414, 0x1C1C1C, 0x303030, 0x7A7A7A, 0xECECEC, 0x9AB8D0, 0xA8B4C4, 0x5ECB7D, 0xB898E8, 0xD4A856, 0xE07070]),
    preset("High Contrast", [0x000000, 0x0A0A0A, 0x5A6475, 0xA8B2C0, 0xFFFFFF, 0x5FE0FF, 0x9CC8FF, 0x6CF08E, 0xD2B4FF, 0xFFD060, 0xFF7A7A]),
    preset("Colour-blind Friendly", [0x121518, 0x181D23, 0x283240, 0x6B7A8E, 0xE8ECF2, 0x4DC9E6, 0xA8B4D0, 0x4FA3E8, 0xCC79A7, 0xF0E442, 0xE8743B]),
];

/// `to` over `from`, as much of it as `share` says.
fn mix(from: u32, to: u32, share: f32) -> u32 {
    let part = |shift: u32| {
        let (from, to) = ((from >> shift & 0xFF) as f32, (to >> shift & 0xFF) as f32);
        ((from + (to - from) * share).round() as u32) << shift
    };
    part(16) | part(8) | part(0)
}

impl From<&Colours> for Preset {
    fn from(of: &Colours) -> Self {
        Self {
            name: "System",
            ground: of.ground,
            panel: of.panel,
            line: mix(of.panel, of.ink, 0.12),
            dim: of.dim,
            ink: of.ink,
            accent: of.accent,
            button: mix(of.accent, of.ink, 0.35),
            good: of.good,
            // No desktop has a colour for it.
            update: 0xB898E8,
            warn: of.warn,
            bad: of.bad,
        }
    }
}

impl From<&Preset> for Theme {
    fn from(p: &Preset) -> Self {
        let c = |hex: u32| -> Hsla { rgb(hex).into() };
        let paint = |of: u32, share: f32| Paint {
            ground: c(mix(p.panel, of, share)),
            hover: c(mix(p.panel, of, share + 0.07)),
            line: c(mix(p.panel, of, share + 0.2)),
            ink: c(mix(of, p.ink, 0.25)),
        };
        let card = mix(p.panel, p.ink, 0.025);
        let hover = mix(p.panel, p.ink, 0.07);
        let edge = mix(p.line, p.ink, 0.05);
        let plain = Paint {
            ground: c(mix(p.panel, p.ink, 0.04)),
            hover: c(mix(p.panel, p.ink, 0.1)),
            line: c(edge),
            ink: c(mix(p.ink, p.dim, 0.2)),
        };
        Self {
            window: c(mix(p.ground, 0, 0.3)),
            page: c(p.ground),
            side: c(mix(p.ground, p.panel, 0.5)),
            card: c(card),
            card_hover: c(hover),
            line: c(p.line),
            cover_hover: c(mix(p.line, p.ink, 0.25)),
            ink: c(p.ink),
            text: c(mix(p.dim, p.ink, 0.5)),
            dim: c(mix(p.dim, p.ink, 0.2)),
            accent: c(p.accent),
            link: c(mix(p.accent, p.ink, 0.25)),
            focus: c(mix(p.accent, p.ink, 0.55)),
            good: c(p.good),
            warn: c(p.warn),
            warn_ground: c(mix(p.panel, p.warn, 0.1)),
            bad: c(p.bad),
            bad_ground: c(mix(p.panel, p.bad, 0.1)),
            shade: rgb(mix(p.ground, 0, 0.6)).into(),
            plain,
            chip: plain,
            chosen: Paint {
                ink: c(p.ink),
                ..paint(p.accent, 0.22)
            },
            action: paint(p.button, 0.12),
            add: paint(p.good, 0.12),
            launch: Paint {
                ink: c(mix(p.good, 0xFFFFFF, 0.88)),
                ..paint(mix(p.good, 0, 0.35), 0.55)
            },
            update: paint(p.update, 0.2),
            on: paint(p.update, 0.14),
            dots: [c(mix(p.line, p.ink, 0.15)), c(p.good), c(p.update)],
            launch_more: c(mix(p.panel, mix(p.good, 0, 0.35), 0.42)),
            bar: c(p.accent),
            bar_ground: c(edge),
            locked: c(mix(p.ground, p.panel, 0.7)),
            starred: paint(p.warn, 0.1),
            remove: paint(p.bad, 0.1),
        }
        .shaded()
    }
}

impl Theme {
    pub fn now() -> Self {
        NOW.get()
    }

    /// Shows these colours from now on; the desktop's when none, or none there are.
    pub fn choose(name: Option<&str>) {
        let named = name.and_then(|name| PRESETS.iter().find(|one| one.name == name));
        let desktop = DESKTOP.get().filter(|_| name != Some(USUAL));
        NOW.set(match (named, desktop) {
            (Some(preset), _) => Self::from(preset),
            (None, Some(desktop)) => Self::from(&Preset::from(&desktop)),
            (None, None) => Self::usual(),
        });
    }

    /// What the desktop's colours are now, for the next `choose`; tells whether they changed.
    pub fn follow(desktop: Option<Colours>) -> bool {
        DESKTOP.replace(desktop) != desktop
    }

    fn shaded(self) -> Self {
        Self {
            shade: self.shade.opacity(0.62),
            ..self
        }
    }

    fn usual() -> Self {
        let c = |hex: u32| -> Hsla { rgb(hex).into() };
        let paint = |ground, hover, line, ink| Paint {
            ground: c(ground),
            hover: c(hover),
            line: c(line),
            ink: c(ink),
        };
        Self {
            window: c(0x0b0f17),
            page: c(0x121518),
            side: c(0x0e131d),
            card: c(0x121824),
            card_hover: c(0x182031),
            line: c(0x1f2737),
            cover_hover: c(0x3a4a66),
            ink: c(0xe6eaf2),
            text: c(0xaeb7c7),
            dim: c(0x8d97aa),
            accent: c(0x6fa8ff),
            link: c(0x8db8ff),
            focus: c(0xb7d5ff),
            good: c(0x7fe0a0),
            warn: c(0xf0c35a),
            warn_ground: c(0x221c10),
            bad: c(0xff9aa8),
            bad_ground: c(0x1f1217),
            shade: c(0x050810).opacity(0.62),
            plain: paint(0x141a26, 0x1e2738, 0x263042, 0xc9d1de),
            chip: paint(0x151c29, 0x1e2738, 0x263042, 0xc9d1de),
            chosen: paint(0x22304a, 0x22304a, 0x4c74b0, 0xe6eaf2),
            action: paint(0x141f33, 0x1a2944, 0x2a3d63, 0xa9c6ff),
            add: paint(0x13261c, 0x183222, 0x24563a, 0x7fe0a0),
            launch: paint(0x1d5c36, 0x236b40, 0x2f7a4a, 0xeffff4),
            update: paint(0x2a2050, 0x33285f, 0x4a3a7a, 0xd9c8ff),
            on: paint(0x221a40, 0x2a2050, 0x4a3a7a, 0xd9c8ff),
            dots: [c(0x3a4458), c(0x5ecb7d), c(0xb898e8)],
            launch_more: c(0x1a5231),
            bar: c(0x3d8bff),
            bar_ground: c(0x263042),
            locked: c(0x0f141e),
            starred: paint(0x221c10, 0x2a2214, 0x4f4123, 0xf0c35a),
            remove: paint(0x1f1217, 0x2a161d, 0x4a2630, 0xff9aa8),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{family, mix};

    #[test]
    fn a_family_is_read_from_a_desktops_font() {
        assert_eq!(family("'Noto Sans  10'").as_deref(), Some("Noto Sans"));
        assert_eq!(
            family("'Noto Sans, Bold 10.5'").as_deref(),
            Some("Noto Sans")
        );
        assert_eq!(family("'Cantarell'").as_deref(), Some("Cantarell"));
        assert_eq!(family("''"), None);
    }

    #[test]
    fn colours_are_mixed_part_by_part() {
        assert_eq!(mix(0x102030, 0x304050, 0.5), 0x203040);
        assert_eq!(
            (mix(0x123456, 0, 0.), mix(0, 0x123456, 1.)),
            (0x123456, 0x123456)
        );
    }
}
