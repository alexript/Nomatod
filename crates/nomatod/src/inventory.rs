use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

use crate::artifacts::{
    ArtifactDefinition, ArtifactError, ArtifactEvaluation, ArtifactRegistry, ArtifactSlot,
    CompatibilityFeedback, Loadout, OperatorStats,
};
use crate::combat::{
    DamagePacket, DamageSource, ShotCommand, WeaponConfig, WeaponInput, WeaponRuntime,
};
use crate::content::{ContentBundle, Id, Projectile};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryPhase {
    BetweenLevels,
    InLevel,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InventoryError {
    Artifact(ArtifactError),
    UnknownOperator(Id),
    ArtifactNotFound(Id),
    OperatorLockedDuringLevel,
    EquipmentLockedForOperator(Id),
    NoWeaponAvailable,
}

impl fmt::Display for InventoryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Artifact(error) => write!(formatter, "{error}"),
            Self::UnknownOperator(id) => write!(formatter, "unknown operator `{}`", id.0),
            Self::ArtifactNotFound(id) => {
                write!(
                    formatter,
                    "artifact `{}` is not in the shared arsenal",
                    id.0
                )
            }
            Self::OperatorLockedDuringLevel => {
                write!(formatter, "operator cannot be changed during a level")
            }
            Self::EquipmentLockedForOperator(id) => write!(
                formatter,
                "operator `{}` can only be equipped between levels",
                id.0
            ),
            Self::NoWeaponAvailable => write!(formatter, "shared arsenal contains no weapon"),
        }
    }
}

impl Error for InventoryError {}

