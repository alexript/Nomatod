use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

use crate::biome4_enemies::{Biome4EnemyCatalog, Biome4EnemyKind, validate_biome4_levels};
use crate::biome4_runtime::Biome4Encounter;
use crate::combat::{CombatTarget, DamageTarget, EntityId, Team};
use crate::content::{
    ArtifactCatalog, Id, InteractiveKind, Level, MovementProfile, SurfaceMaterial,
};
use crate::level_runtime::CompiledLevel;
use crate::movement::{MovementInput, MovementParameters, OperatorMovement};

const DT: f32 = 1.0 / 60.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level4RouteError(pub String);

impl fmt::Display for Level4RouteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for Level4RouteError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level4Route {
    Direct,
    BossBypass,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level4RouteResult {
    pub ticks: u32,
    pub boss_engaged: bool,
    pub boss_defeated: bool,
    pub artifacts: Vec<Id>,
}

pub fn validate_level4_content(level: &Level) -> Result<(), Level4RouteError> {
    if level.order != 4 {
        return Err(Level4RouteError(format!(
            "{} is not the fourth level",
            level.id.0
        )));
    }
    validate_biome4_levels(std::slice::from_ref(level))
        .map_err(|error| Level4RouteError(error.to_string()))?;
    let unique: BTreeSet<_> = level
        .spawns
        .iter()
        .filter_map(|spawn| Biome4EnemyKind::from_id(&spawn.enemy_id))
        .collect();
    let common: BTreeSet<_> = level
        .spawns
        .iter()
        .map(|spawn| &spawn.enemy_id)
        .filter(|id| Biome4EnemyKind::from_id(id).is_none())
        .collect();
    if unique.len() != 4 || common.len() > 2 {
        return Err(Level4RouteError(
            "level 4 needs four unique and at most two common archetypes".to_owned(),
        ));
    }
    if level
        .geometry
        .iter()
        .filter(|polygon| polygon.material == SurfaceMaterial::Solid)
        .count()
        < 3
    {
        return Err(Level4RouteError(
            "level 4 needs rebound-capable solid geometry".to_owned(),
        ));
    }
    let boss_zone = level
        .interactives
        .iter()
        .find_map(|interactive| match &interactive.kind {
            InteractiveKind::BossZone { boss_id } if boss_id.0 == "enemy.boss_forge_colossus" => {
                Some(&interactive.zone.bounds)
            }
            _ => None,
        })
        .ok_or_else(|| Level4RouteError("level 4 has no Forge Colossus zone".to_owned()))?;
    if level.extraction.bounds.min.x <= boss_zone.max.x {
        return Err(Level4RouteError(
            "level 4 extraction must remain beyond the boss branch".to_owned(),
        ));
    }
    let has_upper_bypass = level.geometry.iter().any(|polygon| {
        if polygon.material != SurfaceMaterial::OneWay || polygon.points.is_empty() {
            return false;
        }
        let min_x = polygon
            .points
            .iter()
            .map(|point| point.x)
            .fold(f32::INFINITY, f32::min);
        let max_x = polygon
            .points
            .iter()
            .map(|point| point.x)
            .fold(f32::NEG_INFINITY, f32::max);
        let min_y = polygon
            .points
            .iter()
            .map(|point| point.y)
            .fold(f32::INFINITY, f32::min);
        min_x <= boss_zone.min.x && max_x >= boss_zone.max.x && min_y >= boss_zone.max.y
    });
    if !has_upper_bypass {
        return Err(Level4RouteError(
            "level 4 needs a one-way route above the boss zone".to_owned(),
        ));
    }
    if !level
        .rewards
        .contains(&Id("artifact.arc_welder".to_owned()))
        || !level.interactives.iter().any(|interactive| {
            matches!(
                &interactive.kind,
                InteractiveKind::Pickup { artifact_id } if artifact_id.0 == "artifact.arc_welder"
            )
        })
        || !level
            .interactives
            .iter()
            .any(|interactive| matches!(interactive.kind, InteractiveKind::Checkpoint { .. }))
    {
        return Err(Level4RouteError(
            "level 4 needs its Arc Welder pickup and checkpoint".to_owned(),
        ));
    }
    validate_artifact_budget().map_err(Level4RouteError)?;
    let encounter = Biome4Encounter::from_level(
        level,
        Biome4EnemyCatalog::load_embedded().map_err(|error| Level4RouteError(error.to_string()))?,
    )
    .map_err(|error| Level4RouteError(error.to_string()))?;
    if encounter
        .boss()
        .is_none_or(|boss| boss.actor().ai().health().maximum != 320)
    {
        return Err(Level4RouteError(
            "Forge Colossus health is outside the level 4 budget".to_owned(),
        ));
    }
    Ok(())
}

fn validate_artifact_budget() -> Result<(), String> {
    let catalog = ArtifactCatalog::load_embedded().map_err(|error| error.to_string())?;
    if catalog.power_budget(4) <= catalog.power_budget(3) {
        return Err("artifact power does not increase through level 4".to_owned());
    }
    let welder = catalog
        .weapons
        .iter()
        .find(|weapon| weapon.id.0 == "weapon.arc_welder")
        .ok_or_else(|| "missing Arc Welder weapon".to_owned())?;
    let hive = catalog
        .weapons
        .iter()
        .find(|weapon| weapon.id.0 == "weapon.drone_hive")
        .ok_or_else(|| "missing Drone Hive weapon".to_owned())?;
    if welder.damage.amount < hive.damage.amount * 1.15
        || !catalog
            .available_for_operator("operator.ivo", 4)
            .into_iter()
            .any(|(artifact, efficiency)| {
                artifact.id.0 == "artifact.arc_welder" && efficiency >= 1.0
            })
    {
        return Err("Arc Welder is not a meaningful level 4 upgrade".to_owned());
    }
    if !catalog.level_rewards[&4].contains(&Id("artifact.adaptive_core".to_owned())) {
        return Err("level 4 boss reward is outside the artifact budget".to_owned());
    }
    Ok(())
}

pub fn run_level4_route(
    level: &Level,
    profile: &MovementProfile,
    route: Level4Route,
) -> Result<Level4RouteResult, Level4RouteError> {
    let compiled =
        CompiledLevel::compile(level).map_err(|error| Level4RouteError(error.to_string()))?;
    let mut movement = OperatorMovement::new(
        compiled.player_spawn,
        MovementParameters::from_profile(profile),
    );
    let mut encounter = Biome4Encounter::from_level(
        level,
        Biome4EnemyCatalog::load_embedded().map_err(|error| Level4RouteError(error.to_string()))?,
    )
    .map_err(|error| Level4RouteError(error.to_string()))?;
    let mut obstacle_jump = false;
    let mut wall_jump = false;
    let mut upper_jump = route == Level4Route::Direct;
    let mut jump_ticks = 0_u16;
    for tick in 1..=900 {
        let x = movement.character.body.min.x;
        let mut jump_pressed = false;
        if movement.character.grounded {
            if !obstacle_jump && x > 2.0 {
                obstacle_jump = true;
                jump_pressed = true;
            } else if !wall_jump && x > 8.8 {
                wall_jump = true;
                jump_pressed = true;
            } else if !upper_jump && x > 10.55 {
                upper_jump = true;
                jump_pressed = true;
            }
        }
        if jump_pressed {
            jump_ticks = 24;
        }
        movement.step(
            &compiled.platform,
            MovementInput {
                move_x: 1.0,
                jump_pressed,
                jump_held: jump_ticks > 0,
                drop_pressed: false,
            },
            DT,
        );
        jump_ticks = jump_ticks.saturating_sub(1);
        encounter
            .step_level(
                CombatTarget {
                    damage: DamageTarget::new(EntityId(1), Team::Player),
                    body: movement.character.body,
                },
                true,
                DT,
            )
            .map_err(|error| Level4RouteError(error.to_string()))?;
        if encounter.evacuated() {
            let boss = encounter.boss().ok_or_else(|| {
                Level4RouteError("level 4 route lost its optional boss".to_owned())
            })?;
            return Ok(Level4RouteResult {
                ticks: tick,
                boss_engaged: boss.active(),
                boss_defeated: boss.defeated(),
                artifacts: encounter.collected_artifacts().to_vec(),
            });
        }
    }
    Err(Level4RouteError(format!(
        "{route:?} did not reach extraction; final player body is {:?}",
        movement.character.body
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level() -> Level {
        serde_json::from_str(include_str!("../content/biome4_level.json")).unwrap()
    }

    #[test]
    fn content_validates_enemies_geometry_rewards_and_boss_branch() {
        validate_level4_content(&level()).unwrap();
        let mut missing_bypass = level();
        missing_bypass
            .geometry
            .retain(|polygon| polygon.material != SurfaceMaterial::OneWay);
        assert!(
            validate_level4_content(&missing_bypass)
                .unwrap_err()
                .0
                .contains("one-way route")
        );
    }

    #[test]
    fn lowest_jump_operator_can_bypass_boss_without_losing_main_reward() {
        let result = run_level4_route(
            &level(),
            &crate::bombardier::TessaProfile::movement_profile(),
            Level4Route::BossBypass,
        )
        .unwrap();
        assert!(!result.boss_engaged);
        assert!(!result.boss_defeated);
        assert!(
            result
                .artifacts
                .contains(&Id("artifact.arc_welder".to_owned()))
        );
    }
}
