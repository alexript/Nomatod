use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::artifacts::Loadout;
use crate::content::Id;
use crate::controls::ControlSettings;
use crate::settings::Preferences;

pub const SAVE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveData {
    pub schema_version: u32,
    pub completed_levels: BTreeSet<Id>,
    pub unlocked_levels: BTreeSet<Id>,
    pub artifacts: BTreeSet<Id>,
    pub loadouts: Vec<Loadout>,
    #[serde(default)]
    pub active_operator: Option<Id>,
    pub language: String,
    pub controls: ControlSettings,
    #[serde(default)]
    pub preferences: Preferences,
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            schema_version: SAVE_SCHEMA_VERSION,
            completed_levels: BTreeSet::new(),
            unlocked_levels: BTreeSet::new(),
            artifacts: BTreeSet::new(),
            loadouts: Vec::new(),
            active_operator: None,
            language: "en".to_owned(),
            controls: ControlSettings::default(),
            preferences: Preferences::default(),
        }
    }
}

impl SaveData {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != SAVE_SCHEMA_VERSION {
            return Err(format!(
                "unsupported save schema {}; expected {}",
                self.schema_version, SAVE_SCHEMA_VERSION
            ));
        }
        if self.language.is_empty() {
            return Err("language cannot be empty".to_owned());
        }
        if self.loadouts.len() > 6 {
            return Err("save cannot contain more than six loadouts".to_owned());
        }
        let mut operators = BTreeSet::new();
        for loadout in &self.loadouts {
            if !operators.insert(&loadout.operator_id) {
                return Err(format!("duplicate loadout for `{}`", loadout.operator_id.0));
            }
        }
        self.controls
            .validate()
            .map_err(|errors| format!("invalid controls: {errors:?}"))?;
        self.preferences.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadReport {
    pub data: SaveData,
    pub warning: Option<String>,
}

#[derive(Debug)]
pub enum SaveError {
    Io {
        path: PathBuf,
        source: io::Error,
    },
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    Validation {
        path: PathBuf,
        message: String,
    },
    NoValidSave {
        primary: String,
        backup: String,
    },
}

impl fmt::Display for SaveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(formatter, "save I/O failed at {}: {source}", path.display())
            }
            Self::Json { path, source } => write!(
                formatter,
                "invalid save JSON at {}: {source}",
                path.display()
            ),
            Self::Validation { path, message } => {
                write!(formatter, "invalid save at {}: {message}", path.display())
            }
            Self::NoValidSave { primary, backup } => write!(
                formatter,
                "save recovery failed; primary: {primary}; backup: {backup}"
            ),
        }
    }
}

impl Error for SaveError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Json { source, .. } => Some(source),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SaveStore {
    root: PathBuf,
}

impl SaveStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn platform_default() -> io::Result<Self> {
        Ok(Self::new(platform_data_root()?))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn save_path(&self) -> PathBuf {
        self.root.join("save.json")
    }

    pub fn backup_path(&self) -> PathBuf {
        self.root.join("save.backup.json")
    }

    pub fn save(&self, data: &SaveData) -> Result<(), SaveError> {
        data.validate().map_err(|message| SaveError::Validation {
            path: self.save_path(),
            message,
        })?;
        fs::create_dir_all(&self.root).map_err(|source| SaveError::Io {
            path: self.root.clone(),
            source,
        })?;
        let bytes = serde_json::to_vec_pretty(data).map_err(|source| SaveError::Json {
            path: self.save_path(),
            source,
        })?;
        let temporary = self.root.join("save.tmp");
        let mut file = File::create(&temporary).map_err(|source| SaveError::Io {
            path: temporary.clone(),
            source,
        })?;
        file.write_all(&bytes).map_err(|source| SaveError::Io {
            path: temporary.clone(),
            source,
        })?;
        file.sync_all().map_err(|source| SaveError::Io {
            path: temporary.clone(),
            source,
        })?;
        atomic_replace(&temporary, &self.save_path()).map_err(|source| SaveError::Io {
            path: self.save_path(),
            source,
        })?;
        fs::copy(self.save_path(), self.backup_path()).map_err(|source| SaveError::Io {
            path: self.backup_path(),
            source,
        })?;
        Ok(())
    }

