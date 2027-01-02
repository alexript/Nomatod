use serde::{Deserialize, Serialize};

use std::collections::BTreeSet;

use super::{
    ArtifactCatalog, CatalogError, DamageType, Id, OPERATOR_IDS, TextKey, VectorAppearance,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperatorCatalog {
    pub schema_version: u32,
    pub operators: Vec<Operator>,
}

impl OperatorCatalog {
    pub fn from_json(input: &str) -> Result<Self, CatalogError> {
        let catalog: Self = serde_json::from_str(input).map_err(|error| CatalogError {
            errors: vec![format!("operator catalog JSON: {error}")],
        })?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn load_embedded() -> Result<Self, CatalogError> {
        Self::from_json(include_str!("../../content/operators.json"))
    }

    pub fn validate(&self) -> Result<(), CatalogError> {
        let mut errors = Vec::new();
        if self.schema_version != 1 {
            errors.push(format!(
                "unsupported operator catalog schema {}",
                self.schema_version
            ));
        }
        if self.operators.len() != OPERATOR_IDS.len() {
            errors.push(format!(
                "expected {} operators, got {}",
                OPERATOR_IDS.len(),
                self.operators.len()
            ));
        }
        let mut ids = BTreeSet::new();
        let mut roles = BTreeSet::new();
        for (index, operator) in self.operators.iter().enumerate() {
            let path = format!("operators[{index}]");
            if !ids.insert(&operator.id) {
                errors.push(format!("{path}.id: duplicate id {}", operator.id.0));
            }
            if !OPERATOR_IDS.contains(&operator.id.0.as_str()) {
                errors.push(format!("{path}.id: unknown operator {}", operator.id.0));
            }
            if !roles.insert(operator.role) {
                errors.push(format!("{path}.role: duplicate operator role"));
            }
            if !(18..=24).contains(&operator.age) {
                errors.push(format!("{path}.age: expected a value from 18 to 24"));
            }
            for (name, value) in [
                ("run_speed", operator.movement.run_speed),
                ("ground_acceleration", operator.movement.ground_acceleration),
                ("jump_speed", operator.movement.jump_speed),
            ] {
                if !value.is_finite() || value <= 0.0 {
                    errors.push(format!("{path}.movement.{name}: expected a positive value"));
                }
            }
            if !operator.movement.air_control.is_finite()
                || !(0.0..=1.0).contains(&operator.movement.air_control)
            {
                errors.push(format!(
                    "{path}.movement.air_control: expected a value from 0 to 1"
                ));
            }
        }
        for id in OPERATOR_IDS {
            if !self.operators.iter().any(|operator| operator.id.0 == id) {
                errors.push(format!("missing operator {id}"));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(CatalogError { errors })
        }
    }

    pub fn validate_artifact_references(
        &self,
        artifacts: &ArtifactCatalog,
    ) -> Result<(), CatalogError> {
        let known: BTreeSet<&Id> = artifacts
            .artifacts
            .iter()
            .map(|artifact| &artifact.id)
            .collect();
        let mut errors = Vec::new();
        for (operator_index, operator) in self.operators.iter().enumerate() {
            for (artifact_index, id) in operator.starting_artifacts.iter().enumerate() {
                if !known.contains(id) {
                    errors.push(format!(
                        "operators[{operator_index}].starting_artifacts[{artifact_index}]: unknown artifact {}",
                        id.0
                    ));
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(CatalogError { errors })
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operator {
    pub id: Id,
    pub name: TextKey,
    pub description: TextKey,
    pub age: u8,
    pub role: OperatorRole,
    pub quotes: Vec<TextKey>,
    pub movement: MovementProfile,
    pub damage_specialization: DamageType,
    pub starting_artifacts: Vec<Id>,
    pub appearance: VectorAppearance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperatorRole {
    Marksman,
    Mage,
    Bombardier,
    Fighter,
    Roboticist,
    General,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementProfile {
    pub run_speed: f32,
    pub ground_acceleration: f32,
    pub air_control: f32,
    pub jump_speed: f32,
    pub gait: GaitStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GaitStyle {
    Precise,
    Graceful,
    Heavy,
    Aggressive,
    Mechanical,
    Balanced,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_operator_catalog_is_strict_and_references_real_artifacts() {
        let catalog = OperatorCatalog::load_embedded().unwrap();
        let artifacts = ArtifactCatalog::load_embedded().unwrap();
        catalog.validate_artifact_references(&artifacts).unwrap();
        assert_eq!(catalog.schema_version, 1);
        assert_eq!(catalog.operators.len(), 6);
        assert_eq!(catalog.operators[0].id.0, "operator.arden");
        assert_eq!(catalog.operators[0].movement.run_speed, 8.8);
    }

    #[test]
    fn operator_catalog_rejects_semantic_errors_after_json_parsing() {
        let mut value = serde_json::to_value(OperatorCatalog::load_embedded().unwrap()).unwrap();
        value["operators"][0]["age"] = serde_json::Value::from(17);
        let error =
            OperatorCatalog::from_json(&serde_json::to_string(&value).unwrap()).unwrap_err();
        assert!(error.errors.iter().any(|error| error.contains("age")));
    }
}
