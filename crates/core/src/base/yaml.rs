//! The YAML settings of launchers, changed in place.

use super::error::{Error, Result};
use super::files;
use std::path::Path;
use yaml_rust2::yaml::Hash;
use yaml_rust2::{Yaml, YamlEmitter, YamlLoader};

pub fn read(path: &Path) -> Result<Hash> {
    let failed = |what: String| Error::format(format!("{}: {what}", path.display()));
    let mut read = YamlLoader::load_from_str(&files::read_text(path)?)
        .map_err(|e| failed(e.to_string()))?
        .into_iter();
    match read.next() {
        Some(Yaml::Hash(all)) if read.next().is_none() => Ok(all),
        None => Ok(Hash::new()),
        _ => Err(failed(
            "the file format does not match the format used by its launcher".into(),
        )),
    }
}

/// The file as it was is kept beside it.
pub fn write(path: &Path, all: Hash) -> Result<()> {
    let mut text = String::new();
    YamlEmitter::new(&mut text)
        .dump(&Yaml::Hash(all))
        .map_err(|e| Error::format(format!("{}: {e}", path.display())))?;
    let before = files::read(path)?;
    files::write(&path.with_extension("yml.parasol-backup"), &before)?;
    files::write(path, format!("{text}\n").as_bytes())
}

pub fn key(name: &str) -> Yaml {
    Yaml::String(name.into())
}

pub fn written(value: &Yaml) -> Option<String> {
    match value {
        Yaml::String(text) | Yaml::Real(text) => Some(text.clone()),
        Yaml::Integer(number) => Some(number.to_string()),
        Yaml::Boolean(is) => Some(is.to_string()),
        Yaml::Null => Some(String::new()),
        _ => None,
    }
}

pub fn pairs(list: Option<&Yaml>) -> Option<Vec<(String, String)>> {
    let list = list?.as_hash()?.iter();
    let pair = |(name, value): (&Yaml, &Yaml)| Some((written(name)?, written(value)?));
    Some(list.filter_map(pair).collect())
}

pub fn list(pairs: impl IntoIterator<Item = (String, String)>) -> Yaml {
    let pairs = pairs.into_iter();
    Yaml::Hash(
        pairs
            .map(|(name, value)| (Yaml::String(name), Yaml::String(value)))
            .collect(),
    )
}
