use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::{Artifact, ArtifactEffect, Compatibility, Id, Weapon};

pub const OPERATOR_IDS: [&str; 6] = [
    "operator.arden",
    "operator.mira",
    "operator.tessa",
    "operator.jae",
    "operator.ivo",
    "operator.rin",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArtifactCatalog {
    pub schema_version: u32,
    pub weapons: Vec<Weapon>,
    pub artifacts: Vec<Artifact>,
    pub compatibility: Vec<Compatibility>,
    pub level_rewards: BTreeMap<u32, Vec<Id>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogError {
    pub errors: Vec<String>,
}

impl fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.errors.join("\n"))
    }
}

impl Error for CatalogError {}

impl ArtifactCatalog {
    pub fn from_json(input: &str) -> Result<Self, CatalogError> {
        let catalog: Self = serde_json::from_str(input).map_err(|error| CatalogError {
            errors: vec![format!("artifact catalog JSON: {error}")],
        })?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn load_embedded() -> Result<Self, CatalogError> {
        Self::from_json(include_str!("../../content/artifacts.json"))
    }

    pub fn validate(&self) -> Result<(), CatalogError> {
        let mut errors = Vec::new();
        if self.schema_version != 1 {
            errors.push(format!(
                "unsupported catalog schema {}",
                self.schema_version
            ));
        }
        let weapons = unique_ids(
            self.weapons.iter().map(|weapon| &weapon.id),
            "weapon",
            &mut errors,
        );
        let artifacts = unique_ids(
            self.artifacts.iter().map(|artifact| &artifact.id),
            "artifact",
            &mut errors,
        );
        for artifact in &self.artifacts {
            if !(1..=5).contains(&artifact.quality) {
                errors.push(format!("{}: invalid quality", artifact.id.0));
            }
            if let ArtifactEffect::Weapon { weapon_id } = &artifact.effect {
                if !weapons.contains(weapon_id) {
                    errors.push(format!("{}: unknown weapon {}", artifact.id.0, weapon_id.0));
                }
            }
        }
        let mut pairs = BTreeSet::new();
        for entry in &self.compatibility {
            if !OPERATOR_IDS.contains(&entry.operator_id.0.as_str()) {
                errors.push(format!("unknown operator {}", entry.operator_id.0));
            }
            if !artifacts.contains(&entry.artifact_id) {
                errors.push(format!("unknown artifact {}", entry.artifact_id.0));
            }
            if !entry.efficiency.is_finite() || entry.efficiency <= 0.0 {
                errors.push(format!("{}: invalid efficiency", entry.artifact_id.0));
            }
            if !pairs.insert((&entry.operator_id, &entry.artifact_id)) {
                errors.push(format!("duplicate compatibility {}", entry.artifact_id.0));
            }
        }
        for level in 1..=5 {
            let Some(rewards) = self.level_rewards.get(&level) else {
                errors.push(format!("missing level {level} rewards"));
                continue;
            };
            if rewards.is_empty() {
                errors.push(format!("level {level} has no rewards"));
            }
            for id in rewards {
                let Some(artifact) = self.artifacts.iter().find(|artifact| artifact.id == *id)
                else {
                    errors.push(format!("level {level}: unknown reward {}", id.0));
                    continue;
                };
                if artifact.quality > level as u8 {
                    errors.push(format!(
                        "level {level}: reward {} exceeds quality budget",
                        id.0
                    ));
                }
            }
        }
        for operator in OPERATOR_IDS {
            if self.available_for_operator(operator, 5).len() < 3 {
                errors.push(format!(
                    "{operator}: fewer than three compatible level-5 options"
                ));
            }
        }
        let budgets: Vec<f32> = (1..=5).map(|level| self.power_budget(level)).collect();
        if budgets.windows(2).any(|pair| pair[1] <= pair[0]) {
            errors.push("artifact power budget does not grow by level".to_owned());
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(CatalogError { errors })
        }
    }

    pub fn available_for_operator(&self, operator: &str, level: u32) -> Vec<(&Artifact, f32)> {
        let available: BTreeSet<&Id> = self
            .level_rewards
            .iter()
            .filter(|(reward_level, _)| **reward_level <= level)
            .flat_map(|(_, rewards)| rewards.iter())
            .collect();
        self.compatibility
            .iter()
            .filter(|entry| {
                entry.operator_id.0 == operator && available.contains(&entry.artifact_id)
            })
            .filter_map(|entry| {
                self.artifacts
                    .iter()
                    .find(|artifact| artifact.id == entry.artifact_id)
                    .map(|artifact| (artifact, entry.efficiency))
            })
            .collect()
    }

    pub fn power_budget(&self, through_level: u32) -> f32 {
        self.level_rewards
            .iter()
            .filter(|(level, _)| **level <= through_level)
            .flat_map(|(_, rewards)| rewards.iter())
            .filter_map(|id| self.artifacts.iter().find(|artifact| artifact.id == *id))
            .map(|artifact| 1.0 + f32::from(artifact.quality.saturating_sub(1)) * 0.1)
            .sum()
    }
}

fn unique_ids<'a>(
    ids: impl IntoIterator<Item = &'a Id>,
    kind: &str,
    errors: &mut Vec<String>,
) -> BTreeSet<&'a Id> {
    let mut indexed = BTreeSet::new();
    for id in ids {
        if !indexed.insert(id) {
            errors.push(format!("duplicate {kind} id {}", id.0));
        }
    }
    indexed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalog_has_campaign_rewards_options_and_growing_budget() {
        let catalog = ArtifactCatalog::load_embedded().unwrap();
        assert_eq!(catalog.weapons.len(), 12);
        assert_eq!(catalog.artifacts.len(), 24);
        assert_eq!(catalog.level_rewards.len(), 5);
        for operator in OPERATOR_IDS {
            assert!(catalog.available_for_operator(operator, 5).len() >= 3);
        }
        assert!(catalog.power_budget(5) > catalog.power_budget(4));
    }

    #[test]
    fn early_levels_do_not_unlock_later_alternatives() {
        let catalog = ArtifactCatalog::load_embedded().unwrap();
        assert_eq!(catalog.available_for_operator("operator.arden", 1).len(), 1);
        assert!(catalog.available_for_operator("operator.arden", 5).len() >= 4);
    }
}
