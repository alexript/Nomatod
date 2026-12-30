use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::biome1_enemies::Biome1EnemyCatalog;
use crate::biome2_enemies::Biome2EnemyCatalog;
use crate::biome3_enemies::Biome3EnemyCatalog;
use crate::biome4_enemies::Biome4EnemyCatalog;
use crate::biome5_enemies::Biome5EnemyCatalog;
use crate::common_enemies::CommonEnemyCatalog;
use crate::content::{ArtifactCatalog, DamageType, Enemy, Id, InteractiveKind, Level};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CampaignEnemyError(pub String);

impl fmt::Display for CampaignEnemyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for CampaignEnemyError {}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyBehaviorCatalog {
    pub schema_version: u32,
    pub enemies: Vec<EnemyBehavior>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyBehavior {
    pub enemy_id: Id,
    pub behavior_id: Id,
    pub exclusive_to: Option<u32>,
    pub min_multiplier: f32,
    pub max_multiplier: f32,
    #[serde(default)]
    pub resistances: Vec<BehaviorResistance>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BehaviorResistance {
    pub kind: DamageType,
    pub multiplier: f32,
}

impl EnemyBehaviorCatalog {
    pub fn from_json(input: &str) -> Result<Self, CampaignEnemyError> {
        let catalog: Self = serde_json::from_str(input)
            .map_err(|error| CampaignEnemyError(format!("enemy behavior JSON: {error}")))?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn load_embedded() -> Result<Self, CampaignEnemyError> {
        Self::from_json(include_str!("../content/enemy_behaviors.json"))
    }

    pub fn validate(&self) -> Result<(), CampaignEnemyError> {
        if self.schema_version != 1 {
            return Err(CampaignEnemyError(format!(
                "unsupported enemy behavior schema {}",
                self.schema_version
            )));
        }
        let mut enemy_ids = BTreeSet::new();
        let mut exclusive_behaviors = BTreeSet::new();
        for record in &self.enemies {
            if !enemy_ids.insert(&record.enemy_id) {
                return Err(CampaignEnemyError(format!(
                    "duplicate behavior record {}",
                    record.enemy_id.0
                )));
            }
            if !record.behavior_id.0.starts_with("behavior.") {
                return Err(CampaignEnemyError(format!(
                    "{} has invalid behavior id {}",
                    record.enemy_id.0, record.behavior_id.0
                )));
            }
            if record.behavior_id.0.starts_with("behavior.") && record.behavior_id.0.len() == 9 {
                return Err(CampaignEnemyError(format!(
                    "{} has an empty behavior id",
                    record.enemy_id.0
                )));
            }
            if record.exclusive_to.is_some() && !exclusive_behaviors.insert(&record.behavior_id) {
                return Err(CampaignEnemyError(format!(
                    "cosmetic pseudo-unique enemies share behavior {}",
                    record.behavior_id.0
                )));
            }
            if record
                .exclusive_to
                .is_some_and(|level| !(1..=5).contains(&level))
            {
                return Err(CampaignEnemyError(format!(
                    "{} has invalid exclusive level",
                    record.enemy_id.0
                )));
            }
            if !record.min_multiplier.is_finite()
                || !record.max_multiplier.is_finite()
                || !(0.25..=1.0).contains(&record.min_multiplier)
                || !(1.0..=2.0).contains(&record.max_multiplier)
                || record.min_multiplier > record.max_multiplier
            {
                return Err(CampaignEnemyError(format!(
                    "{} has a forbidden resistance multiplier range",
                    record.enemy_id.0
                )));
            }
            for resistance in &record.resistances {
                if !resistance.multiplier.is_finite()
                    || resistance.multiplier < record.min_multiplier
                    || resistance.multiplier > record.max_multiplier
                    || resistance.multiplier > 1.0
                {
                    return Err(CampaignEnemyError(format!(
                        "{} has a forbidden {:?} resistance",
                        record.enemy_id.0, resistance.kind
                    )));
                }
            }
        }
        Ok(())
    }

    pub fn get(&self, enemy_id: &str) -> Option<&EnemyBehavior> {
        self.enemies
            .iter()
            .find(|record| record.enemy_id.0 == enemy_id)
    }

    pub fn damage_multiplier(&self, enemy_id: &str, kind: DamageType) -> f32 {
        self.get(enemy_id)
            .and_then(|record| {
                record
                    .resistances
                    .iter()
                    .find(|resistance| resistance.kind == kind)
            })
            .map_or(1.0, |resistance| resistance.multiplier)
    }
}

static EMBEDDED_BEHAVIORS: OnceLock<EnemyBehaviorCatalog> = OnceLock::new();

pub fn embedded_damage_multiplier(enemy_id: &str, kind: DamageType) -> f32 {
    EMBEDDED_BEHAVIORS
        .get_or_init(|| EnemyBehaviorCatalog::load_embedded().expect("valid enemy behaviors"))
        .damage_multiplier(enemy_id, kind)
}

#[derive(Debug, Clone, PartialEq)]
pub struct LevelEnemyReport {
    pub level_id: Id,
    pub unique: usize,
    pub total: usize,
    pub ratio: f32,
}

impl fmt::Display for LevelEnemyReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}: unique {}/{} = {:.1}%",
            self.level_id.0,
            self.unique,
            self.total,
            self.ratio * 100.0
        )
    }
}

