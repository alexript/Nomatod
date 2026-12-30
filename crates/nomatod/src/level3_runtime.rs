use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

use crate::biome3_enemies::{Biome3EnemyCatalog, Biome3EnemyKind, validate_biome3_levels};
use crate::biome3_runtime::Biome3Encounter;
use crate::combat::{CombatTarget, DamageTarget, EntityId, Team};
use crate::content::{
    ArtifactCatalog, ArtifactEffect, Id, InteractiveKind, Level, ModifierOperation,
    MovementProfile, Stat, SurfaceMaterial,
};
use crate::level_runtime::CompiledLevel;
use crate::movement::{MovementInput, MovementParameters, OperatorMovement};

const DT: f32 = 1.0 / 60.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level3RouteError(pub String);

impl fmt::Display for Level3RouteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for Level3RouteError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level3Route {
    Lower,
    Upper,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level3RouteResult {
    pub ticks: u32,
    pub artifacts: Vec<Id>,
}

pub fn validate_level3_content(level: &Level) -> Result<(), Level3RouteError> {
    if level.order != 3 {
        return Err(Level3RouteError(format!(
            "{} is not the third level",
            level.id.0
        )));
    }
    validate_biome3_levels(std::slice::from_ref(level))
        .map_err(|error| Level3RouteError(error.to_string()))?;
    let unique: BTreeSet<_> = level
        .spawns
        .iter()
        .filter_map(|spawn| Biome3EnemyKind::from_id(&spawn.enemy_id))
        .collect();
    let common: BTreeSet<_> = level
        .spawns
        .iter()
        .map(|spawn| &spawn.enemy_id)
        .filter(|id| Biome3EnemyKind::from_id(id).is_none())
        .collect();
    if unique.len() != 4 || common.len() > 2 {
        return Err(Level3RouteError(
            "level 3 needs four unique and at most two common archetypes".to_owned(),
        ));
    }
    if !level.geometry.iter().any(|polygon| {
        polygon.material == SurfaceMaterial::OneWay
            && polygon.points.iter().any(|point| point.x <= 10.0)
            && polygon.points.iter().any(|point| point.x >= 15.0)
    }) {
        return Err(Level3RouteError(
            "level 3 needs an upper one-way route".to_owned(),
        ));
    }
    let pickup = |artifact: &str| {
        level
            .interactives
            .iter()
            .find_map(|interactive| match &interactive.kind {
                InteractiveKind::Pickup { artifact_id } if artifact_id.0 == artifact => {
                    Some(&interactive.zone.bounds)
                }
                _ => None,
            })
    };
    let shaped = pickup("artifact.shaped_charge")
        .ok_or_else(|| Level3RouteError("level 3 has no lower Shaped Charge".to_owned()))?;
    let arc = pickup("artifact.arc_prism")
        .ok_or_else(|| Level3RouteError("level 3 has no upper Arc Prism".to_owned()))?;
    if arc.min.y < 3.0 || shaped.max.y > 2.0 {
        return Err(Level3RouteError(
            "level 3 route pickups must have separate heights".to_owned(),
        ));
    }
    if !level
        .rewards
        .contains(&Id("artifact.shaped_charge".to_owned()))
        || !level
            .interactives
            .iter()
            .any(|interactive| matches!(interactive.kind, InteractiveKind::Checkpoint { .. }))
    {
        return Err(Level3RouteError(
            "level 3 needs its declared reward and checkpoint".to_owned(),
        ));
    }
    validate_artifact_choices().map_err(Level3RouteError)
}

fn validate_artifact_choices() -> Result<(), String> {
    let catalog = ArtifactCatalog::load_embedded().map_err(|error| error.to_string())?;
    if catalog.power_budget(3) <= catalog.power_budget(2) {
        return Err("artifact power does not increase through level 3".to_owned());
    }
    let arc = catalog
        .weapons
        .iter()
        .find(|weapon| weapon.id.0 == "weapon.arc_prism")
        .ok_or_else(|| "missing Arc Prism weapon".to_owned())?;
    let staff = catalog
        .weapons
        .iter()
        .find(|weapon| weapon.id.0 == "weapon.rune_staff")
        .ok_or_else(|| "missing Rune Staff weapon".to_owned())?;
    if arc.damage.amount < staff.damage.amount * 1.15
        || !catalog
            .available_for_operator("operator.mira", 3)
            .into_iter()
            .any(|(artifact, efficiency)| {
                artifact.id.0 == "artifact.arc_prism" && efficiency >= 1.0
            })
    {
        return Err("Arc Prism does not provide a meaningful compatible upgrade".to_owned());
    }
    let shaped = catalog
        .artifacts
        .iter()
        .find(|artifact| artifact.id.0 == "artifact.shaped_charge")
        .ok_or_else(|| "missing Shaped Charge artifact".to_owned())?;
    let meaningful_damage = matches!(
        &shaped.effect,
        ArtifactEffect::Upgrade { modifiers }
            if modifiers.iter().any(|modifier| {
                modifier.stat == Stat::Damage
                    && modifier.operation == ModifierOperation::Multiply
                    && modifier.value >= 1.15
            })
    );
    if !meaningful_damage
        || !catalog
            .available_for_operator("operator.tessa", 3)
            .into_iter()
            .any(|(artifact, efficiency)| {
                artifact.id.0 == "artifact.shaped_charge" && efficiency >= 0.9
            })
    {
        return Err("Shaped Charge does not provide a meaningful compatible upgrade".to_owned());
    }
    Ok(())
}

pub fn run_level3_route(
    level: &Level,
    profile: &MovementProfile,
    route: Level3Route,
) -> Result<Level3RouteResult, Level3RouteError> {
    let compiled =
        CompiledLevel::compile(level).map_err(|error| Level3RouteError(error.to_string()))?;
    let mut movement = OperatorMovement::new(
        compiled.player_spawn,
        MovementParameters::from_profile(profile),
    );
    let mut encounter = Biome3Encounter::from_level(
        level,
        Biome3EnemyCatalog::load_embedded().map_err(|error| Level3RouteError(error.to_string()))?,
    )
    .map_err(|error| Level3RouteError(error.to_string()))?;
    let mut obstacle_jump = false;
    let mut upper_jump = route == Level3Route::Lower;
    let mut jump_ticks = 0_u16;
    for tick in 1..=900 {
        let x = movement.character.body.min.x;
        let mut jump_pressed = false;
        if movement.character.grounded {
            if !obstacle_jump && x > 2.0 {
                obstacle_jump = true;
                jump_pressed = true;
            } else if !upper_jump && x > 7.0 {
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
            .map_err(|error| Level3RouteError(error.to_string()))?;
        if encounter.evacuated() {
            return Ok(Level3RouteResult {
                ticks: tick,
                artifacts: encounter.collected_artifacts().to_vec(),
            });
        }
    }
    Err(Level3RouteError(format!(
        "{route:?} did not reach extraction; final player body is {:?}",
        movement.character.body
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level() -> Level {
        serde_json::from_str(include_str!("../content/biome3_level.json")).unwrap()
    }

    #[test]
    fn content_validates_unique_enemies_checkpoint_and_route_rewards() {
        validate_level3_content(&level()).unwrap();
        let mut missing_upper = level();
        missing_upper
            .interactives
            .retain(|interactive| interactive.id.0 != "pickup.arc_prism");
        assert!(
            validate_level3_content(&missing_upper)
                .unwrap_err()
                .0
                .contains("upper Arc Prism")
        );
    }

    #[test]
    fn lower_route_reaches_extraction_with_its_own_artifact() {
        let result = run_level3_route(
            &level(),
            &crate::bombardier::TessaProfile::movement_profile(),
            Level3Route::Lower,
        )
        .unwrap();
        assert!(
            result
                .artifacts
                .contains(&Id("artifact.shaped_charge".to_owned()))
        );
        assert!(
            !result
                .artifacts
                .contains(&Id("artifact.arc_prism".to_owned()))
        );
    }
}
