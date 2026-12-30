use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use crate::artifacts::ArtifactRegistry;
use crate::bombardier::TessaProfile;
use crate::campaign_enemies::{CampaignEnemyError, load_enemy_definitions};
use crate::combat::{DamageSource, EntityId, Team};
use crate::content::{
    ArtifactCatalog, ArtifactEffect, ContentBundle, DamageType, FireMode, Id, Level,
    MovementProfile, OPERATOR_IDS, Operator, OperatorRole, VectorAppearance,
};
use crate::fighter::JaeProfile;
use crate::generalist::RinProfile;
use crate::mage::MiraProfile;
use crate::marksman::ArdenProfile;
use crate::roboticist::IvoProfile;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BalanceError(pub String);

impl fmt::Display for BalanceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for BalanceError {}

impl From<CampaignEnemyError> for BalanceError {
    fn from(error: CampaignEnemyError) -> Self {
        Self(error.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OperatorPower {
    pub operator_id: Id,
    pub weapon_id: Id,
    pub options: usize,
    pub effective_power: f32,
    pub damage_per_second: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LevelBalanceReport {
    pub level_id: Id,
    pub mandatory_threat: f32,
    pub optional_boss_threat: f32,
    pub operators: Vec<OperatorPower>,
}

pub fn load_campaign_levels() -> Vec<Level> {
    [
        include_str!("../content/vertical_slice.json"),
        include_str!("../content/biome2_level.json"),
        include_str!("../content/biome3_level.json"),
        include_str!("../content/biome4_level.json"),
        include_str!("../content/biome5_level.json"),
    ]
    .into_iter()
    .map(|json| serde_json::from_str(json).expect("embedded campaign level"))
    .collect()
}

pub fn balance_operators() -> Vec<Operator> {
    type Profile = (
        &'static str,
        u8,
        OperatorRole,
        DamageType,
        fn() -> MovementProfile,
        &'static str,
    );
    let profiles: [Profile; 6] = [
        (
            "arden",
            22,
            OperatorRole::Marksman,
            DamageType::Kinetic,
            ArdenProfile::movement_profile,
            "artifact.arden_rifle",
        ),
        (
            "mira",
            20,
            OperatorRole::Mage,
            DamageType::Arcane,
            MiraProfile::movement_profile,
            "artifact.mira_staff",
        ),
        (
            "tessa",
            23,
            OperatorRole::Bombardier,
            DamageType::Explosive,
            TessaProfile::movement_profile,
            "artifact.tessa_mortar",
        ),
        (
            "jae",
            21,
            OperatorRole::Fighter,
            DamageType::Kinetic,
            JaeProfile::movement_profile,
            "artifact.jae_gauntlets",
        ),
        (
            "ivo",
            24,
            OperatorRole::Roboticist,
            DamageType::Electric,
            IvoProfile::movement_profile,
            "artifact.ivo_hive",
        ),
        (
            "rin",
            19,
            OperatorRole::General,
            DamageType::Energy,
            RinProfile::movement_profile,
            "artifact.rin_carbine",
        ),
    ];
    profiles
        .into_iter()
        .zip(OPERATOR_IDS)
        .map(
            |((name, age, role, damage, movement, starting), id)| Operator {
                id: Id(id.to_owned()),
                name: format!("operator.{name}.name"),
                description: format!("operator.{name}.description"),
                age,
                role,
                quotes: vec![format!("operator.{name}.quote.1")],
                movement: movement(),
                damage_specialization: damage,
                starting_artifacts: vec![Id(starting.to_owned())],
                appearance: VectorAppearance { shapes: Vec::new() },
            },
        )
        .collect()
}

pub fn campaign_balance_report(levels: &[Level]) -> Result<Vec<LevelBalanceReport>, BalanceError> {
    if levels.len() != 5
        || levels
            .iter()
            .enumerate()
            .any(|(index, level)| level.order as usize != index + 1)
    {
        return Err(BalanceError(
            "balance validation expects ordered levels 1 through 5".to_owned(),
        ));
    }
    let enemies = load_enemy_definitions()?;
    let artifacts =
        ArtifactCatalog::load_embedded().map_err(|error| BalanceError(error.to_string()))?;
    let operators = balance_operators();
    let registry = ArtifactRegistry::from_content(&ContentBundle {
        schema_version: 1,
        operators: operators.clone(),
        weapons: artifacts.weapons.clone(),
        artifacts: artifacts.artifacts.clone(),
        compatibility: artifacts.compatibility.clone(),
        enemies: Vec::new(),
        levels: levels.to_vec(),
        localizations: Vec::new(),
        music: Vec::new(),
    })
    .map_err(|error| BalanceError(error.to_string()))?;
    let definitions: BTreeMap<_, _> = enemies.iter().map(|enemy| (&enemy.id, enemy)).collect();
    let mut reports = Vec::new();
    let mut previous_threat = 0.0;
    let mut previous_boss_threat = 0.0;
    let mut previous_dps = BTreeMap::new();
    let mut best_weapon_users: BTreeMap<Id, usize> = BTreeMap::new();
    for level in levels {
        let mandatory_threat = level.spawns.iter().try_fold(0.0, |total, spawn| {
            let enemy = definitions.get(&spawn.enemy_id).ok_or_else(|| {
                BalanceError(format!(
                    "{}: unknown enemy {}",
                    level.id.0, spawn.enemy_id.0
                ))
            })?;
            Ok::<_, BalanceError>(total + threat(enemy)?)
        })?;
        if mandatory_threat <= previous_threat {
            return Err(BalanceError(format!(
                "{}: mandatory threat {mandatory_threat} does not grow above {previous_threat}",
                level.id.0
            )));
        }
        previous_threat = mandatory_threat;
        let optional_boss_threat =
            level
                .interactives
                .iter()
                .try_fold(0.0, |total, interactive| {
                    let crate::content::InteractiveKind::BossZone { boss_id } = &interactive.kind
                    else {
                        return Ok(total);
                    };
                    let enemy = definitions.get(boss_id).ok_or_else(|| {
                        BalanceError(format!("{}: unknown boss {}", level.id.0, boss_id.0))
                    })?;
                    Ok::<_, BalanceError>(total + threat(enemy)?)
                })?;
        if optional_boss_threat > 0.0 {
            if optional_boss_threat <= previous_boss_threat {
                return Err(BalanceError(format!(
                    "{}: optional boss threat does not grow",
                    level.id.0
                )));
            }
            previous_boss_threat = optional_boss_threat;
        }
        let mut powers = Vec::new();
        for operator in &operators {
            let available = artifacts.available_for_operator(&operator.id.0, level.order);
            if available.is_empty() {
                return Err(BalanceError(format!(
                    "{}: {} has no compatible equipment",
                    level.id.0, operator.id.0
                )));
            }
            if level.order == 5 && available.len() < 3 {
                return Err(BalanceError(format!(
                    "{} needs at least three final equipment choices",
                    operator.id.0
                )));
            }
            let source = DamageSource {
                entity: EntityId(1),
                team: Team::Player,
            };
            let mut best: Option<(Id, f32, f32)> = None;
            for (artifact, _) in available
                .iter()
                .filter(|(artifact, _)| matches!(artifact.effect, ArtifactEffect::Weapon { .. }))
            {
                let packet = registry
                    .weapon_packet(&operator.id, &artifact.id, source, 1.0)
                    .map_err(|error| BalanceError(error.to_string()))?;
                let weapon = registry
                    .weapon_for_artifact(&artifact.id)
                    .map_err(|error| BalanceError(error.to_string()))?;
                let shots_per_cycle = if weapon.fire_mode == FireMode::Burst {
                    3.0
                } else {
                    1.0
                };
                let dps =
                    packet.base_amount * packet.specialization_multiplier * shots_per_cycle * 60.0
                        / weapon.cooldown_ticks.max(1) as f32;
                if best.as_ref().is_none_or(|(_, _, best_dps)| dps > *best_dps) {
                    best = Some((artifact.id.clone(), packet.specialization_multiplier, dps));
                }
            }
            let (weapon_id, effective_power, damage_per_second) = best.ok_or_else(|| {
                BalanceError(format!("{}: {} has no weapon", level.id.0, operator.id.0))
            })?;
            if previous_dps
                .get(&operator.id)
                .is_some_and(|previous| damage_per_second + 0.001 < *previous)
            {
                return Err(BalanceError(format!(
                    "{}: {} loses weapon power at {}",
                    operator.id.0, operator.id.0, level.id.0
                )));
            }
            previous_dps.insert(operator.id.clone(), damage_per_second);
            if level.order == 5 {
                let starting = registry
                    .weapon_packet(&operator.id, &operator.starting_artifacts[0], source, 1.0)
                    .map_err(|error| BalanceError(error.to_string()))?;
                let starting_weapon = registry
                    .weapon_for_artifact(&operator.starting_artifacts[0])
                    .map_err(|error| BalanceError(error.to_string()))?;
                let starting_shots = if starting_weapon.fire_mode == FireMode::Burst {
                    3.0
                } else {
                    1.0
                };
                let starting_dps = starting.base_amount
                    * starting.specialization_multiplier
                    * starting_shots
                    * 60.0
                    / starting_weapon.cooldown_ticks.max(1) as f32;
                if damage_per_second < starting_dps * 1.1 {
                    return Err(BalanceError(format!(
                        "{}: compatible final weapon does not exceed starting DPS by 10%",
                        operator.id.0
                    )));
                }
                *best_weapon_users.entry(weapon_id.clone()).or_default() += 1;
            }
            powers.push(OperatorPower {
                operator_id: operator.id.clone(),
                weapon_id,
                options: available.len(),
                effective_power,
                damage_per_second,
            });
        }
        reports.push(LevelBalanceReport {
            level_id: level.id.clone(),
            mandatory_threat,
            optional_boss_threat,
            operators: powers,
        });
    }
    if let Some((weapon, users)) = best_weapon_users.iter().max_by_key(|(_, users)| *users) {
        if *users > 2 {
            return Err(BalanceError(format!(
                "{} is a dominant universal weapon for {users} operators",
                weapon.0
            )));
        }
    }
    Ok(reports)
}

fn threat(enemy: &crate::content::Enemy) -> Result<f32, BalanceError> {
    let attack = enemy
        .attacks
        .first()
        .ok_or_else(|| BalanceError(format!("{} has no attack", enemy.id.0)))?;
    let threat = enemy.health * (1.0 + attack.damage.amount / 20.0);
    if !threat.is_finite() || threat <= 0.0 {
        return Err(BalanceError(format!(
            "{} has invalid threat score",
            enemy.id.0
        )));
    }
    Ok(threat)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_grows_difficulty_and_operator_choices_without_universal_weapon() {
        let reports = campaign_balance_report(&load_campaign_levels()).unwrap();
        assert_eq!(reports.len(), 5);
        assert!(reports[0].mandatory_threat < reports[1].mandatory_threat);
        assert!(reports[1].optional_boss_threat < reports[3].optional_boss_threat);
        assert!(reports[4].operators.iter().all(|power| power.options >= 3));
        let unique_weapons: std::collections::BTreeSet<_> = reports[4]
            .operators
            .iter()
            .map(|power| &power.weapon_id)
            .collect();
        assert_eq!(unique_weapons.len(), 6);
    }

    #[test]
    fn every_operator_has_a_meaningful_compatible_upgrade() {
        let reports = campaign_balance_report(&load_campaign_levels()).unwrap();
        for operator in balance_operators() {
            let starting = reports[0]
                .operators
                .iter()
                .find(|power| power.operator_id == operator.id)
                .unwrap();
            let final_power = reports[4]
                .operators
                .iter()
                .find(|power| power.operator_id == operator.id)
                .unwrap();
            assert!(
                final_power.damage_per_second >= starting.damage_per_second * 1.1,
                "{}: final {} vs starting {}",
                operator.id.0,
                final_power.damage_per_second,
                starting.damage_per_second
            );
            assert!(final_power.effective_power > 1.0);
        }
    }
}