pub fn validate_campaign_enemies(
    levels: &[Level],
) -> Result<Vec<LevelEnemyReport>, CampaignEnemyError> {
    let enemies = load_enemy_definitions()?;
    let behaviors = EnemyBehaviorCatalog::load_embedded()?;
    let artifacts =
        ArtifactCatalog::load_embedded().map_err(|error| CampaignEnemyError(error.to_string()))?;
    validate_campaign_enemies_with(levels, &enemies, &behaviors, &artifacts)
}

pub fn validate_campaign_enemies_with(
    levels: &[Level],
    enemies: &[Enemy],
    behaviors: &EnemyBehaviorCatalog,
    artifacts: &ArtifactCatalog,
) -> Result<Vec<LevelEnemyReport>, CampaignEnemyError> {
    behaviors.validate()?;
    if levels.len() != 5
        || levels
            .iter()
            .enumerate()
            .any(|(index, level)| level.order as usize != index + 1)
    {
        return Err(CampaignEnemyError(
            "campaign validation expects ordered levels 1 through 5".to_owned(),
        ));
    }
    if artifacts.power_budget(1) <= 0.0
        || (1..5).any(|level| artifacts.power_budget(level + 1) <= artifacts.power_budget(level))
    {
        return Err(CampaignEnemyError(
            "artifact power budget does not grow through the campaign".to_owned(),
        ));
    }
    let definitions: BTreeMap<_, _> = enemies.iter().map(|enemy| (&enemy.id, enemy)).collect();
    if definitions.len() != enemies.len() {
        return Err(CampaignEnemyError(
            "duplicate enemy definitions in campaign catalog".to_owned(),
        ));
    }
    let mut reports = Vec::new();
    for (level_index, level) in levels.iter().enumerate() {
        let ids: BTreeSet<_> =
            level
                .spawns
                .iter()
                .map(|spawn| &spawn.enemy_id)
                .chain(level.interactives.iter().filter_map(
                    |interactive| match &interactive.kind {
                        InteractiveKind::BossZone { boss_id } => Some(boss_id),
                        _ => None,
                    },
                ))
                .collect();
        if ids.is_empty() {
            return Err(CampaignEnemyError(format!(
                "levels[{level_index}] has no enemy types"
            )));
        }
        let mut unique = 0;
        let mut level_behaviors = BTreeSet::new();
        for id in ids {
            let behavior = behaviors.get(&id.0).ok_or_else(|| {
                CampaignEnemyError(format!(
                    "levels[{level_index}]: {} has no behavior id",
                    id.0
                ))
            })?;
            if !level_behaviors.insert(&behavior.behavior_id) {
                return Err(CampaignEnemyError(format!(
                    "levels[{level_index}]: cosmetic pseudo-unique enemies share behavior {}",
                    behavior.behavior_id.0
                )));
            }
            if behavior
                .exclusive_to
                .is_some_and(|order| order != level.order)
            {
                return Err(CampaignEnemyError(format!(
                    "levels[{level_index}]: {} is exclusive to level {:?}",
                    id.0, behavior.exclusive_to
                )));
            }
            unique += usize::from(behavior.exclusive_to == Some(level.order));
            let definition = definitions.get(id).ok_or_else(|| {
                CampaignEnemyError(format!(
                    "levels[{level_index}]: unknown enemy definition {}",
                    id.0
                ))
            })?;
            validate_difficulty(level_index, level.order, id, definition)?;
        }
        let total =
            level
                .spawns
                .iter()
                .map(|spawn| &spawn.enemy_id)
                .chain(level.interactives.iter().filter_map(
                    |interactive| match &interactive.kind {
                        InteractiveKind::BossZone { boss_id } => Some(boss_id),
                        _ => None,
                    },
                ))
                .collect::<BTreeSet<_>>()
                .len();
        let ratio = unique as f32 / total as f32;
        if ratio < 0.6 {
            return Err(CampaignEnemyError(format!(
                "levels[{level_index}] {}: unique {unique}/{total} = {:.1}% is below 60%",
                level.id.0,
                ratio * 100.0
            )));
        }
        reports.push(LevelEnemyReport {
            level_id: level.id.clone(),
            unique,
            total,
            ratio,
        });
    }
    Ok(reports)
}