impl From<ArtifactError> for InventoryError {
    fn from(error: ArtifactError) -> Self {
        Self::Artifact(error)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveShot {
    pub command: ShotCommand,
    pub damage: DamagePacket,
    pub projectile: Projectile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperatorUiItem {
    pub id: Id,
    pub selected: bool,
    pub enabled: bool,
    pub disabled_reason: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipmentUiItem {
    pub id: Id,
    pub equipped: bool,
    pub enabled: bool,
    pub disabled_reason: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InventoryUiModel {
    pub inspected_operator: Id,
    pub operators: Vec<OperatorUiItem>,
    pub equipment: Vec<EquipmentUiItem>,
    pub energy_fraction: f32,
}

#[derive(Debug, Clone)]
pub struct BrigadeInventory {
    registry: ArtifactRegistry,
    loadouts: BTreeMap<Id, Loadout>,
    arsenal: BTreeSet<Id>,
    active_operator: Id,
    phase: InventoryPhase,
    active_stats: OperatorStats,
    active_weapon_artifact: Option<Id>,
    active_weapon: Option<WeaponRuntime>,
}

impl BrigadeInventory {
    pub fn from_content(content: &ContentBundle) -> Result<Self, InventoryError> {
        let registry = ArtifactRegistry::from_content(content)?;
        let mut loadouts = BTreeMap::new();
        let mut arsenal = BTreeSet::new();
        for operator in &content.operators {
            let mut loadout = Loadout::new(operator.id.clone());
            for artifact_id in &operator.starting_artifacts {
                registry.definition(artifact_id)?;
                arsenal.insert(artifact_id.clone());
                registry.equip(&mut loadout, artifact_id)?;
            }
            loadouts.insert(operator.id.clone(), loadout);
        }
        let active_operator = content
            .operators
            .first()
            .map(|operator| operator.id.clone())
            .ok_or_else(|| InventoryError::UnknownOperator(Id(String::new())))?;
        let active_stats = registry.operator_stats(&loadouts[&active_operator])?;
        let mut inventory = Self {
            registry,
            loadouts,
            arsenal,
            active_operator,
            phase: InventoryPhase::BetweenLevels,
            active_stats,
            active_weapon_artifact: None,
            active_weapon: None,
        };
        inventory.refresh_active(1.0)?;
        Ok(inventory)
    }

    pub fn restore_loadouts(
        &mut self,
        loadouts: &[Loadout],
        active_operator: Option<&Id>,
    ) -> Result<(), InventoryError> {
        for saved in loadouts {
            if !self.loadouts.contains_key(&saved.operator_id) {
                return Err(InventoryError::UnknownOperator(saved.operator_id.clone()));
            }
            let mut restored = Loadout::new(saved.operator_id.clone());
            for artifact_id in saved.slots.values() {
                if !self.arsenal.contains(artifact_id) {
                    return Err(InventoryError::ArtifactNotFound(artifact_id.clone()));
                }
                self.registry.equip(&mut restored, artifact_id)?;
            }
            self.loadouts.insert(saved.operator_id.clone(), restored);
        }
        if let Some(operator_id) = active_operator {
            self.select_operator(operator_id)?;
        } else {
            self.refresh_active(1.0)?;
        }
        Ok(())
    }

    pub fn start_level(&mut self) {
        self.phase = InventoryPhase::InLevel;
    }

    pub fn finish_level(&mut self) {
        self.phase = InventoryPhase::BetweenLevels;
    }

    pub fn select_operator(&mut self, operator_id: &Id) -> Result<(), InventoryError> {
        if self.phase == InventoryPhase::InLevel {
            return Err(InventoryError::OperatorLockedDuringLevel);
        }
        if !self.loadouts.contains_key(operator_id) {
            return Err(InventoryError::UnknownOperator(operator_id.clone()));
        }
        self.active_operator = operator_id.clone();
        self.refresh_active(1.0)?;
        Ok(())
    }

    pub fn unlock_artifact(&mut self, artifact_id: &Id) -> Result<bool, InventoryError> {
        self.registry.definition(artifact_id)?;
        Ok(self.arsenal.insert(artifact_id.clone()))
    }

    pub fn equip(&mut self, operator_id: &Id, artifact_id: &Id) -> Result<(), InventoryError> {
        if !self.loadouts.contains_key(operator_id) {
            return Err(InventoryError::UnknownOperator(operator_id.clone()));
        }
        if self.phase == InventoryPhase::InLevel && *operator_id != self.active_operator {
            return Err(InventoryError::EquipmentLockedForOperator(
                operator_id.clone(),
            ));
        }
        if !self.arsenal.contains(artifact_id) {
            return Err(InventoryError::ArtifactNotFound(artifact_id.clone()));
        }
        let fraction = if *operator_id == self.active_operator {
            self.active_weapon
                .as_ref()
                .map_or(1.0, WeaponRuntime::energy_fraction)
        } else {
            1.0
        };
        self.registry.equip(
            self.loadouts
                .get_mut(operator_id)
                .expect("operator checked above"),
            artifact_id,
        )?;
        if *operator_id == self.active_operator {
            self.refresh_active(fraction)?;
        }
        Ok(())
    }

    fn available_weapons(&self) -> Vec<Id> {
        self.arsenal
            .iter()
            .filter(|id| {
                self.registry
                    .definition(id)
                    .is_ok_and(|definition| definition.slot == ArtifactSlot::Weapon)
                    && self
                        .registry
                        .evaluate(&self.active_operator, id)
                        .is_ok_and(|evaluation| {
                            !matches!(
                                evaluation.feedback,
                                CompatibilityFeedback::Incompatible
                                    | CompatibilityFeedback::NoEffect
                            )
                        })
            })
            .cloned()
            .collect()
    }

    pub fn switch_weapon_next(&mut self) -> Result<Id, InventoryError> {
        let weapons = self.available_weapons();
        if weapons.is_empty() {
            return Err(InventoryError::NoWeaponAvailable);
        }
        let current = self
            .active_weapon_artifact
            .as_ref()
            .and_then(|id| weapons.iter().position(|candidate| candidate == id));
        let next = current.map_or(0, |index| (index + 1) % weapons.len());
        let artifact_id = weapons[next].clone();
        let operator_id = self.active_operator.clone();
        self.equip(&operator_id, &artifact_id)?;
        Ok(artifact_id)
    }

    pub fn switch_weapon_previous(&mut self) -> Result<Id, InventoryError> {
        let weapons = self.available_weapons();
        if weapons.is_empty() {
            return Err(InventoryError::NoWeaponAvailable);
        }
        let current = self
            .active_weapon_artifact
            .as_ref()
            .and_then(|id| weapons.iter().position(|candidate| candidate == id));
        let previous = current.map_or(weapons.len() - 1, |index| {
            (index + weapons.len() - 1) % weapons.len()
        });
        let artifact_id = weapons[previous].clone();
        let operator_id = self.active_operator.clone();
        self.equip(&operator_id, &artifact_id)?;
        Ok(artifact_id)
    }

    pub fn tick_active(
        &mut self,
        trigger_down: bool,
        source: DamageSource,
    ) -> Result<Vec<ActiveShot>, InventoryError> {
        let Some(weapon) = &mut self.active_weapon else {
            return Ok(Vec::new());
        };
        let commands = weapon.tick(WeaponInput { trigger_down });
        let artifact_id = self
            .active_weapon_artifact
            .as_ref()
            .ok_or(InventoryError::NoWeaponAvailable)?
            .clone();
        let projectile = self
            .registry
            .weapon_for_artifact(&artifact_id)?
            .projectile
            .clone();
        let mut shots = Vec::with_capacity(commands.len());
        for command in commands {
            let damage = self.registry.weapon_packet(
                &self.active_operator,
                &artifact_id,
                source,
                command.damage_multiplier * self.active_stats.damage_multiplier,
            )?;
            shots.push(ActiveShot {
                command,
                damage,
                projectile: projectile.clone(),
            });
        }
        Ok(shots)
    }

    pub fn artifact_definition(
        &self,
        artifact_id: &Id,
    ) -> Result<ArtifactDefinition, InventoryError> {
        Ok(self.registry.definition(artifact_id)?.clone())
    }

    pub fn evaluate_artifact(
        &self,
        operator_id: &Id,
        artifact_id: &Id,
    ) -> Result<ArtifactEvaluation, InventoryError> {
        Ok(self.registry.evaluate(operator_id, artifact_id)?)
    }

    pub fn stats_for(&self, operator_id: &Id) -> Result<OperatorStats, InventoryError> {
        Ok(self.registry.operator_stats(self.loadout(operator_id)?)?)
    }

    pub fn ui_model(&self, operator_id: &Id) -> Result<InventoryUiModel, InventoryError> {
        let loadout = self.loadout(operator_id)?;
        let between_levels = self.phase == InventoryPhase::BetweenLevels;
        let equipment_allowed = between_levels || *operator_id == self.active_operator;
        let operators = self
            .loadouts
            .keys()
            .map(|id| OperatorUiItem {
                id: id.clone(),
                selected: *id == self.active_operator,
                enabled: between_levels,
                disabled_reason: (!between_levels).then_some("inventory.operator.locked"),
            })
            .collect();
        let mut equipment = Vec::with_capacity(self.arsenal.len());
        for artifact_id in &self.arsenal {
            let evaluation = self.registry.evaluate(operator_id, artifact_id)?;
            let incompatible = matches!(
                evaluation.feedback,
                CompatibilityFeedback::Incompatible | CompatibilityFeedback::NoEffect
            );
            let disabled_reason = if !equipment_allowed {
                Some("inventory.equipment.locked")
            } else if incompatible {
                Some(evaluation.feedback.localization_key())
            } else {
                None
            };
            equipment.push(EquipmentUiItem {
                id: artifact_id.clone(),
                equipped: loadout.slots.values().any(|id| id == artifact_id),
                enabled: disabled_reason.is_none(),
                disabled_reason,
            });
        }
        Ok(InventoryUiModel {
            inspected_operator: operator_id.clone(),
            operators,
            equipment,
            energy_fraction: self
                .active_weapon
                .as_ref()
                .map_or(0.0, WeaponRuntime::energy_fraction),
        })
    }

    pub fn loadout(&self, operator_id: &Id) -> Result<&Loadout, InventoryError> {
        self.loadouts
            .get(operator_id)
            .ok_or_else(|| InventoryError::UnknownOperator(operator_id.clone()))
    }

    pub fn loadouts(&self) -> impl Iterator<Item = &Loadout> {
        self.loadouts.values()
    }

    pub fn arsenal(&self) -> &BTreeSet<Id> {
        &self.arsenal
    }

    pub fn active_operator(&self) -> &Id {
        &self.active_operator
    }

    pub fn phase(&self) -> InventoryPhase {
        self.phase
    }

    pub fn active_stats(&self) -> OperatorStats {
        self.active_stats
    }

    pub fn active_weapon(&self) -> Option<&WeaponRuntime> {
        self.active_weapon.as_ref()
    }

    pub fn active_weapon_artifact(&self) -> Option<&Id> {
        self.active_weapon_artifact.as_ref()
    }

    fn refresh_active(&mut self, energy_fraction: f32) -> Result<(), InventoryError> {
        let loadout = &self.loadouts[&self.active_operator];
        self.active_stats = self.registry.operator_stats(loadout)?;
        self.active_weapon_artifact = loadout.slots.get(&ArtifactSlot::Weapon).cloned();
        self.active_weapon = match &self.active_weapon_artifact {
            Some(artifact_id) => {
                let weapon = self.registry.weapon_for_artifact(artifact_id)?;
                let cooldown = (weapon.cooldown_ticks as f32
                    / self.active_stats.fire_rate_multiplier.max(0.01))
                .round()
                .clamp(1.0, u32::MAX as f32) as u32;
                let mut runtime = WeaponRuntime::new(WeaponConfig {
                    mode: weapon.fire_mode,
                    cooldown_ticks: cooldown,
                    energy_per_shot: weapon.energy_per_shot,
                    maximum_energy: self.active_stats.maximum_energy,
                    energy_recovery_per_tick: 0.1 * self.active_stats.energy_recovery,
                    ..WeaponConfig::default()
                });
                runtime.set_energy_fraction(energy_fraction);
                Some(runtime)
            }
            None => None,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::artifacts::ArtifactSlot;
    use crate::combat::{EntityId, Team};
    use crate::content::{
        Artifact, ArtifactEffect, Damage, DamageType, FireMode, GaitStyle, ModifierOperation,
        MovementProfile, Operator, OperatorRole, Projectile, Stat, StatModifier, VectorAppearance,
        Weapon,
    };

    use super::*;

    fn operator(index: usize) -> Operator {
        let role = [
            OperatorRole::Marksman,
            OperatorRole::Mage,
            OperatorRole::Bombardier,
            OperatorRole::Fighter,
            OperatorRole::Roboticist,
            OperatorRole::General,
        ][index];
        Operator {
            id: Id(format!("operator.{index}")),
            name: format!("operator.{index}.name"),
            description: format!("operator.{index}.description"),
            age: 22,
            role,
            quotes: Vec::new(),
            movement: MovementProfile {
                run_speed: 8.0,
                ground_acceleration: 60.0,
                air_control: 0.5,
                jump_speed: 15.0,
                gait: GaitStyle::Balanced,
            },
            damage_specialization: DamageType::Kinetic,
            starting_artifacts: vec![Id("artifact.weapon.alpha".to_owned())],
            appearance: VectorAppearance { shapes: Vec::new() },
        }
    }

    fn weapon(id: &str, kind: DamageType, mode: FireMode) -> Weapon {
        Weapon {
            id: Id(id.to_owned()),
            name: format!("{id}.name"),
            description: format!("{id}.description"),
            damage: Damage { amount: 20.0, kind },
            fire_mode: mode,
            cooldown_ticks: 4,
            energy_per_shot: 10.0,
            projectile: Projectile {
                speed: 20.0,
                radius: 0.1,
                lifetime_ticks: 60,
                piercing: 0,
                appearance: VectorAppearance { shapes: Vec::new() },
            },
        }
    }

    fn content() -> ContentBundle {
        ContentBundle {
            schema_version: 1,
            operators: (0..6).map(operator).collect(),
            weapons: vec![
                weapon("weapon.alpha", DamageType::Kinetic, FireMode::SemiAutomatic),
                weapon("weapon.beta", DamageType::Energy, FireMode::Automatic),
            ],
            artifacts: vec![
                Artifact {
                    id: Id("artifact.weapon.alpha".to_owned()),
                    name: "alpha".to_owned(),
                    description: "alpha".to_owned(),
                    quality: 1,
                    effect: ArtifactEffect::Weapon {
                        weapon_id: Id("weapon.alpha".to_owned()),
                    },
                },
                Artifact {
                    id: Id("artifact.weapon.beta".to_owned()),
                    name: "beta".to_owned(),
                    description: "beta".to_owned(),
                    quality: 2,
                    effect: ArtifactEffect::Weapon {
                        weapon_id: Id("weapon.beta".to_owned()),
                    },
                },
                Artifact {
                    id: Id("artifact.energy".to_owned()),
                    name: "energy".to_owned(),
                    description: "energy".to_owned(),
                    quality: 1,
                    effect: ArtifactEffect::Upgrade {
                        modifiers: vec![StatModifier {
                            stat: Stat::MaximumEnergy,
                            operation: ModifierOperation::Add,
                            value: 20.0,
                        }],
                    },
                },
            ],
            compatibility: Vec::new(),
            enemies: Vec::new(),
            levels: Vec::new(),
            localizations: Vec::new(),
            music: Vec::new(),
        }
    }

    fn inventory() -> BrigadeInventory {
        let mut inventory = BrigadeInventory::from_content(&content()).unwrap();
        inventory
            .unlock_artifact(&Id("artifact.weapon.beta".to_owned()))
            .unwrap();
        inventory
            .unlock_artifact(&Id("artifact.energy".to_owned()))
            .unwrap();
        inventory
    }

    #[test]
    fn six_loadouts_share_found_arsenal_and_enforce_level_permissions() {
        let mut inventory = inventory();
        assert_eq!(inventory.loadouts().count(), 6);
        assert!(
            inventory
                .arsenal()
                .contains(&Id("artifact.weapon.alpha".to_owned()))
        );
        inventory.start_level();
        assert_eq!(
            inventory.select_operator(&Id("operator.1".to_owned())),
            Err(InventoryError::OperatorLockedDuringLevel)
        );
        assert_eq!(
            inventory.equip(
                &Id("operator.1".to_owned()),
                &Id("artifact.weapon.beta".to_owned())
            ),
            Err(InventoryError::EquipmentLockedForOperator(Id(
                "operator.1".to_owned()
            )))
        );
        inventory
            .equip(
                &Id("operator.0".to_owned()),
                &Id("artifact.weapon.beta".to_owned()),
            )
            .unwrap();
        assert_eq!(
            inventory.active_weapon_artifact().unwrap().0,
            "artifact.weapon.beta"
        );
        inventory.finish_level();
        inventory
            .select_operator(&Id("operator.1".to_owned()))
            .unwrap();
        inventory
            .equip(
                &Id("operator.1".to_owned()),
                &Id("artifact.weapon.beta".to_owned()),
            )
            .unwrap();
    }

    #[test]
    fn undiscovered_artifacts_cannot_be_equipped() {
        let mut inventory = BrigadeInventory::from_content(&content()).unwrap();
        assert_eq!(
            inventory.equip(
                &Id("operator.0".to_owned()),
                &Id("artifact.weapon.beta".to_owned())
            ),
            Err(InventoryError::ArtifactNotFound(Id(
                "artifact.weapon.beta".to_owned()
            )))
        );
    }

    #[test]
    fn weapon_and_upgrade_changes_rebuild_runtime_and_preserve_energy_fraction() {
        let mut inventory = inventory();
        inventory.start_level();
        inventory
            .active_weapon
            .as_mut()
            .unwrap()
            .set_energy_fraction(0.5);
        inventory
            .equip(
                &Id("operator.0".to_owned()),
                &Id("artifact.energy".to_owned()),
            )
            .unwrap();
        assert_eq!(inventory.active_stats().maximum_energy, 116.0);
        assert_eq!(inventory.active_weapon().unwrap().energy(), 58.0);
        inventory
            .equip(
                &Id("operator.0".to_owned()),
                &Id("artifact.weapon.beta".to_owned()),
            )
            .unwrap();
        assert_eq!(inventory.active_weapon().unwrap().energy(), 58.0);
        assert_eq!(
            inventory.active_weapon().unwrap().config.mode,
            FireMode::Automatic
        );
    }

    #[test]
    fn switching_weapons_changes_real_shot_damage_and_projectile() {
        let mut inventory = inventory();
        let source = DamageSource {
            entity: EntityId(1),
            team: Team::Player,
        };
        let first = inventory.tick_active(true, source).unwrap();
        assert_eq!(first[0].damage.kind, DamageType::Kinetic);
        inventory.tick_active(false, source).unwrap();
        let next = inventory.switch_weapon_next().unwrap();
        assert_eq!(next.0, "artifact.weapon.beta");
        let second = inventory.tick_active(true, source).unwrap();
        assert_eq!(second[0].damage.kind, DamageType::Energy);
        assert_eq!(second[0].projectile.speed, 20.0);
        assert_eq!(
            inventory
                .loadout(&Id("operator.0".to_owned()))
                .unwrap()
                .slots[&ArtifactSlot::Weapon],
            next
        );
    }

    #[test]
    fn ui_availability_matches_gameplay_permissions() {
        let mut inventory = inventory();
        inventory.start_level();
        let active = inventory.ui_model(&Id("operator.0".to_owned())).unwrap();
        assert!(active.operators.iter().all(|item| !item.enabled));
        assert!(active.equipment.iter().all(|item| item.enabled));
        let inactive = inventory.ui_model(&Id("operator.1".to_owned())).unwrap();
        assert!(inactive.equipment.iter().all(|item| !item.enabled));
        assert!(
            inactive
                .equipment
                .iter()
                .all(|item| { item.disabled_reason == Some("inventory.equipment.locked") })
        );
        inventory.finish_level();
        let between = inventory.ui_model(&Id("operator.1".to_owned())).unwrap();
        assert!(between.operators.iter().all(|item| item.enabled));
        assert!(between.equipment.iter().all(|item| item.enabled));
    }
}
