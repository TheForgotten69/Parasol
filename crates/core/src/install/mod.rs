pub mod addons;
pub mod dlss;
pub mod folder;
pub mod launch;
pub mod native;
pub mod nvapi;
pub mod optiscaler;
pub mod presets;
pub mod shaders;
pub mod windows;
pub mod wrappers;

use serde::{Deserialize, Serialize};

/// Kept in a folder's records by the text it turns into.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub enum Component {
    ReShade,
    RenoDx,
    Luma,
    OptiScaler,
    ReFramework,
    /// Lilium's, which draws in HDR.
    Dxvk,
    AsiLoader,
    NativeReShade,
    /// DLLs a game has of its own, in another version.
    Dlss(dlss::Kind),
    /// By its id in the list, or `own:` and the name of a file the user gave.
    Addon(String),
    /// A DLL or `.asi` mod of the user's, by the name it has in the game.
    Dll(String),
}

const ADDON: &str = "addon:";
const DLSS: &str = "dlss:";
const DLL: &str = "dll:";

impl From<Component> for String {
    fn from(component: Component) -> Self {
        match component {
            Component::ReShade => "ReShade".into(),
            Component::RenoDx => "RenoDx".into(),
            Component::Luma => "Luma".into(),
            Component::OptiScaler => "OptiScaler".into(),
            Component::ReFramework => "ReFramework".into(),
            Component::Dxvk => "Dxvk".into(),
            Component::AsiLoader => "AsiLoader".into(),
            Component::NativeReShade => "NativeReShade".into(),
            Component::Dlss(kind) => format!("{DLSS}{}", kind.key()),
            Component::Addon(id) => format!("{ADDON}{id}"),
            Component::Dll(name) => format!("{DLL}{name}"),
        }
    }
}

impl TryFrom<String> for Component {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        Ok(match text.as_str() {
            "ReShade" => Component::ReShade,
            "RenoDx" => Component::RenoDx,
            "Luma" => Component::Luma,
            "OptiScaler" => Component::OptiScaler,
            "ReFramework" => Component::ReFramework,
            "Dxvk" => Component::Dxvk,
            "AsiLoader" => Component::AsiLoader,
            "NativeReShade" => Component::NativeReShade,
            other => {
                let addon = other.strip_prefix(ADDON).map(|id| Self::Addon(id.into()));
                let dlss = || dlss::Kind::of_key(other.strip_prefix(DLSS)?).map(Self::Dlss);
                let dll = || Some(Self::Dll(other.strip_prefix(DLL)?.into()));
                addon
                    .or_else(dlss)
                    .or_else(dll)
                    .ok_or_else(|| format!("{other} is from a newer version of Parasol"))?
            }
        })
    }
}

impl Component {
    pub fn name(&self) -> &str {
        match self {
            Component::ReShade => "ReShade",
            Component::RenoDx => "RenoDX",
            Component::Luma => "Luma",
            Component::OptiScaler => "OptiScaler",
            Component::ReFramework => "RE Framework",
            Component::Dxvk => "DXVK HDR",
            Component::AsiLoader => "ASI Loader",
            Component::NativeReShade => "Native ReShade",
            Component::Dlss(kind) => kind.name(),
            Component::Addon(id) => id.strip_prefix(OWN).unwrap_or(id),
            Component::Dll(name) => name,
        }
    }
}

/// A version the user chose over the newest: a number, or this one, which is built each day.
pub const NIGHTLY: &str = "nightly";
/// The newest, where RHI's list names an older one for a game.
pub const NEWEST: &str = "newest";

/// Before the name of an add-on that is in no list.
pub const OWN: &str = "own:";

/// What becomes of a file that is already there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Replaced by an update, and the game's own put back when removed.
    Owned,
    /// Settings and shaders: written when missing, and the user's from then on.
    Seed,
    /// The game's own is as good.
    KeepExisting,
    /// Takes the place of a file the game ships. When the game brings a newer one, that stays.
    Swapped,
}

#[derive(Clone, Debug)]
pub struct Payload {
    /// With forward slashes, from the folder it is installed in.
    pub path: String,
    pub contents: Vec<u8>,
    pub rule: Rule,
}

impl Payload {
    pub fn new(path: impl Into<String>, contents: impl Into<Vec<u8>>, rule: Rule) -> Self {
        Self {
            path: path.into(),
            contents: contents.into(),
            rule,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Package {
    pub version: String,
    pub files: Vec<Payload>,
}
