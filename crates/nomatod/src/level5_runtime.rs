use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

use crate::biome5_enemies::{Biome5EnemyCatalog, Biome5EnemyKind, validate_biome5_levels};
use crate::biome5_runtime::Biome5Encounter;
use crate::combat::{CombatTarget, DamageTarget, EntityId, Team};
use crate::content::{
    ArtifactCatalog, ArtifactEffect, Id, InteractiveKind, Level, ModifierOperation,
    MovementProfile, OPERATOR_IDS, Stat,
};
use crate::level_runtime::CompiledLevel;
use crate::movement::{MovementInput, MovementParameters, OperatorMovement};

const DT: f32 = 1.0 / 60.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level5RouteError(pub String);

impl fmt::Display for Level5RouteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for Level5RouteError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level5RouteResult {
    pub ticks: u32,
    pub artifacts: Vec<Id>,
}

pub fn validate_level5_content(level: &Level) -> Result<(), Level5RouteError> {
    if level.order != 5 {
        return Err(Level5RouteError(format!(
            "{} is not the fifth level",
            level.id.0
        )));
    }
    validate_biome5_levels(std::slice::from_ref(level))
        .map_err(|error| Level5RouteError(error.to_string()))?;
    let unique: BTreeSet<_> = level
        .spawns
        .iter()
        .filter_map(|spawn| Biome5EnemyKind::from_id(&spawn.enemy_id))
        .collect();
    let common: BTreeSet<_> = level
        .spawns
        .iter()
        .map(|spawn| &spawn.enemy_id)
        .filter(|id| Biome5EnemyKind::from_id(id).is_none())
        .collect();
    if unique.len() != 4 || common.len() > 2 {
        return Err(Level5RouteError(
            "level 5 needs four unique and at most two common archetypes".to_owned(),
        ));
    }
    if level.extraction.bounds.min.x <= level.player_spawn.x
        || !level
            .interactives
            .iter()
            .any(|interactive| matches!(interactive.kind, InteractiveKind::Checkpoint { .. }))
        || !level.rewards.contains(&Id("artifact.field_kit".to_owned()))
        || !level.interactives.iter().any(|interactive| {
            matches!(
                &interactive.kind,
                InteractiveKind::Pickup { artifact_id } if artifact_id.0 == "artifact.field_kit"
            )
        })
    {
        return Err(Level5RouteError(
            "level 5 needs a checkpoint, Field Kit and final extraction".to_owned(),
        ));
    }
    validate_final_artifacts().map_err(Level5RouteError)
}

fn validate_final_artifacts() -> Result<(), String> {
    let catalog = ArtifactCatalog::load_embedded().map_err(|error| error.to_string())?;
    if catalog.power_budget(5) <= catalog.power_budget(4) {
        return Err("artifact power does not increase through level 5".to_owned());
    }
    let field_kit = catalog
        .artifacts
        .iter()
        .find(|artifact| artifact.id.0 == "artifact.field_kit")
        .ok_or_else(|| "missing Field Kit artifact".to_owned())?;
    if field_kit.quality != 5
        || !matches!(
            &field_kit.effect,
            ArtifactEffect::Upgrade { modifiers }
                if modifiers.iter().any(|modifier| {
                    modifier.stat == Stat::MaximumHealth
                        && modifier.operation == ModifierOperation::Add
                        && modifier.value >= 25.0
                })
        )
    {
        return Err("Field Kit is not a meaningful final-level artifact".to_owned());
    }
    for operator in OPERATOR_IDS {
        if catalog.available_for_operator(operator, 5).len() < 3 {
            return Err(format!(
                "{operator} lacks viable final-level equipment choices"
            ));
        }
    }
    Ok(())
}

pub fn run_level5_route(
    level: &Level,
    profile: &MovementProfile,
) -> Result<Level5RouteResult, Level5RouteError> {
    let compiled =
        CompiledLevel::compile(level).map_err(|error| Level5RouteError(error.to_string()))?;
    let mut movement = OperatorMovement::new(
        compiled.player_spawn,
        MovementParameters::from_profile(profile),
    );
    let mut encounter = Biome5Encounter::from_level(
        level,
        Biome5EnemyCatalog::load_embedded().map_err(|error| Level5RouteError(error.to_string()))?,
    )
    .map_err(|error| Level5RouteError(error.to_string()))?;
    let mut obstacle_jump = false;
    let mut jump_ticks = 0_u16;
    for tick in 1..=900 {
        let jump_pressed =
            if movement.character.grounded && !obstacle_jump && movement.character.body.min.x > 2.0
            {
                obstacle_jump = true;
                true
            } else {
                false
            };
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
            .map_err(|error| Level5RouteError(error.to_string()))?;
        if encounter.evacuated() {
            return Ok(Level5RouteResult {
                ticks: tick,
                artifacts: encounter.collected_artifacts().to_vec(),
            });
        }
    }
    Err(Level5RouteError(format!(
        "final route did not reach extraction; final player body is {:?}",
        movement.character.body
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level() -> Level {
        serde_json::from_str(include_str!("../content/biome5_level.json")).unwrap()
    }

    #[test]
    fn content_validates_final_enemies_checkpoint_and_artifact_choices() {
        validate_level5_content(&level()).unwrap();
        let mut missing_reward = level();
        missing_reward
            .interactives
            .retain(|interactive| interactive.id.0 != "pickup.field_kit");
        assert!(validate_level5_content(&missing_reward).is_err());
    }

    #[test]
    fn lowest_jump_operator_reaches_final_extraction_with_field_kit() {
        let result = run_level5_route(
            &level(),
            &crate::bombardier::TessaProfile::movement_profile(),
        )
        .unwrap();
        assert!(
            result
                .artifacts
                .contains(&Id("artifact.field_kit".to_owned()))
        );
    }
}
