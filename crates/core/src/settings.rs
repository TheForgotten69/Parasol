use crate::Result;
use crate::base::files;
use crate::base::pe::Api;
use crate::games::Kind;
use crate::install::Component;
use crate::install::nvapi::Render;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// What the user decided about a game over what was detected, by the game's id.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<Kind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executable: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api: Option<Api>,
    /// The name of the native ReShade's configuration for this game (`RESHADE_PROFILE`); empty
    /// for the one it gives the game itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Whether the native ReShade is switched on for a program Parasol itself starts; none for
    /// off, or for what an emulator is set to in a game it runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_reshade: Option<bool>,
    /// The DLLs, and `PROTON_` variables, Parasol put in the launch options, which it may take out again.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub added_dlls: Vec<String>,
    /// Versions wanted over the newest: a number, `NIGHTLY`, or the path of an archive.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub builds: BTreeMap<Component, String>,
    /// OptiScaler's ready settings, by RHI's id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub optiscaler_preset: Option<String>,
    /// Of `wrappers::LEVELS`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hdr_level: Option<usize>,
    /// What the driver is told of DLSS.
    #[serde(skip_serializing_if = "Render::is_empty")]
    pub render: Render,
    /// Variables for the game's launch options, such as Proton's own; none takes out what the user
    /// wrote there, once.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, Option<String>>,
    /// Components `Update All` leaves as they are in this game.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub left_alone: BTreeSet<Component>,
    /// What Tune put in the game, which it takes out again when asked.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tuned: Vec<Component>,
    /// Tune gave it HDR.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tuned_hdr: bool,
    /// The user was told what mods may cost in a game with an anti-cheat.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub knows_guard: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_favourite: bool,
    /// Whether Proton is to give the game HDR; none leaves it as the launch options have it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hdr: Option<bool>,
    /// The name shown and looked up, over its store's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What the game is started with; none leaves the launch options as they are.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arguments: Option<String>,
    /// The user's own pictures, over its store's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub banner: Option<PathBuf>,
    /// The user's own words about it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Left out of the list of games.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_hidden: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Added {
    pub name: String,
    pub executable: PathBuf,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub games: BTreeMap<String, Choice>,
    pub added: Vec<Added>,
    /// The shader packs a game starts with; none for RHI's choice.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub packs: Option<Vec<String>>,
    /// Games taken out for good: their ids, and names to tell them by.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub removed: BTreeMap<String, String>,
    /// Folders with games of no store: one in each folder inside, or one there itself.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<PathBuf>,
    #[serde(flatten)]
    pub look: Look,
    pub options: Options,
}

/// A key as ReShade writes it: Windows' number for it, then whether Ctrl, Shift and Alt are held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    pub code: u8,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// The keys with a name of their own: as the desktop calls each, as it is told, and Windows'
/// number for it.
const KEYS: [(&str, &str, u8); 20] = [
    ("insert", "Insert", 0x2D),
    ("delete", "Delete", 0x2E),
    ("home", "Home", 0x24),
    ("end", "End", 0x23),
    ("pageup", "Page Up", 0x21),
    ("pagedown", "Page Down", 0x22),
    ("print", "Print Screen", 0x2C),
    ("scroll_lock", "Scroll Lock", 0x91),
    ("pause", "Pause", 0x13),
    ("space", "Space", 0x20),
    ("up", "Up", 0x26),
    ("down", "Down", 0x28),
    ("left", "Left", 0x25),
    ("right", "Right", 0x27),
    ("tab", "Tab", 0x09),
    ("enter", "Enter", 0x0D),
    ("num_lock", "Num Lock", 0x90),
    ("caps_lock", "Caps Lock", 0x14),
    ("menu", "Menu", 0x5D),
    ("`", "`", 0xC0),
];

impl Key {
    /// Windows' number for a key by the desktop's name for it; none for one that is not the
    /// same key on every keyboard.
    pub fn code(name: &str) -> Option<u8> {
        if let Some((.., code)) = KEYS.iter().find(|(one, ..)| *one == name) {
            return Some(*code);
        }
        match name.as_bytes() {
            [one] if one.is_ascii_alphanumeric() => Some(one.to_ascii_uppercase()),
            [b'f', ..] => {
                let nth: u8 = name[1..].parse().ok()?;
                (1..=24).contains(&nth).then(|| 0x6F + nth)
            }
            _ => None,
        }
    }

    pub fn name_of(code: u8) -> String {
        match (KEYS.iter().find(|(.., one)| *one == code), code) {
            (Some((_, name, _)), _) => (*name).to_string(),
            (_, 0x70..=0x87) => format!("F{}", code - 0x6F),
            _ if code.is_ascii_alphanumeric() => char::from(code).to_string(),
            _ => format!("{code:#04x}"),
        }
    }

    pub fn name(self) -> String {
        let held = [
            (self.ctrl, "Ctrl"),
            (self.shift, "Shift"),
            (self.alt, "Alt"),
        ];
        let held = held.into_iter().filter(|(is, _)| *is);
        let held: String = held.map(|(_, name)| format!("{name} + ")).collect();
        held + &Self::name_of(self.code)
    }

    pub fn written(self) -> String {
        let on = |held| u8::from(held);
        let (ctrl, shift, alt) = (on(self.ctrl), on(self.shift), on(self.alt));
        format!("{},{ctrl},{shift},{alt}", self.code)
    }
}

/// What is written in every game's `ReShade.ini`; none is left as it is there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReShade {
    pub overlay: Option<Key>,
    pub screenshot: Option<Key>,
    pub folder: Option<PathBuf>,
    /// A folder in that one for each game.
    pub folder_per_game: bool,
    /// Effects in tabs rather than in a tree.
    pub tabs: Option<bool>,
    /// The screen's brightest, in nits, for RenoDX.
    pub peak: Option<u32>,
}

