use std::path::{Path, PathBuf};

/// Every folder Parasol reads or writes hangs off these, so a test can run on a scratch home.
#[derive(Clone, Debug)]
pub struct Dirs {
    pub home: PathBuf,
    /// `XDG_DATA_HOME`: where the Vulkan loader looks for the user's layers.
    pub user_data: PathBuf,
    pub user_config: PathBuf,
    pub user_cache: PathBuf,
    /// Parasol's own.
    pub config: PathBuf,
    pub data: PathBuf,
    pub cache: PathBuf,
}

impl Dirs {
    pub fn from_environment() -> Option<Self> {
        let set = |name: &str| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        if cfg!(windows) {
            let home = set("USERPROFILE")?;
            let roaming = set("APPDATA").unwrap_or_else(|| home.join("AppData/Roaming"));
            let local = set("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData/Local"));
            return Some(Self {
                config: roaming.join("Parasol"),
                data: local.join("Parasol"),
                cache: local.join("Parasol/cache"),
                user_cache: local.clone(),
                user_data: local,
                user_config: roaming,
                home,
            });
        }
        let mut dirs = Self::under(&set("HOME")?);
        if let Some(data) = set("XDG_DATA_HOME") {
            dirs.data = data.join("parasol");
            dirs.user_data = data;
        }
        if let Some(config) = set("XDG_CONFIG_HOME") {
            dirs.config = config.join("parasol");
            dirs.user_config = config;
        }
        if let Some(cache) = set("XDG_CACHE_HOME") {
            dirs.cache = cache.join("parasol");
            dirs.user_cache = cache;
        }
        Some(dirs)
    }

    /// The defaults for a home folder, whatever the environment says.
    pub fn under(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
            user_data: home.join(".local/share"),
            user_config: home.join(".config"),
            user_cache: home.join(".cache"),
            config: home.join(".config/parasol"),
            data: home.join(".local/share/parasol"),
            cache: home.join(".cache/parasol"),
        }
    }
}
