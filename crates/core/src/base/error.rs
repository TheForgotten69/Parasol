use std::fmt;
use std::path::{Path, PathBuf};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    File {
        path: PathBuf,
        source: std::io::Error,
    },
    Network(String),
    /// The server has nothing at this address.
    Missing(String),
    /// A download, archive or data file is not what was expected.
    Format(String),
    /// Nothing was changed, and the text says what to do first.
    Refused(String),
    /// Nothing was changed: Steam is open, and would write its own settings over new ones.
    SteamOpen,
    /// Files that Parasol did not write are in the way; installing again with `replace` backs them up.
    Occupied(Vec<PathBuf>),
}

impl Error {
    pub fn file(path: &Path, source: std::io::Error) -> Self {
        Self::File {
            path: path.to_path_buf(),
            source,
        }
    }

    pub fn format(text: impl Into<String>) -> Self {
        Self::Format(text.into())
    }

    pub fn refused(text: impl Into<String>) -> Self {
        Self::Refused(text.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Network(text) | Self::Format(text) | Self::Refused(text) => f.write_str(text),
            Self::SteamOpen => f.write_str(
                "Steam must be closed first. Parasol can close Steam, set the launch options and \
                 reopen Steam.",
            ),
            Self::Missing(url) => write!(f, "Nothing is available at {url} anymore"),
            Self::Occupied(files) => {
                f.write_str(
                    "These files were not installed by Parasol and are blocking the \
                             change: ",
                )?;
                for (nth, file) in files.iter().enumerate() {
                    let gap = if nth == 0 { "" } else { ", " };
                    write!(f, "{gap}{}", file.display())?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::File { source, .. } => Some(source),
            _ => None,
        }
    }
}
