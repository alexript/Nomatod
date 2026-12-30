use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::content::{Id, Level, ResourceSource};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampaignManifest {
    pub schema_version: u32,
    pub levels: Vec<CampaignLevelEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampaignLevelEntry {
    pub id: Id,
    pub order: u32,
    pub path: String,
    pub budget: CampaignBudget,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampaignBudget {
    pub normal_health: f32,
    pub boss_health: Option<f32>,
    pub normal_attack: f32,
    pub boss_attack: Option<f32>,
    pub artifact_quality: u32,
}

impl CampaignBudget {
    pub fn expanding(order: u32) -> Option<Self> {
        if order == 0 {
            return None;
        }
        let boss = (order % 2 == 0).then_some(order / 2);
        Some(Self {
            normal_health: 60.0 + (order - 1) as f32 * 22.5,
            boss_health: boss.map(|stage| 180.0 + (stage - 1) as f32 * 140.0),
            normal_attack: 12.0 + (order - 1) as f32 * 3.0,
            boss_attack: boss.map(|stage| 24.0 + (stage - 1) as f32 * 4.0),
            artifact_quality: order,
        })
    }

    fn validate(self, path: &str) -> Result<(), CampaignManifestError> {
        for (name, value) in [
            ("normal_health", self.normal_health),
            ("normal_attack", self.normal_attack),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(CampaignManifestError(format!(
                    "{path}.{name} must be finite and positive"
                )));
            }
        }
        for (name, value) in [
            ("boss_health", self.boss_health),
            ("boss_attack", self.boss_attack),
        ] {
            if value.is_some_and(|value| !value.is_finite() || value <= 0.0) {
                return Err(CampaignManifestError(format!(
                    "{path}.{name} must be positive when present"
                )));
            }
        }
        if self.artifact_quality == 0 {
            return Err(CampaignManifestError(format!(
                "{path}.artifact_quality must be positive"
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CampaignManifestError(pub String);

impl fmt::Display for CampaignManifestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for CampaignManifestError {}

impl CampaignManifest {
    pub fn from_json(input: &str) -> Result<Self, CampaignManifestError> {
        let manifest: Self = serde_json::from_str(input)
            .map_err(|error| CampaignManifestError(format!("campaign manifest JSON: {error}")))?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn embedded() -> Self {
        Self::from_json(include_str!("../content/campaign_manifest.json"))
            .expect("embedded campaign manifest must be valid")
    }

    pub fn register(&mut self, entry: CampaignLevelEntry) -> Result<(), CampaignManifestError> {
        let mut candidate = self.clone();
        candidate.levels.push(entry);
        candidate.levels.sort_by_key(|entry| entry.order);
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub fn budget_for_level(&self, order: u32) -> Option<CampaignBudget> {
        self.levels
            .iter()
            .find(|entry| entry.order == order)
            .map(|entry| entry.budget)
            .or_else(|| CampaignBudget::expanding(order))
    }

    pub fn load_levels<S: ResourceSource>(
        &self,
        source: &S,
    ) -> Result<Vec<Level>, CampaignManifestError> {
        self.levels
            .iter()
            .map(|entry| {
                let data = source
                    .read(&entry.path)
                    .map_err(|error| CampaignManifestError(error.to_string()))?;
                let level: Level = serde_json::from_slice(&data)
                    .map_err(|error| CampaignManifestError(format!("{}: {error}", entry.path)))?;
                if level.id != entry.id || level.order != entry.order {
                    return Err(CampaignManifestError(format!(
                        "{}: registered id/order does not match {}:{}",
                        entry.path, level.id.0, level.order
                    )));
                }
                entry
                    .budget
                    .validate(&format!("levels[{}].budget", entry.order))?;
                Ok(level)
            })
            .collect()
    }

    pub fn validate(&self) -> Result<(), CampaignManifestError> {
        if self.schema_version != 1 {
            return Err(CampaignManifestError(format!(
                "unsupported campaign manifest schema {}",
                self.schema_version
            )));
        }
        if self.levels.is_empty() {
            return Err(CampaignManifestError(
                "campaign manifest needs at least one level".to_owned(),
            ));
        }
        let mut ids = BTreeSet::new();
        let mut paths = BTreeSet::new();
        let mut previous: Option<CampaignBudget> = None;
        for (index, entry) in self.levels.iter().enumerate() {
            if entry.order as usize != index + 1 {
                return Err(CampaignManifestError(format!(
                    "levels[{index}].order must be {}",
                    index + 1
                )));
            }
            if entry.id.0.is_empty() || !ids.insert(&entry.id) {
                return Err(CampaignManifestError(format!(
                    "levels[{index}].id is empty or duplicated"
                )));
            }
            if !valid_path(&entry.path) || !paths.insert(&entry.path) {
                return Err(CampaignManifestError(format!(
                    "levels[{index}].path is invalid or duplicated"
                )));
            }
            entry.budget.validate(&format!("levels[{index}].budget"))?;
            if let Some(previous) = previous {
                if entry.budget.normal_health <= previous.normal_health
                    || entry.budget.normal_attack <= previous.normal_attack
                    || entry.budget.artifact_quality <= previous.artifact_quality
                {
                    return Err(CampaignManifestError(format!(
                        "levels[{index}].budget does not grow"
                    )));
                }
            }
            previous = Some(entry.budget);
        }
        Ok(())
    }
}

fn valid_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains(':')
        && path
            .split('/')
            .all(|component| !component.is_empty() && component != "." && component != "..")
        && ![
            ".png", ".jpg", ".jpeg", ".bmp", ".gif", ".wav", ".mp3", ".ogg",
        ]
        .iter()
        .any(|extension| path.ends_with(extension))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_manifest_and_expanding_budget_are_monotonic() {
        let manifest = CampaignManifest::embedded();
        manifest.validate().unwrap();
        assert_eq!(manifest.levels.len(), 5);
        assert_eq!(
            manifest.budget_for_level(4).unwrap().boss_health,
            Some(320.0)
        );
        for order in 6..=30 {
            let current = manifest.budget_for_level(order).unwrap();
            let previous = manifest.budget_for_level(order - 1).unwrap();
            assert!(current.normal_health > previous.normal_health);
            assert!(current.normal_attack > previous.normal_attack);
            assert!(current.artifact_quality > previous.artifact_quality);
        }
        assert_eq!(CampaignBudget::expanding(0), None);
    }

    #[test]
    fn duplicate_registration_is_rejected_without_changing_manifest() {
        let mut manifest = CampaignManifest::embedded();
        let before = manifest.clone();
        let duplicate = manifest.levels[0].clone();
        assert!(manifest.register(duplicate).is_err());
        assert_eq!(manifest, before);
    }
}