/// What a click on Tune does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tune {
    pub reshade: bool,
    /// RenoDX, or Luma where it has none.
    pub hdr_mod: bool,
    pub optiscaler: bool,
    pub limiter: bool,
    /// The newest DLSS files that fit.
    pub dlss: bool,
    pub hdr: bool,
}

impl Default for Tune {
    fn default() -> Self {
        Self {
            reshade: true,
            hdr_mod: true,
            optiscaler: false,
            limiter: false,
            dlss: false,
            hdr: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    /// The code of the language shown; English when none.
    pub language: Option<String>,
    pub theme: Option<String>,
    /// New versions are only asked for when told to.
    pub checks_less: bool,
    pub updates_alone: bool,
    /// The components whose new versions are not told, by name.
    pub unchecked: BTreeSet<String>,
    pub reshade: ReShade,
    pub optiscaler_key: Option<u8>,
    /// The version of the native ReShade wanted over the newest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_reshade: Option<String>,
    pub tune: Tune,
    /// The screen itself is put in HDR while a game that is to have it runs.
    pub screen_hdr: bool,
    /// The main screen's mode while a game runs: `2560x1440@120`.
    pub resolution: Option<String>,
    pub backups: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Covers {
    #[default]
    Small,
    Medium,
    Large,
}

/// How the window is arranged, by RHI's names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    #[default]
    Spotlight,
    Tabs,
}

/// A window's size when it is not maximised, and whether it was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    pub width: u16,
    pub height: u16,
    pub is_maximised: bool,
}

/// What the list of games goes by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    #[default]
    Played,
    Name,
    Longest,
    /// By where they are from.
    Platform,
}

/// One of the user's own groups of games.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collection {
    pub name: String,
    /// Their ids.
    pub games: BTreeSet<String>,
}

/// How the window is laid out, which changes nothing in a game.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<Window>,
    pub layout: Layout,
    /// Of `Layout::Tabs`: the tab shown last, by its section's name, and how wide the list is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list_width: Option<u16>,
    /// The emulators whose games are shown under them, by id.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub unfolded: BTreeSet<String>,
    /// Each component's buttons on the page itself, rather than in the panel.
    pub shows_buttons: bool,
    pub covers: Covers,
    /// Covers side by side in the list; as many as suit the window when none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns: Option<usize>,
    /// The cards taken off the page, by their names.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub closed_cards: BTreeSet<String>,
    /// Those that are only there once asked for.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub opened_cards: BTreeSet<String>,
    /// Tells what achievements to be kept secret are.
    pub shows_secrets: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub collections: Vec<Collection>,
    pub order: Order,
    /// The game shown last, by its id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
    /// Where the cards are on the page, once moved: a column's name, and its cards' in order.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub places: BTreeMap<String, Vec<String>>,
}

impl Settings {
    fn at(config: &Path) -> PathBuf {
        config.join("settings.json")
    }

    /// A damaged file is an error rather than empty settings, which the next save would keep.
    pub fn load(config: &Path) -> Result<Self> {
        Ok(files::read_json(&Self::at(config))?.unwrap_or_default())
    }

    pub fn save(&self, config: &Path) -> Result<()> {
        files::write_json(&Self::at(config), self)
    }

    pub fn of(&self, id: &str) -> Choice {
        self.games.get(id).cloned().unwrap_or_default()
    }

    pub fn change(&mut self, id: &str, change: impl FnOnce(&mut Choice)) {
        let mut choice = self.of(id);
        change(&mut choice);
        match choice == Choice::default() {
            true => self.games.remove(id),
            false => self.games.insert(id.to_string(), choice),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_kept_and_a_cleared_one_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::load(dir.path()).unwrap();
        settings.change("steam:1", |c| c.api = Some(Api::Dx11));
        settings.save(dir.path()).unwrap();
        let mut again = Settings::load(dir.path()).unwrap();
        assert_eq!(again.of("steam:1").api, Some(Api::Dx11));
        again.change("steam:1", |c| c.api = None);
        assert!(again.games.is_empty());
    }

    #[test]
    fn a_key_is_read_by_its_name_and_told_by_it() {
        let key = |name| Key {
            code: Key::code(name).unwrap(),
            ctrl: false,
            shift: true,
            alt: false,
        };
        assert_eq!(key("home").written(), "36,0,1,0");
        assert_eq!(key("f10").name(), "Shift + F10");
        assert_eq!((key("f1").code, key("f24").code), (0x70, 0x87));
        assert_eq!(
            (key("k").name(), key("print").code),
            ("Shift + K".into(), 44)
        );
        assert_eq!(
            (Key::code("f25"), Key::code("è"), Key::code("fn")),
            (None, None, None)
        );
    }

    #[test]
    fn the_look_is_kept_beside_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::default();
        settings.look.covers = Covers::Large;
        settings.look.layout = Layout::Tabs;
        settings.look.closed_cards.insert("News".into());
        settings.save(dir.path()).unwrap();
        let again = Settings::load(dir.path()).unwrap();
        assert_eq!(again.look, settings.look);
        std::fs::write(Settings::at(dir.path()), "{\"shows_buttons\": true}").unwrap();
        assert!(Settings::load(dir.path()).unwrap().look.shows_buttons);
    }

    #[test]
    fn a_damaged_file_is_not_taken_for_empty() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(Settings::at(dir.path()), "{").unwrap();
        assert!(Settings::load(dir.path()).is_err());
    }
}
