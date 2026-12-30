pub mod folder;
pub mod launch;
pub mod native;
pub mod windows;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Component {
    ReShade,
    RenoDx,
    OptiScaler,
    NativeReShade,
}

impl Component {
    pub const WINDOWS: [Component; 3] =
        [Component::ReShade, Component::RenoDx, Component::OptiScaler];

    pub fn name(self) -> &'static str {
        match self {
            Component::ReShade => "ReShade",
            Component::RenoDx => "RenoDX",
            Component::OptiScaler => "OptiScaler",
            Component::NativeReShade => "Native ReShade",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Component::ReShade => "Post-processing effects, with add-on support",
            Component::RenoDx => "HDR and better tone mapping, as a ReShade add-on",
            Component::OptiScaler => "DLSS, FSR and XeSS in games that support any of them",
            Component::NativeReShade => "ReShade as a Vulkan layer, for native games and emulators",
        }
    }
}

/// What becomes of a file that is already there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Replaced by an update, and the game's own put back when removed.
    Owned,
    /// Settings and shaders: written when missing, and the user's from then on.
    Seed,
    /// The game's own is as good.
    KeepExisting,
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
