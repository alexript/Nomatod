use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

use crate::biome2_enemies::{Biome2EnemyCatalog, Biome2EnemyKind, validate_biome2_levels};
use crate::biome2_runtime::Biome2Encounter;
use crate::combat::{CombatTarget, DamageTarget, EntityId, Team};
use crate::content::{
    ArtifactCatalog, Id, InteractiveKind, Level, MovementProfile, SurfaceMaterial,
};
use crate::level_runtime::CompiledLevel;
use crate::movement::{MovementInput, MovementParameters, OperatorMovement};

const DT: f32 = 1.0 / 60.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level2RouteError(pub String);

impl fmt::Display for Level2RouteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for Level2RouteError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level2Route {
    Direct,
    BossBypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level2RouteResult {
    pub ticks: u32,
    pub boss_engaged: bool,
    pub boss_defeated: bool,
}

pub fn validate_level2_content(level: &Level) -> Result<(), Level2RouteError> {
    if level.order != 2 {
        return Err(Level2RouteError(format!(
            "{} is not the second level",
            level.id.0
        )));
    }
    validate_biome2_levels(std::slice::from_ref(level))
        .map_err(|error| Level2RouteError(error.to_string()))?;
    let unique: BTreeSet<_> = level
        .spawns
        .iter()
        .filter_map(|spawn| Biome2EnemyKind::from_id(&spawn.enemy_id))
        .collect();
    let common: BTreeSet<_> = level
        .spawns
        .iter()
        .map(|spawn| &spawn.enemy_id)
        .filter(|id| Biome2EnemyKind::from_id(id).is_none())
        .collect();
    if unique.len() != 4 || common.len() > 2 {
        return Err(Level2RouteError(
            "level 2 needs four unique and at most two common archetypes".to_owned(),
        ));
    }
    let boss_zone = level
        .interactives
        .iter()
        .find_map(|interactive| match &interactive.kind {
            InteractiveKind::BossZone { boss_id } if boss_id.0 == "enemy.boss_relay_warden" => {
                Some(&interactive.zone.bounds)
            }
            _ => None,
        })
        .ok_or_else(|| Level2RouteError("level 2 has no Relay Warden zone".to_owned()))?;
    if level.extraction.bounds.min.x <= boss_zone.max.x {
        return Err(Level2RouteError(
            "level 2 extraction must remain reachable beyond the boss branch".to_owned(),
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
        return Err(Level2RouteError(
            "level 2 needs a one-way route above the boss zone".to_owned(),
        ));
    }
    if !level
        .rewards
        .contains(&Id("artifact.stabilizer".to_owned()))
        || !level.interactives.iter().any(|interactive| {
            matches!(
                &interactive.kind,
                InteractiveKind::Pickup { artifact_id } if artifact_id.0 == "artifact.stabilizer"
            )
        })
    {
        return Err(Level2RouteError(
            "level 2 needs its declared Stabilizer pickup".to_owned(),
        ));
    }
    let artifacts =
        ArtifactCatalog::load_embedded().map_err(|error| Level2RouteError(error.to_string()))?;
    if artifacts.power_budget(2) <= artifacts.power_budget(1)
        || !artifacts.level_rewards[&2].contains(&Id("artifact.echo_coil".to_owned()))
    {
        return Err(Level2RouteError(
            "level 2 rewards do not match the available artifact budget".to_owned(),
        ));
    }
    let encounter = Biome2Encounter::from_level(
        level,
        Biome2EnemyCatalog::load_embedded().map_err(|error| Level2RouteError(error.to_string()))?,
    )
    .map_err(|error| Level2RouteError(error.to_string()))?;
    if encounter
        .boss()
        .is_none_or(|boss| boss.actor().ai().health().maximum != 180)
    {
        return Err(Level2RouteError(
            "Relay Warden health is outside the level 2 budget".to_owned(),
        ));
    }
    Ok(())
}

pub fn run_level2_route(
    level: &Level,
    profile: &MovementProfile,
    route: Level2Route,
) -> Result<Level2RouteResult, Level2RouteError> {
    let compiled =
        CompiledLevel::compile(level).map_err(|error| Level2RouteError(error.to_string()))?;
    let mut movement = OperatorMovement::new(
        compiled.player_spawn,
        MovementParameters::from_profile(profile),
    );
    let mut encounter = Biome2Encounter::from_level(
        level,
        Biome2EnemyCatalog::load_embedded().map_err(|error| Level2RouteError(error.to_string()))?,
    )
    .map_err(|error| Level2RouteError(error.to_string()))?;
    let mut obstacle_jump = false;
    let mut upper_jump = route == Level2Route::Direct;
    let mut jump_ticks = 0_u16;
    for tick in 1..=900 {
        let x = movement.character.body.min.x;
        let mut jump_pressed = false;
        if movement.character.grounded {
            if !obstacle_jump && x > 2.0 {
                obstacle_jump = true;
                jump_pressed = true;
            } else if !upper_jump && x > 10.5 {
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
            .map_err(|error| Level2RouteError(error.to_string()))?;
        if encounter.evacuated() {
            let boss = encounter.boss().ok_or_else(|| {
                Level2RouteError("level 2 route lost its optional boss".to_owned())
            })?;
            return Ok(Level2RouteResult {
                ticks: tick,
                boss_engaged: boss.active(),
                boss_defeated: boss.defeated(),
            });
        }
    }
    Err(Level2RouteError(format!(
        "{route:?} did not reach extraction; final player body is {:?}",
        movement.character.body
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level() -> Level {
        serde_json::from_str(include_str!("../content/biome2_level.json")).unwrap()
    }

    #[test]
    fn content_has_unique_enemies_rewards_and_an_optional_boss_bypass() {
        validate_level2_content(&level()).unwrap();
        let mut missing_bypass = level();
        missing_bypass
            .geometry
            .retain(|polygon| polygon.material != SurfaceMaterial::OneWay);
        assert!(
            validate_level2_content(&missing_bypass)
                .unwrap_err()
                .0
                .contains("one-way route")
        );
        let mut boss_gate = level();
        boss_gate.extraction.bounds.min.x = 18.0;
        assert!(validate_level2_content(&boss_gate).is_err());
    }

    #[test]
    fn direct_route_allows_extraction_with_a_living_engaged_boss() {
        let result = run_level2_route(
            &level(),
            &crate::bombardier::TessaProfile::movement_profile(),
            Level2Route::Direct,
        )
        .unwrap();
        assert!(result.boss_engaged);
        assert!(!result.boss_defeated);
    }
}