fn validate_difficulty(
    level_index: usize,
    order: u32,
    id: &Id,
    enemy: &Enemy,
) -> Result<(), CampaignEnemyError> {
    const NORMAL_HEALTH: [f32; 5] = [60.0, 90.0, 110.0, 130.0, 150.0];
    const BOSS_HEALTH: [f32; 5] = [0.0, 180.0, 0.0, 320.0, 0.0];
    const NORMAL_DAMAGE: [f32; 5] = [12.0, 16.0, 20.0, 22.0, 24.0];
    const BOSS_DAMAGE: [f32; 5] = [0.0, 24.0, 0.0, 28.0, 0.0];
    let index = order as usize - 1;
    let health_budget = if enemy.boss {
        BOSS_HEALTH[index]
    } else {
        NORMAL_HEALTH[index]
    };
    let damage_budget = if enemy.boss {
        BOSS_DAMAGE[index]
    } else {
        NORMAL_DAMAGE[index]
    };
    if !enemy.health.is_finite() || enemy.health <= 0.0 || enemy.health > health_budget {
        return Err(CampaignEnemyError(format!(
            "levels[{level_index}]: {} exceeds health budget {health_budget}",
            id.0
        )));
    }
    if enemy.attacks.is_empty()
        || enemy.attacks.iter().any(|attack| {
            !attack.damage.amount.is_finite()
                || attack.damage.amount <= 0.0
                || attack.damage.amount > damage_budget
        })
    {
        return Err(CampaignEnemyError(format!(
            "levels[{level_index}]: {} exceeds attack budget {damage_budget}",
            id.0
        )));
    }
    Ok(())
}

pub fn load_enemy_definitions() -> Result<Vec<Enemy>, CampaignEnemyError> {
    let mut enemies = Vec::new();
    enemies.extend(
        CommonEnemyCatalog::load_embedded()
            .map_err(|error| CampaignEnemyError(error.to_string()))?
            .enemies,
    );
    enemies.extend(
        Biome1EnemyCatalog::load_embedded()
            .map_err(|error| CampaignEnemyError(error.to_string()))?
            .enemies,
    );
    enemies.extend(
        Biome2EnemyCatalog::load_embedded()
            .map_err(|error| CampaignEnemyError(error.to_string()))?
            .enemies,
    );
    enemies.extend(
        Biome3EnemyCatalog::load_embedded()
            .map_err(|error| CampaignEnemyError(error.to_string()))?
            .enemies,
    );
    enemies.extend(
        Biome4EnemyCatalog::load_embedded()
            .map_err(|error| CampaignEnemyError(error.to_string()))?
            .enemies,
    );
    enemies.extend(
        Biome5EnemyCatalog::load_embedded()
            .map_err(|error| CampaignEnemyError(error.to_string()))?
            .enemies,
    );
    for path in [
        include_str!("../content/boss_relay_warden.json"),
        include_str!("../content/boss_forge_colossus.json"),
    ] {
        let boss: Enemy = serde_json::from_str(path)
            .map_err(|error| CampaignEnemyError(format!("campaign boss JSON: {error}")))?;
        enemies.push(boss);
    }
    Ok(enemies)
}

