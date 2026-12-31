//! The pictures built into the program.

use gpui::{AssetSource, Image, ImageFormat, SharedString};
use std::borrow::Cow;
use std::sync::{Arc, LazyLock};

pub struct Assets;

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        const ICONS: &[(&str, &[u8])] = &[$((
            concat!("icons/", $name, ".svg"),
            include_bytes!(concat!("../assets/icons/", $name, ".svg")),
        )),*];
    };
}

icons![
    "check", "close", "covers", "down", "folder", "funnel", "gear", "info", "left", "lines",
    "link", "pad", "picture", "play", "plus", "refresh", "right", "sliders", "star", "star-on",
    "trash", "warning",
];

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let icon = ICONS.iter().find(|(name, _)| *name == path);
        Ok(icon.map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let names = ICONS.iter().map(|(name, _)| *name);
        Ok(names
            .filter(|name| name.starts_with(path))
            .map(SharedString::from)
            .collect())
    }
}

/// The mark of the store a game is from, by `Game::source`; none for one RHI has no mark of.
pub fn store(source: &str) -> Option<Arc<Image>> {
    static STORES: LazyLock<[(&str, Arc<Image>); 3]> = LazyLock::new(|| {
        let png = |bytes: &[u8]| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()));
        [
            ("Steam", png(include_bytes!("../assets/icons/steam.png"))),
            ("GOG", png(include_bytes!("../assets/icons/gog.png"))),
            ("Epic", png(include_bytes!("../assets/icons/epic.png"))),
        ]
    });
    let store = STORES.iter().find(|(name, _)| source.starts_with(name));
    store.map(|(_, picture)| picture.clone())
}

/// Parasol's own icon.
pub fn logo() -> Arc<Image> {
    static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
        let bytes = include_bytes!("../assets/parasol.svg").to_vec();
        Arc::new(Image::from_bytes(ImageFormat::Svg, bytes))
    });
    LOGO.clone()
}
