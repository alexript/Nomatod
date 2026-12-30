use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::combat::{DamagePacket, DamageSource};
use crate::content::{
    ArtifactEffect, ContentBundle, DamageType, Id, ModifierOperation, Operator, Stat, StatModifier,
    Weapon,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactSlot {
    Weapon,
    Offense,
    Defense,
    Mobility,
    Utility,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArtifactDefinition {
    pub id: Id,
    pub quality: u8,
    pub power: f32,
    pub damage_type: Option<DamageType>,
    pub slot: ArtifactSlot,
    pub effect: ArtifactEffect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompatibilityFeedback {
    Specialized,
    Optimal,
    Compatible,
    LowEfficiency,
    Incompatible,
    NoEffect,
}

impl CompatibilityFeedback {
    pub const fn localization_key(self) -> &'static str {
        match self {
            Self::Specialized => "artifact.feedback.specialized",
            Self::Optimal => "artifact.feedback.optimal",
            Self::Compatible => "artifact.feedback.compatible",
            Self::LowEfficiency => "artifact.feedback.low_efficiency",
            Self::Incompatible => "artifact.feedback.incompatible",
            Self::NoEffect => "artifact.feedback.no_effect",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArtifactEvaluation {
    pub efficiency: f32,
    pub effective_power: f32,
    pub feedback: CompatibilityFeedback,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArtifactError {
    UnknownOperator(Id),
    UnknownArtifact(Id),
    UnknownWeapon(Id),
    WrongArtifactKind(Id),
    Incompatible(CompatibilityFeedback),
}

impl fmt::Display for ArtifactError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownOperator(id) => write!(formatter, "unknown operator `{}`", id.0),
            Self::UnknownArtifact(id) => write!(formatter, "unknown artifact `{}`", id.0),
            Self::UnknownWeapon(id) => write!(formatter, "unknown weapon `{}`", id.0),
            Self::WrongArtifactKind(id) => {
                write!(
                    formatter,
                    "artifact `{}` has the wrong kind for this operation",
                    id.0
                )
            }
            Self::Incompatible(feedback) => write!(
                formatter,
                "artifact cannot be equipped: {} ({})",
                feedback.localization_key(),
                match feedback {
                    CompatibilityFeedback::Incompatible => "zero compatibility",
                    CompatibilityFeedback::NoEffect => "no gameplay effect",
                    _ => "invalid state",
                }
            ),
        }
    }
}

impl Error for ArtifactError {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loadout {
    pub operator_id: Id,
    pub slots: BTreeMap<ArtifactSlot, Id>,
}

impl Loadout {
    pub fn new(operator_id: Id) -> Self {
        Self {
            operator_id,
            slots: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OperatorStats {
    pub maximum_health: f32,
    pub maximum_energy: f32,
    pub run_speed: f32,
    pub jump_speed: f32,
    pub damage_multiplier: f32,
    pub fire_rate_multiplier: f32,
    pub energy_recovery: f32,
    pub damage_resistance: f32,
}

#[derive(Debug, Clone)]
pub struct ArtifactRegistry {
    operators: BTreeMap<Id, Operator>,
    weapons: BTreeMap<Id, Weapon>,
    definitions: BTreeMap<Id, ArtifactDefinition>,
    compatibility: BTreeMap<(Id, Id), f32>,
}

impl ArtifactRegistry {
    pub fn from_content(content: &ContentBundle) -> Result<Self, ArtifactError> {
        let operators = content
            .operators
            .iter()
            .map(|operator| (operator.id.clone(), operator.clone()))
            .collect();
        let weapons: BTreeMap<Id, Weapon> = content
            .weapons
            .iter()
            .map(|weapon| (weapon.id.clone(), weapon.clone()))
            .collect();
        let mut definitions = BTreeMap::new();
        for artifact in &content.artifacts {
            let (slot, damage_type) = match &artifact.effect {
                ArtifactEffect::Weapon { weapon_id } => {
                    let weapon = weapons
                        .get(weapon_id)
                        .ok_or_else(|| ArtifactError::UnknownWeapon(weapon_id.clone()))?;
                    (ArtifactSlot::Weapon, Some(weapon.damage.kind))
                }
                ArtifactEffect::Upgrade { modifiers } => (upgrade_slot(modifiers), None),
            };
            definitions.insert(
                artifact.id.clone(),
                ArtifactDefinition {
                    id: artifact.id.clone(),
                    quality: artifact.quality,
                    power: quality_power(artifact.quality),
                    damage_type,
                    slot,
                    effect: artifact.effect.clone(),
                },
            );
        }
        let compatibility = content
            .compatibility
            .iter()
            .map(|entry| {
                (
                    (entry.operator_id.clone(), entry.artifact_id.clone()),
                    entry.efficiency,
                )
            })
            .collect();
        Ok(Self {
            operators,
            weapons,
            definitions,
            compatibility,
        })
    }

    pub fn definition(&self, id: &Id) -> Result<&ArtifactDefinition, ArtifactError> {
        self.definitions
            .get(id)
            .ok_or_else(|| ArtifactError::UnknownArtifact(id.clone()))
    }

    pub fn evaluate(
        &self,
        operator_id: &Id,
        artifact_id: &Id,
    ) -> Result<ArtifactEvaluation, ArtifactError> {
        let operator = self
            .operators
            .get(operator_id)
            .ok_or_else(|| ArtifactError::UnknownOperator(operator_id.clone()))?;
        let definition = self.definition(artifact_id)?;
        let base_efficiency = self
            .compatibility
            .get(&(operator_id.clone(), artifact_id.clone()))
            .copied()
            .unwrap_or(0.8);
        let specialized = definition.damage_type == Some(operator.damage_specialization);
        let efficiency = base_efficiency * if specialized { 1.1 } else { 1.0 };
        let no_effect = matches!(&definition.effect, ArtifactEffect::Upgrade { modifiers } if modifiers.is_empty());
        let feedback = if no_effect {
            CompatibilityFeedback::NoEffect
        } else if base_efficiency <= 0.0 {
            CompatibilityFeedback::Incompatible
        } else if specialized {
            CompatibilityFeedback::Specialized
        } else if base_efficiency >= 1.0 {
            CompatibilityFeedback::Optimal
        } else if base_efficiency < 0.75 {
            CompatibilityFeedback::LowEfficiency
        } else {
            CompatibilityFeedback::Compatible
        };
        Ok(ArtifactEvaluation {
            efficiency,
            effective_power: definition.power * efficiency,
            feedback,
        })
    }

    pub fn equip(
        &self,
        loadout: &mut Loadout,
        artifact_id: &Id,
    ) -> Result<ArtifactEvaluation, ArtifactError> {
        let evaluation = self.evaluate(&loadout.operator_id, artifact_id)?;
        if matches!(
            evaluation.feedback,
            CompatibilityFeedback::Incompatible | CompatibilityFeedback::NoEffect
        ) {
            return Err(ArtifactError::Incompatible(evaluation.feedback));
        }
        let definition = self.definition(artifact_id)?;
        loadout.slots.insert(definition.slot, artifact_id.clone());
        Ok(evaluation)
    }

    pub fn operator_stats(&self, loadout: &Loadout) -> Result<OperatorStats, ArtifactError> {
        let operator = self
            .operators
            .get(&loadout.operator_id)
            .ok_or_else(|| ArtifactError::UnknownOperator(loadout.operator_id.clone()))?;
        let mut stats = OperatorStats {
            maximum_health: 100.0,
            maximum_energy: 100.0,
            run_speed: operator.movement.run_speed,
            jump_speed: operator.movement.jump_speed,
            damage_multiplier: 1.0,
            fire_rate_multiplier: 1.0,
            energy_recovery: 1.0,
            damage_resistance: 0.0,
        };
        for (slot, artifact_id) in &loadout.slots {
            if *slot == ArtifactSlot::Weapon {
                continue;
            }
            let definition = self.definition(artifact_id)?;
            let ArtifactEffect::Upgrade { modifiers } = &definition.effect else {
                continue;
            };
            let scale = self
                .evaluate(&loadout.operator_id, artifact_id)?
                .effective_power;
            for modifier in modifiers {
                apply_modifier(&mut stats, modifier, scale);
            }
        }
        Ok(stats)
    }

    pub fn weapon_for_artifact(&self, artifact_id: &Id) -> Result<&Weapon, ArtifactError> {
        let definition = self.definition(artifact_id)?;
        let ArtifactEffect::Weapon { weapon_id } = &definition.effect else {
            return Err(ArtifactError::WrongArtifactKind(artifact_id.clone()));
        };
        self.weapons
            .get(weapon_id)
            .ok_or_else(|| ArtifactError::UnknownWeapon(weapon_id.clone()))
    }

    pub fn weapon_packet(
        &self,
        operator_id: &Id,
        artifact_id: &Id,
        source: DamageSource,
        shot_multiplier: f32,
    ) -> Result<DamagePacket, ArtifactError> {
        let definition = self.definition(artifact_id)?;
        let ArtifactEffect::Weapon { weapon_id } = &definition.effect else {
            return Err(ArtifactError::WrongArtifactKind(artifact_id.clone()));
        };
        let evaluation = self.evaluate(operator_id, artifact_id)?;
        let weapon_damage = self
            .weapons
            .get(weapon_id)
            .map(|weapon| weapon.damage)
            .ok_or_else(|| ArtifactError::UnknownWeapon(weapon_id.clone()))?;
        let mut packet = DamagePacket::new(source, weapon_damage.kind, weapon_damage.amount);
        packet.specialization_multiplier = evaluation.effective_power * shot_multiplier;
        Ok(packet)
    }
}

fn quality_power(quality: u8) -> f32 {
    1.0 + f32::from(quality.saturating_sub(1)) * 0.1
}

fn upgrade_slot(modifiers: &[StatModifier]) -> ArtifactSlot {
    if modifiers
        .iter()
        .any(|modifier| matches!(modifier.stat, Stat::Damage | Stat::FireRate))
    {
        ArtifactSlot::Offense
    } else if modifiers
        .iter()
        .any(|modifier| matches!(modifier.stat, Stat::MaximumHealth | Stat::DamageResistance))
    {
        ArtifactSlot::Defense
    } else if modifiers
        .iter()
        .any(|modifier| matches!(modifier.stat, Stat::RunSpeed | Stat::JumpSpeed))
    {
        ArtifactSlot::Mobility
    } else {
        ArtifactSlot::Utility
    }
}

fn apply_modifier(stats: &mut OperatorStats, modifier: &StatModifier, scale: f32) {
    let apply = |base: f32| match modifier.operation {
        ModifierOperation::Add => base + modifier.value * scale,
        ModifierOperation::Multiply => base * (1.0 + (modifier.value - 1.0) * scale),
    };
    match modifier.stat {
        Stat::MaximumHealth => stats.maximum_health = apply(stats.maximum_health),
        Stat::MaximumEnergy => stats.maximum_energy = apply(stats.maximum_energy),
        Stat::RunSpeed => stats.run_speed = apply(stats.run_speed),
        Stat::JumpSpeed => stats.jump_speed = apply(stats.jump_speed),
        Stat::Damage => stats.damage_multiplier = apply(stats.damage_multiplier),
        Stat::FireRate => stats.fire_rate_multiplier = apply(stats.fire_rate_multiplier),
        Stat::EnergyRecovery => stats.energy_recovery = apply(stats.energy_recovery),
        Stat::DamageResistance => stats.damage_resistance = apply(stats.damage_resistance),
    }
}

#[cfg(test)]
mod tests {
    use crate::combat::{DamageTarget, EntityId, Team, calculate_hit};
    use crate::content::{
        Artifact, Damage, FireMode, GaitStyle, MovementProfile, OperatorRole, Projectile,
        VectorAppearance,
    };

    use super::*;

    fn operator(id: &str, specialization: DamageType) -> Operator {
        Operator {
            id: Id(id.to_owned()),
            name: format!("{id}.name"),
            description: format!("{id}.description"),
            age: 22,
            role: OperatorRole::General,
            quotes: Vec::new(),
            movement: MovementProfile {
                run_speed: 8.0,
                ground_acceleration: 50.0,
                air_control: 0.6,
                jump_speed: 12.0,
                gait: GaitStyle::Balanced,
            },
            damage_specialization: specialization,
            starting_artifacts: Vec::new(),
            appearance: VectorAppearance { shapes: Vec::new() },
        }
    }

    fn weapon() -> Weapon {
        Weapon {
            id: Id("weapon.rifle".to_owned()),
            name: "weapon.rifle.name".to_owned(),
            description: "weapon.rifle.description".to_owned(),
            damage: Damage {
                amount: 50.0,
                kind: DamageType::Kinetic,
            },
            fire_mode: FireMode::Automatic,
            cooldown_ticks: 5,
            energy_per_shot: 1.0,
            projectile: Projectile {
                speed: 20.0,
                radius: 0.2,
                lifetime_ticks: 60,
                piercing: 0,
                appearance: VectorAppearance { shapes: Vec::new() },
            },
        }
    }

    fn artifact(id: &str, quality: u8, effect: ArtifactEffect) -> Artifact {
        Artifact {
            id: Id(id.to_owned()),
            name: format!("{id}.name"),
            description: format!("{id}.description"),
            quality,
            effect,
        }
    }

    fn modifier(stat: Stat, operation: ModifierOperation, value: f32) -> StatModifier {
        StatModifier {
            stat,
            operation,
            value,
        }
    }

    fn content() -> ContentBundle {
        ContentBundle {
            schema_version: 1,
            operators: vec![
                operator("operator.arden", DamageType::Kinetic),
                operator("operator.mira", DamageType::Arcane),
            ],
            weapons: vec![weapon()],
            artifacts: vec![
                artifact(
                    "artifact.rifle",
                    2,
                    ArtifactEffect::Weapon {
                        weapon_id: Id("weapon.rifle".to_owned()),
                    },
                ),
                artifact(
                    "artifact.damage",
                    3,
                    ArtifactEffect::Upgrade {
                        modifiers: vec![modifier(Stat::Damage, ModifierOperation::Multiply, 1.5)],
                    },
                ),
                artifact(
                    "artifact.fire",
                    1,
                    ArtifactEffect::Upgrade {
                        modifiers: vec![modifier(Stat::FireRate, ModifierOperation::Add, 0.2)],
                    },
                ),
                artifact(
                    "artifact.health",
                    1,
                    ArtifactEffect::Upgrade {
                        modifiers: vec![modifier(
                            Stat::MaximumHealth,
                            ModifierOperation::Add,
                            20.0,
                        )],
                    },
                ),
                artifact(
                    "artifact.empty",
                    1,
                    ArtifactEffect::Upgrade {
                        modifiers: Vec::new(),
                    },
                ),
            ],
            compatibility: vec![
                crate::content::Compatibility {
                    operator_id: Id("operator.arden".to_owned()),
                    artifact_id: Id("artifact.rifle".to_owned()),
                    efficiency: 1.2,
                },
                crate::content::Compatibility {
                    operator_id: Id("operator.mira".to_owned()),
                    artifact_id: Id("artifact.rifle".to_owned()),
                    efficiency: 0.8,
                },
                crate::content::Compatibility {
                    operator_id: Id("operator.arden".to_owned()),
                    artifact_id: Id("artifact.damage".to_owned()),
                    efficiency: 1.0,
                },
                crate::content::Compatibility {
                    operator_id: Id("operator.mira".to_owned()),
                    artifact_id: Id("artifact.damage".to_owned()),
                    efficiency: 0.0,
                },
                crate::content::Compatibility {
                    operator_id: Id("operator.arden".to_owned()),
                    artifact_id: Id("artifact.health".to_owned()),
                    efficiency: 0.5,
                },
            ],
            enemies: Vec::new(),
            levels: Vec::new(),
            localizations: Vec::new(),
            music: Vec::new(),
        }
    }

    #[test]
    fn definitions_derive_quality_slots_and_specialization_feedback() {
        let registry = ArtifactRegistry::from_content(&content()).unwrap();
        let rifle = registry
            .definition(&Id("artifact.rifle".to_owned()))
            .unwrap();
        assert_eq!(rifle.slot, ArtifactSlot::Weapon);
        assert_eq!(rifle.damage_type, Some(DamageType::Kinetic));
        assert!((rifle.power - 1.1).abs() < 0.0001);
        let specialized = registry
            .evaluate(
                &Id("operator.arden".to_owned()),
                &Id("artifact.rifle".to_owned()),
            )
            .unwrap();
        assert_eq!(specialized.feedback, CompatibilityFeedback::Specialized);
        assert!((specialized.efficiency - 1.32).abs() < 0.0001);
        let compatible = registry
            .evaluate(
                &Id("operator.mira".to_owned()),
                &Id("artifact.rifle".to_owned()),
            )
            .unwrap();
        assert_eq!(compatible.feedback, CompatibilityFeedback::Compatible);
        assert!((compatible.effective_power - 0.88).abs() < 0.0001);
    }

    #[test]
    fn inventory_stats_use_the_same_compatibility_and_quality_scale() {
        let registry = ArtifactRegistry::from_content(&content()).unwrap();
        let mut loadout = Loadout::new(Id("operator.arden".to_owned()));
        registry
            .equip(&mut loadout, &Id("artifact.damage".to_owned()))
            .unwrap();
        registry
            .equip(&mut loadout, &Id("artifact.health".to_owned()))
            .unwrap();
        let stats = registry.operator_stats(&loadout).unwrap();
        assert!((stats.damage_multiplier - 1.6).abs() < 0.0001);
        assert!((stats.maximum_health - 110.0).abs() < 0.0001);
    }

    #[test]
    fn equip_replaces_slot_and_rejects_useless_combinations_with_feedback() {
        let registry = ArtifactRegistry::from_content(&content()).unwrap();
        let mut loadout = Loadout::new(Id("operator.arden".to_owned()));
        registry
            .equip(&mut loadout, &Id("artifact.damage".to_owned()))
            .unwrap();
        registry
            .equip(&mut loadout, &Id("artifact.fire".to_owned()))
            .unwrap();
        assert_eq!(
            loadout.slots[&ArtifactSlot::Offense],
            Id("artifact.fire".to_owned())
        );
        let error = registry
            .equip(&mut loadout, &Id("artifact.empty".to_owned()))
            .unwrap_err();
        assert_eq!(
            error,
            ArtifactError::Incompatible(CompatibilityFeedback::NoEffect)
        );
        let mut mira = Loadout::new(Id("operator.mira".to_owned()));
        let error = registry
            .equip(&mut mira, &Id("artifact.damage".to_owned()))
            .unwrap_err();
        assert_eq!(
            error,
            ArtifactError::Incompatible(CompatibilityFeedback::Incompatible)
        );
        assert_eq!(
            CompatibilityFeedback::Incompatible.localization_key(),
            "artifact.feedback.incompatible"
        );
    }

    #[test]
    fn combat_packet_uses_inventory_evaluation_and_shot_charge() {
        let registry = ArtifactRegistry::from_content(&content()).unwrap();
        let evaluation = registry
            .evaluate(
                &Id("operator.arden".to_owned()),
                &Id("artifact.rifle".to_owned()),
            )
            .unwrap();
        let packet = registry
            .weapon_packet(
                &Id("operator.arden".to_owned()),
                &Id("artifact.rifle".to_owned()),
                DamageSource {
                    entity: EntityId(1),
                    team: Team::Player,
                },
                2.0,
            )
            .unwrap();
        assert_eq!(packet.kind, DamageType::Kinetic);
        assert!(
            (packet.specialization_multiplier - evaluation.effective_power * 2.0).abs() < 0.0001
        );
        let hit = calculate_hit(packet, DamageTarget::new(EntityId(2), Team::Enemy)).unwrap();
        assert_eq!(hit.final_amount, 145);
    }
}
