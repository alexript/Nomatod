use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{ContentBundle, ValidationErrors};

#[derive(Debug)]
pub enum ContentLoadError {
    Read {
        path: PathBuf,
        source: io::Error,
    },
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    Validation(ValidationErrors),
}

impl fmt::Display for ContentLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => {
                write!(formatter, "failed to read {}: {source}", path.display())
            }
            Self::Json { path, source } => {
                write!(formatter, "invalid JSON in {}: {source}", path.display())
            }
            Self::Validation(errors) => write!(formatter, "invalid content:\n{errors}"),
        }
    }
}

impl Error for ContentLoadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            Self::Json { source, .. } => Some(source),
            Self::Validation(errors) => Some(errors),
        }
    }
}

impl ContentBundle {
    pub fn load_json(path: impl AsRef<Path>) -> Result<Self, ContentLoadError> {
        let path = path.as_ref();
        let input = fs::read_to_string(path).map_err(|source| ContentLoadError::Read {
            path: path.to_owned(),
            source,
        })?;
        let bundle = Self::from_json_str(&input).map_err(|source| ContentLoadError::Json {
            path: path.to_owned(),
            source,
        })?;
        bundle.validate().map_err(ContentLoadError::Validation)?;
        Ok(bundle)
    }
}
