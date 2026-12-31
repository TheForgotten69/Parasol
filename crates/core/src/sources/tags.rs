//! What shader packs and add-ons are for, told by the words of who made them: no list says it, and
//! one that is new has its tags at once.

/// In the order they are shown. A word that ends in `*` may go on.
const TAGS: [(&str, &[&str]); 16] = [
    ("HDR", &["hdr", "autohdr", "tone mapping"]),
    ("OLED", &["oled", "abl", "burn-in"]),
    (
        "Frame limiter",
        &["fps limiter", "frame limiter", "limits the frame rate"],
    ),
    (
        "DLSS and frame generation",
        &["dlss*", "frame generation", "mfg"],
    ),
    (
        "Color",
        &["color*", "curves", "lut", "luts", "multi-lut", "vibrance"],
    ),
    (
        "Lighting",
        &[
            "light",
            "lighting",
            "lamps",
            "global illumination",
            "gi",
            "rtgi",
            "ambient occlusion",
            "ao",
            "mxao",
            "ssr",
            "reflections",
            "ray tracing",
            "path tracing",
            "bloom",
            "glow",
            "lens flare",
        ],
    ),
    ("Sharpening", &["sharpen*", "cas", "rcas"]),
    (
        "Anti-aliasing",
        &[
            "anti-aliasing",
            "aa",
            "fxaa",
            "lxaa",
            "smaa",
            "psmaa",
            "assmaa",
            "taa",
            "tfaa",
        ],
    ),
    (
        "Depth of field",
        &["depth of field", "dof", "adof", "auto-focus"],
    ),
    ("Dithering", &["dither*", "undither", "banding"]),
    (
        "CRT and retro",
        &[
            "crt",
            "retro",
            "retroarch",
            "ntsc",
            "scanline*",
            "phosphor",
            "game boy",
            "90s-style",
        ],
    ),
    (
        "Film and style",
        &[
            "film",
            "grain",
            "cinematic",
            "comic",
            "halftone",
            "sketch",
            "stylized",
            "artistic",
        ],
    ),
    ("3D and VR", &["vr", "vr-friendly", "stereo*", "sbs"]),
    (
        "Screenshots",
        &["screenshot*", "photography", "photomode", "capture"],
    ),
    ("Accessibility", &["accessibility", "crosshair"]),
    (
        "For developers",
        &[
            "debugging",
            "development",
            "developers",
            "datasets",
            "disk",
            "preprocessor",
            "python",
        ],
    ),
];

pub fn of(texts: &[&str]) -> Vec<&'static str> {
    let text = texts.join(" ").to_lowercase();
    let is_word = |c: char| c.is_alphanumeric();
    let has = |word: &&str| {
        let (word, goes_on) = match word.strip_suffix('*') {
            Some(word) => (word, true),
            None => (*word, false),
        };
        text.match_indices(word).any(|(at, _)| {
            let is_start = !text[..at].ends_with(is_word);
            is_start && (goes_on || !text[at + word.len()..].starts_with(is_word))
        })
    };
    let all = TAGS.iter().filter(|(_, words)| words.iter().any(has));
    all.map(|(name, _)| *name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rhi::Data;
    use crate::sources::addons::Addons;
    use crate::sources::packs::Packs;

    #[test]
    fn words_are_whole_unless_they_may_go_on() {
        let is = |text: &str, tags: &[&str]| assert_eq!(of(&[text]), tags, "{text}");
        is("Iterative scanlines and AO", &["Lighting", "CRT and retro"]);
        is("Chaos, broadcast", &[]);
        is("MXAO, ADOF, lightroom", &["Lighting", "Depth of field"]);
        is("Undither, sharpening", &["Sharpening", "Dithering"]);
    }

    #[test]
    fn nearly_all_of_the_lists_are_told_apart() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = Data::load(dir.path()).manifest;
        let packs = Packs::load(dir.path()).all(&manifest).into_iter();
        let addons = Addons::load(dir.path()).all(&manifest).into_iter();
        let packs = packs.map(|one| (one.name, one.about));
        let all: Vec<_> = packs
            .chain(addons.map(|one| (one.name, one.about)))
            .collect();
        let bare = all
            .iter()
            .filter(|(name, about)| of(&[name, about]).is_empty());
        let bare: Vec<_> = bare.map(|(name, _)| name).collect();
        assert!(
            bare.len() * 4 < all.len(),
            "{} of {}: {bare:#?}",
            bare.len(),
            all.len()
        );
    }
}
