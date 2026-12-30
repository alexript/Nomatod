use std::collections::BTreeSet;

use crate::biome1_enemies::{Biome1EnemyKind, validate_biome1_levels};
use crate::content::{ArtifactCatalog, InteractiveKind, Level};
use crate::level1_visual::{Level1RouteError, validate_level1_route};

pub fn validate_level1_content(level: &Level) -> Result<(), Level1RouteError> {
    validate_level1_route(level)?;
    validate_biome1_levels(std::slice::from_ref(level))
        .map_err(|error| Level1RouteError(error.to_string()))?;
    let unique: BTreeSet<_> = level
        .spawns
        .iter()
        .filter_map(|spawn| Biome1EnemyKind::from_id(&spawn.enemy_id))
        .collect();
    if unique.len() != 4 {
        return Err(Level1RouteError(
            "level 1 needs four unique biome archetypes".to_owned(),
        ));
    }
    let common: BTreeSet<_> = level
        .spawns
        .iter()
        .map(|spawn| &spawn.enemy_id)
        .filter(|id| Biome1EnemyKind::from_id(id).is_none())
        .collect();
    if common.len() > 2 {
        return Err(Level1RouteError(
            "level 1 allows at most two common enemy types".to_owned(),
        ));
    }
    let pickups: Vec<_> = level
        .interactives
        .iter()
        .filter_map(|interactive| match &interactive.kind {
            InteractiveKind::Pickup { artifact_id } => Some(artifact_id),
            _ => None,
        })
        .collect();
    if pickups.len() != 1 || !level.rewards.contains(pickups[0]) {
        return Err(Level1RouteError(
            "level 1 needs one pickup matching its declared reward".to_owned(),
        ));
    }
    if !level
        .interactives
        .iter()
        .any(|interactive| matches!(interactive.kind, InteractiveKind::Checkpoint { .. }))
    {
        return Err(Level1RouteError("level 1 needs a checkpoint".to_owned()));
    }
    let catalog =
        ArtifactCatalog::load_embedded().map_err(|error| Level1RouteError(error.to_string()))?;
    if catalog.power_budget(1) <= 0.0
        || !catalog
            .artifacts
            .iter()
            .any(|artifact| artifact.id == *pickups[0] && artifact.quality <= 2)
    {
        return Err(Level1RouteError(
            "level 1 reward is outside the tutorial artifact budget".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use syringa_p::physics::{Aabb, Vec2};

    use crate::biome1_enemies::Biome1EnemyKind;
    use crate::health::PlayerLife;
    use crate::vertical_slice::{VerticalSliceEvent, VerticalSliceInput, VerticalSliceRoom};

    use super::*;

    fn level() -> Level {
        serde_json::from_str(include_str!("../content/vertical_slice.json")).unwrap()
    }

    #[test]
    fn full_content_validator_checks_enemy_pickup_checkpoint_and_reward_links() {
        validate_level1_content(&level()).unwrap();
        let mut missing_checkpoint = level();
        missing_checkpoint
            .interactives
            .retain(|interactive| !matches!(interactive.kind, InteractiveKind::Checkpoint { .. }));
        assert!(
            validate_level1_content(&missing_checkpoint)
                .unwrap_err()
                .0
                .contains("checkpoint")
        );
        let mut wrong_reward = level();
        wrong_reward.rewards.clear();
        assert!(validate_level1_content(&wrong_reward).is_err());
    }

    #[test]
    fn unified_runtime_shares_projectiles_checkpoint_retry_and_extraction() {
        let mut room = VerticalSliceRoom::load_level1().unwrap();
        let pouncer = room
            .biome1()
            .unwrap()
            .enemy(Biome1EnemyKind::Pouncer)
            .unwrap();
        assert_eq!(pouncer.actor().ai().health().current, 32);
        room.session_mut().movement.character.body =
            Aabb::new(Vec2::new(7.0, 1.0), Vec2::new(7.85, 2.9));
        room.step(VerticalSliceInput {
            fire: true,
            ..VerticalSliceInput::default()
        })
        .unwrap();
        assert!(
            room.biome1()
                .unwrap()
                .enemy(Biome1EnemyKind::Pouncer)
                .unwrap()
                .actor()
                .ai()
                .health()
                .current
                < 32
        );

        room.session_mut().movement.character.body =
            Aabb::new(Vec2::new(9.1, 1.0), Vec2::new(9.95, 2.9));
        room.step(VerticalSliceInput::default()).unwrap();
        assert!(
            room.events()
                .contains(&VerticalSliceEvent::ArtifactPickedUp(crate::content::Id(
                    "artifact.stabilizer".to_owned()
                )))
        );
        room.session_mut().movement.character.body =
            Aabb::new(Vec2::new(14.1, 1.0), Vec2::new(14.95, 2.9));
        room.step(VerticalSliceInput::default()).unwrap();
        assert!(
            room.events()
                .contains(&VerticalSliceEvent::CheckpointActivated(
                    crate::content::Id("checkpoint.mid".to_owned())
                ))
        );
        assert_eq!(room.session().checkpoint.id.0, "checkpoint.mid");

        room.restart_attempt().unwrap();
        assert_eq!(room.session().attempts, 2);
        assert_eq!(room.session().checkpoint.id.0, "checkpoint.start");
        assert!(room.session().runtime.collected_artifacts.is_empty());
        assert_eq!(
            room.biome1()
                .unwrap()
                .enemy(Biome1EnemyKind::Pouncer)
                .unwrap()
                .actor()
                .ai()
                .health()
                .current,
            32
        );
        assert_eq!(room.session().life, PlayerLife::Alive);

        room.session_mut().movement.character.body =
            Aabb::new(Vec2::new(21.1, 1.0), Vec2::new(21.95, 2.9));
        room.step(VerticalSliceInput::default()).unwrap();
        assert!(room.evacuated());
    }
}
