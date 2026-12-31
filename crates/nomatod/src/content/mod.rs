mod artifact_catalog;
pub mod audio_resources;
mod common;
mod enemies;
mod equipment;
mod levels;
mod loader;
mod localization;
mod music;
mod operators;
mod resources;
mod validation;

pub use artifact_catalog::*;
pub use common::*;
pub use enemies::*;
pub use equipment::*;
pub use levels::*;
pub use loader::ContentLoadError;
pub use localization::*;
pub use music::*;
pub use operators::*;
pub use resources::*;
pub use validation::{ContentError, ValidationErrors};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentBundle {
    pub schema_version: u32,
    pub operators: Vec<Operator>,
    pub weapons: Vec<Weapon>,
    pub artifacts: Vec<Artifact>,
    pub compatibility: Vec<Compatibility>,
    pub enemies: Vec<Enemy>,
    pub levels: Vec<Level>,
    pub localizations: Vec<Localization>,
    pub music: Vec<MusicScore>,
}

impl ContentBundle {
    pub fn from_json_str(input: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(input)
    }
}
