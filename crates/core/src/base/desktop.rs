//! The colours the desktop's own programs are drawn in.

use super::feed::Listed;
use super::ini::Ini;
use std::path::Path;
use std::process::Command;

/// Each is `0xRRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colours {
    /// Behind what is read.
    pub ground: u32,
    /// The frame of a window around that.
    pub panel: u32,
    pub ink: u32,
    pub dim: u32,
    pub accent: u32,
    pub good: u32,
    pub warn: u32,
    pub bad: u32,
}

/// None on a desktop that does not tell, or that is light: the games' pictures and all that lies
/// over them are made for dark.
pub fn colours(config: &Path) -> Option<Colours> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let found = match desktop {
        name if name.contains("KDE") => {
            plasma(&std::fs::read_to_string(config.join("kdeglobals")).ok()?)
        }
        name if name.contains("GNOME") => gnome(&setting("accent-color")?),
        _ => None,
    };
    found.filter(|found| brightness(found.ground) < 128)
}

fn brightness(colour: u32) -> u32 {
    let part = |shift: u32| colour >> shift & 0xFF;
    (part(16) * 299 + part(8) * 587 + part(0) * 114) / 1000
}

/// Plasma writes the whole of its colour scheme in its settings, `r,g,b` each.
fn plasma(text: &str) -> Option<Colours> {
    let ini = Ini::parse(text).ok()?;
    let of = |section: &str, key: &str| {
        let section = ini.0.iter().find(|one| one.name == section)?;
        let parts = section.get(key)?.split(',');
        let mut parts = parts.map(|part| part.trim().parse::<u8>());
        let mut part = || Some(u32::from(parts.next()?.ok()?));
        Some(part()? << 16 | part()? << 8 | part()?)
    };
    let view = |key| of("Colors:View", key);
    Some(Colours {
        ground: view("BackgroundNormal")?,
        panel: of("Colors:Window", "BackgroundNormal")?,
        ink: view("ForegroundNormal")?,
        dim: view("ForegroundInactive")?,
        accent: of("Colors:Selection", "BackgroundNormal")?,
        good: view("ForegroundPositive")?,
        warn: view("ForegroundNeutral")?,
        bad: view("ForegroundNegative")?,
    })
}

/// Adwaita's dark colours, which GNOME has no setting for, around the accent chosen.
fn gnome(accent: &str) -> Option<Colours> {
    let accent = match accent.trim().trim_matches('\'') {
        "blue" => 0x3584E4,
        "teal" => 0x2190A4,
        "green" => 0x3A944A,
        "yellow" => 0xC88800,
        "orange" => 0xED5B00,
        "red" => 0xE62D42,
        "pink" => 0xD56199,
        "purple" => 0x9141AC,
        "slate" => 0x6F8396,
        _ => return None,
    };
    Some(Colours {
        ground: 0x1D1D20,
        panel: 0x2E2E32,
        ink: 0xFFFFFF,
        dim: 0x9A9A9F,
        accent,
        good: 0x57E389,
        warn: 0xF8E45C,
        bad: 0xFF7B63,
    })
}

fn setting(name: &str) -> Option<String> {
    let told = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", name])
        .output();
    let told = told.ok().filter(|told| told.status.success())?;
    String::from_utf8(told.stdout).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DARK: &str = "[Colors:Header][Inactive]\nBackgroundNormal=1,1,1\n\n\
        [Colors:Selection]\nBackgroundNormal=43,141,232\n\n\
        [Colors:View]\nBackgroundNormal=36,36,36\nForegroundInactive=207,207,207\n\
        ForegroundNegative=218,77,86\nForegroundNeutral=241,190,37\nForegroundNormal=247,248,249\n\
        ForegroundPositive=39,174,96\n\n[Colors:Window]\nBackgroundNormal=55,55,55\n";

    #[test]
    fn plasmas_colours_are_read_from_its_settings() {
        let found = plasma(DARK).unwrap();
        assert_eq!((found.ground, found.panel), (0x242424, 0x373737));
        assert_eq!((found.accent, found.good), (0x2B8DE8, 0x27AE60));
        assert_eq!(plasma("[General]\nTerminalApplication=kitty\n"), None);
        assert_eq!(plasma(&DARK.replace("36,36,36", "36,300,36")), None);
    }

    #[test]
    fn gnomes_accent_is_told_by_its_name() {
        assert_eq!(gnome("'teal'\n").unwrap().accent, 0x2190A4);
        assert_eq!(gnome("'mauve'"), None);
        assert!(brightness(0xEFF0F1) > 128 && brightness(0x242424) < 128);
    }
}