#[cfg(test)]
pub fn embedded_levels() -> Vec<Level> {
    [
        include_str!("../content/vertical_slice.json"),
        include_str!("../content/biome2_level.json"),
        include_str!("../content/biome3_level.json"),
        include_str!("../content/biome4_level.json"),
        include_str!("../content/biome5_level.json"),
    ]
    .into_iter()
    .map(|json| serde_json::from_str(json).unwrap())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_five_levels_have_a_report_and_sixty_percent_unique_behaviors() {
        let reports = validate_campaign_enemies(&embedded_levels()).unwrap();
        assert_eq!(reports.len(), 5);
        assert_eq!(reports[0].unique, 4);
        assert_eq!(reports[0].total, 5);
        assert!(reports.iter().all(|report| report.ratio >= 0.6));
        assert!(reports.iter().any(|report| report.unique == 5));
    }

    #[test]
    fn threshold_cosmetic_duplicates_and_forbidden_resistance_are_rejected() {
        let levels = embedded_levels();
        let enemies = load_enemy_definitions().unwrap();
        let behaviors = EnemyBehaviorCatalog::load_embedded().unwrap();
        let artifacts = ArtifactCatalog::load_embedded().unwrap();
        let mut below_threshold = behaviors.clone();
        for record in &mut below_threshold.enemies {
            if matches!(
                record.enemy_id.0.as_str(),
                "enemy.l1_pouncer" | "enemy.l1_evader"
            ) {
                record.exclusive_to = None;
            }
        }
        let error = validate_campaign_enemies_with(&levels, &enemies, &below_threshold, &artifacts)
            .unwrap_err();
        assert!(error.0.contains("below 60%"), "{error}");

        let mut cosmetic = behaviors.clone();
        cosmetic.enemies[2].behavior_id = cosmetic.enemies[3].behavior_id.clone();
        let error =
            validate_campaign_enemies_with(&levels, &enemies, &cosmetic, &artifacts).unwrap_err();
        assert!(error.0.contains("cosmetic pseudo-unique"), "{error}");

        let mut forbidden = behaviors;
        forbidden.enemies[11].min_multiplier = 0.0;
        let error =
            validate_campaign_enemies_with(&levels, &enemies, &forbidden, &artifacts).unwrap_err();
        assert!(error.0.contains("forbidden resistance"), "{error}");
    }

    #[test]
    fn difficulty_budget_and_combat_resistance_use_shared_data() {
        let levels = embedded_levels();
        let behaviors = EnemyBehaviorCatalog::load_embedded().unwrap();
        let artifacts = ArtifactCatalog::load_embedded().unwrap();
        let mut enemies = load_enemy_definitions().unwrap();
        enemies
            .iter_mut()
            .find(|enemy| enemy.id.0 == "enemy.l5_aegis")
            .unwrap()
            .health = 999.0;
        let error =
            validate_campaign_enemies_with(&levels, &enemies, &behaviors, &artifacts).unwrap_err();
        assert!(error.0.contains("health budget"), "{error}");
        assert_eq!(
            embedded_damage_multiplier("enemy.l3_bulwark", DamageType::Kinetic),
            0.35
        );
        assert_eq!(
            embedded_damage_multiplier("enemy.l5_aegis", DamageType::Explosive),
            0.5
        );
        assert_eq!(
            embedded_damage_multiplier("enemy.l3_bulwark", DamageType::Arcane),
            1.0
        );
    }
}