    pub fn load(&self) -> Result<LoadReport, SaveError> {
        let primary_path = self.save_path();
        let backup_path = self.backup_path();
        match read_save(&primary_path) {
            Ok(data) => Ok(LoadReport {
                data,
                warning: None,
            }),
            Err(primary) => match read_save(&backup_path) {
                Ok(data) => Ok(LoadReport {
                    data,
                    warning: Some(format!(
                        "Primary save is unavailable ({primary}); recovered the last valid backup."
                    )),
                }),
                Err(backup) => {
                    if is_missing(&primary) && is_missing(&backup) {
                        Ok(LoadReport {
                            data: SaveData::default(),
                            warning: None,
                        })
                    } else {
                        Err(SaveError::NoValidSave {
                            primary: primary.to_string(),
                            backup: backup.to_string(),
                        })
                    }
                }
            },
        }
    }
}

fn read_save(path: &Path) -> Result<SaveData, SaveError> {
    let bytes = fs::read(path).map_err(|source| SaveError::Io {
        path: path.to_owned(),
        source,
    })?;
    let data: SaveData = serde_json::from_slice(&bytes).map_err(|source| SaveError::Json {
        path: path.to_owned(),
        source,
    })?;
    data.validate().map_err(|message| SaveError::Validation {
        path: path.to_owned(),
        message,
    })?;
    Ok(data)
}

fn is_missing(error: &SaveError) -> bool {
    matches!(error, SaveError::Io { source, .. } if source.kind() == io::ErrorKind::NotFound)
}

pub fn platform_data_root() -> io::Result<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| {
        std::env::var_os("USERPROFILE")
            .map(|home| PathBuf::from(home).join("AppData").join("Roaming"))
    });
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME").map(|home| {
        PathBuf::from(home)
            .join("Library")
            .join("Application Support")
    });
    #[cfg(all(unix, not(target_os = "macos")))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share"))
        });
    base.map(|base| base.join("Nomatod")).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "platform data directory environment variable is unavailable",
        )
    })
}

#[cfg(not(windows))]
fn atomic_replace(temporary: &Path, destination: &Path) -> io::Result<()> {
    fs::rename(temporary, destination)
}

#[cfg(windows)]
fn atomic_replace(temporary: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    unsafe extern "system" {
        fn MoveFileExW(existing: *const u16, destination: *const u16, flags: u32) -> i32;
    }
    const REPLACE_EXISTING_AND_WRITE_THROUGH: u32 = 1 | 8;
    let existing: Vec<u16> = temporary.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let result = unsafe {
        MoveFileExW(
            existing.as_ptr(),
            destination.as_ptr(),
            REPLACE_EXISTING_AND_WRITE_THROUGH,
        )
    };
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::artifacts::ArtifactSlot;

    use super::*;

    fn data() -> SaveData {
        let mut data = SaveData::default();
        data.unlocked_levels.insert(Id("level.one".to_owned()));
        data.completed_levels.insert(Id("level.one".to_owned()));
        data.artifacts.insert(Id("artifact.test".to_owned()));
        let mut loadout = Loadout::new(Id("operator.arden".to_owned()));
        loadout
            .slots
            .insert(ArtifactSlot::Weapon, Id("artifact.test".to_owned()));
        data.loadouts.push(loadout);
        data
    }

    #[test]
    fn save_round_trip_and_corrupt_primary_recovery_preserve_valid_state() {
        let root = PathBuf::from("target/verification/save-unit");
        let _ = fs::remove_dir_all(&root);
        let store = SaveStore::new(&root);
        store.save(&data()).unwrap();
        let reopened = SaveStore::new(&root).load().unwrap();
        assert_eq!(reopened.data, data());
        assert!(reopened.warning.is_none());
        fs::write(store.save_path(), b"not json").unwrap();
        let recovered = store.load().unwrap();
        assert_eq!(recovered.data, data());
        assert!(recovered.warning.unwrap().contains("recovered"));
        assert!(!root.join("save.tmp").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unsupported_schema_is_reported_without_replacing_backup() {
        let root = PathBuf::from("target/verification/save-schema-unit");
        let _ = fs::remove_dir_all(&root);
        let store = SaveStore::new(&root);
        store.save(&data()).unwrap();
        let mut invalid = data();
        invalid.schema_version = 99;
        assert!(store.save(&invalid).is_err());
        assert_eq!(store.load().unwrap().data, data());
        fs::remove_dir_all(root).unwrap();
    }
}
