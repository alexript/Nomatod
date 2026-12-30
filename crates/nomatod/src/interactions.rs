use std::collections::{BTreeMap, BTreeSet};

use syringa_p::physics::{Aabb, ColliderId, Vec2 as PhysicsVec2};
use syringa_p::platform::PlatformWorld;

use crate::content::{Id, InteractiveKind, InteractiveObject, Level, Rect, TextKey, TriggerZone};
use crate::health::Checkpoint;

#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeInteractiveKind {
    Content(InteractiveKind),
    Extraction,
}

#[derive(Debug, Clone)]
pub struct InteractiveState {
    pub id: Id,
    pub zone: TriggerZone,
    pub kind: RuntimeInteractiveKind,
    pub inside: bool,
    pub collected: bool,
    pub open: bool,
    pub door_collider: Option<ColliderId>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InteractionEvent {
    Entered(Id),
    Exited(Id),
    Triggered { id: Id, message: TextKey },
    PickedUp { id: Id, artifact_id: Id },
    DoorChanged { id: Id, open: bool },
    CheckpointReached(Checkpoint),
    BossEntered { id: Id, boss_id: Id },
    BossExited { id: Id, boss_id: Id },
    Evacuated(Id),
}

#[derive(Debug, Clone)]
pub struct WorldInteractions {
    objects: BTreeMap<Id, InteractiveState>,
    events: Vec<InteractionEvent>,
    collected_artifacts: BTreeSet<Id>,
    checkpoint: Option<Checkpoint>,
    evacuated: bool,
}

impl WorldInteractions {
    pub fn from_level(level: &Level, world: &mut PlatformWorld) -> Self {
        let extraction = InteractiveState {
            id: Id("extraction".to_owned()),
            zone: level.extraction.clone(),
            kind: RuntimeInteractiveKind::Extraction,
            inside: false,
            collected: false,
            open: false,
            door_collider: None,
        };
        let mut objects = BTreeMap::new();
        objects.insert(extraction.id.clone(), extraction);
        for definition in &level.interactives {
            let state = make_state(definition, world);
            objects.insert(state.id.clone(), state);
        }
        Self {
            objects,
            events: Vec::new(),
            collected_artifacts: BTreeSet::new(),
            checkpoint: None,
            evacuated: false,
        }
    }

    pub fn step(
        &mut self,
        world: &mut PlatformWorld,
        player: Aabb,
        player_alive: bool,
        interact_pressed: bool,
    ) -> &[InteractionEvent] {
        self.events.clear();
        if !player_alive {
            return &self.events;
        }
        let mut door_targets = Vec::new();
        for state in self.objects.values_mut() {
            let overlap = player.overlaps(rect_to_aabb(state.zone.bounds));
            if overlap && !state.inside {
                self.events
                    .push(InteractionEvent::Entered(state.id.clone()));
            } else if !overlap && state.inside {
                self.events.push(InteractionEvent::Exited(state.id.clone()));
                if let RuntimeInteractiveKind::Content(InteractiveKind::BossZone { boss_id }) =
                    &state.kind
                {
                    self.events.push(InteractionEvent::BossExited {
                        id: state.id.clone(),
                        boss_id: boss_id.clone(),
                    });
                }
            }
            let entered = overlap && !state.inside;
            state.inside = overlap;
            if !entered && !(overlap && interact_pressed) {
                continue;
            }
            match &state.kind {
                RuntimeInteractiveKind::Content(InteractiveKind::Trigger { message, targets })
                    if overlap && interact_pressed =>
                {
                    self.events.push(InteractionEvent::Triggered {
                        id: state.id.clone(),
                        message: message.clone(),
                    });
                    door_targets.extend(targets.iter().cloned());
                }
                RuntimeInteractiveKind::Content(InteractiveKind::Pickup { artifact_id })
                    if entered && !state.collected =>
                {
                    state.collected = true;
                    self.collected_artifacts.insert(artifact_id.clone());
                    self.events.push(InteractionEvent::PickedUp {
                        id: state.id.clone(),
                        artifact_id: artifact_id.clone(),
                    });
                }
                RuntimeInteractiveKind::Content(InteractiveKind::Checkpoint { spawn })
                    if entered =>
                {
                    let checkpoint = Checkpoint {
                        id: state.id.clone(),
                        spawn: Aabb::new(
                            PhysicsVec2::new(spawn.x, spawn.y),
                            PhysicsVec2::new(spawn.x + 0.85, spawn.y + 1.9),
                        ),
                    };
                    self.checkpoint = Some(checkpoint.clone());
                    self.events
                        .push(InteractionEvent::CheckpointReached(checkpoint));
                }
                RuntimeInteractiveKind::Content(InteractiveKind::BossZone { boss_id })
                    if entered =>
                {
                    self.events.push(InteractionEvent::BossEntered {
                        id: state.id.clone(),
                        boss_id: boss_id.clone(),
                    });
                }
                RuntimeInteractiveKind::Extraction if entered => {
                    self.evacuated = true;
                    self.events
                        .push(InteractionEvent::Evacuated(state.id.clone()));
                }
                _ => {}
            }
        }
        for target in door_targets {
            if let Some(open) = self.door_open(&target) {
                self.set_door_open(world, &target, !open);
            }
        }
        &self.events
    }

    pub fn set_door_open(&mut self, world: &mut PlatformWorld, id: &Id, open: bool) -> bool {
        let Some(state) = self.objects.get_mut(id) else {
            return false;
        };
        let Some(collider) = state.door_collider else {
            return false;
        };
        if state.open == open {
            return true;
        }
        state.open = open;
        world.collision_mut().set_solid_enabled(collider, !open);
        self.events.push(InteractionEvent::DoorChanged {
            id: id.clone(),
            open,
        });
        true
    }

    pub fn reset_after_death(&mut self, world: &mut PlatformWorld) {
        self.events.clear();
        self.evacuated = false;
        for state in self.objects.values_mut() {
            state.inside = false;
            if let RuntimeInteractiveKind::Content(InteractiveKind::Door { initially_open }) =
                &state.kind
            {
                state.open = *initially_open;
                if let Some(collider) = state.door_collider {
                    world
                        .collision_mut()
                        .set_solid_enabled(collider, !initially_open);
                }
            }
        }
    }

    pub fn restart(&mut self, world: &mut PlatformWorld) {
        self.reset_after_death(world);
        self.checkpoint = None;
        self.collected_artifacts.clear();
        for state in self.objects.values_mut() {
            state.collected = false;
        }
    }

    pub fn objects(&self) -> impl Iterator<Item = &InteractiveState> {
        self.objects.values()
    }

    pub fn object(&self, id: &Id) -> Option<&InteractiveState> {
        self.objects.get(id)
    }

    pub fn events(&self) -> &[InteractionEvent] {
        &self.events
    }

    pub fn collected_artifacts(&self) -> &BTreeSet<Id> {
        &self.collected_artifacts
    }

    pub fn checkpoint(&self) -> Option<&Checkpoint> {
        self.checkpoint.as_ref()
    }

    pub fn evacuated(&self) -> bool {
        self.evacuated
    }

    fn door_open(&self, id: &Id) -> Option<bool> {
        self.objects
            .get(id)
            .filter(|state| state.door_collider.is_some())
            .map(|state| state.open)
    }
}

fn make_state(definition: &InteractiveObject, world: &mut PlatformWorld) -> InteractiveState {
    let door_collider = if matches!(definition.kind, InteractiveKind::Door { .. }) {
        Some(
            world
                .collision_mut()
                .add_solid(rect_to_aabb(definition.zone.bounds)),
        )
    } else {
        None
    };
    let open = match definition.kind {
        InteractiveKind::Door { initially_open } => initially_open,
        _ => false,
    };
    if let Some(collider) = door_collider {
        world.collision_mut().set_solid_enabled(collider, !open);
    }
    InteractiveState {
        id: definition.id.clone(),
        zone: definition.zone.clone(),
        kind: RuntimeInteractiveKind::Content(definition.kind.clone()),
        inside: false,
        collected: false,
        open,
        door_collider,
    }
}

fn rect_to_aabb(rect: Rect) -> Aabb {
    Aabb::new(
        PhysicsVec2::new(rect.min.x, rect.min.y),
        PhysicsVec2::new(rect.max.x, rect.max.y),
    )
}

#[cfg(test)]
mod tests {
    use crate::content::{Briefing, Vec2};

    use super::*;

    fn zone(x: f32) -> TriggerZone {
        TriggerZone {
            bounds: Rect {
                min: Vec2 { x, y: 0.0 },
                max: Vec2 { x: x + 1.0, y: 2.0 },
            },
        }
    }

    fn object(id: &str, x: f32, kind: InteractiveKind) -> InteractiveObject {
        InteractiveObject {
            id: Id(id.to_owned()),
            zone: zone(x),
            kind,
        }
    }

    fn level() -> Level {
        Level {
            id: Id("level.test".to_owned()),
            order: 1,
            title: "level.test".to_owned(),
            briefing: Briefing {
                summary: "level.test".to_owned(),
                intel: Vec::new(),
            },
            music_id: Id("music.test".to_owned()),
            bounds: Rect {
                min: Vec2 { x: 0.0, y: 0.0 },
                max: Vec2 { x: 20.0, y: 10.0 },
            },
            player_spawn: Vec2 { x: 0.0, y: 0.0 },
            visual_layers: Vec::new(),
            geometry: Vec::new(),
            spawns: Vec::new(),
            extraction: zone(18.0),
            interactives: vec![
                object(
                    "door.test",
                    5.0,
                    InteractiveKind::Door {
                        initially_open: false,
                    },
                ),
                object(
                    "trigger.test",
                    0.0,
                    InteractiveKind::Trigger {
                        message: "interaction.test".to_owned(),
                        targets: vec![Id("door.test".to_owned())],
                    },
                ),
                object(
                    "pickup.test",
                    0.0,
                    InteractiveKind::Pickup {
                        artifact_id: Id("artifact.test".to_owned()),
                    },
                ),
                object(
                    "checkpoint.test",
                    0.0,
                    InteractiveKind::Checkpoint {
                        spawn: Vec2 { x: 2.0, y: 1.0 },
                    },
                ),
                object(
                    "boss.test",
                    0.0,
                    InteractiveKind::BossZone {
                        boss_id: Id("enemy.boss".to_owned()),
                    },
                ),
            ],
            rewards: Vec::new(),
        }
    }

    fn player(x: f32) -> Aabb {
        Aabb::new(PhysicsVec2::new(x, 0.0), PhysicsVec2::new(x + 0.85, 1.9))
    }

    #[test]
    fn data_driven_objects_emit_events_and_open_real_door_collider() {
        let level = level();
        let mut world = PlatformWorld::new();
        let mut interactions = WorldInteractions::from_level(&level, &mut world);
        let events = interactions.step(&mut world, player(0.0), true, false);
        assert!(
            events
                .iter()
                .any(|event| matches!(event, InteractionEvent::PickedUp { .. }))
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, InteractionEvent::CheckpointReached(_)))
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, InteractionEvent::BossEntered { .. }))
        );
        assert!(!interactions.evacuated());
        let events = interactions.step(&mut world, player(0.0), true, true);
        assert!(
            events
                .iter()
                .any(|event| matches!(event, InteractionEvent::Triggered { .. }))
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, InteractionEvent::DoorChanged { open: true, .. }))
        );
        let door = interactions.object(&Id("door.test".to_owned())).unwrap();
        assert!(!world.collision().solid_enabled(door.door_collider.unwrap()));
        assert_eq!(
            world
                .collision()
                .move_body(player(4.0), PhysicsVec2::new(3.0, 0.0))
                .body
                .min
                .x,
            7.0
        );
    }

    #[test]
    fn exit_and_extraction_are_emitted_once_per_entry() {
        let level = level();
        let mut world = PlatformWorld::new();
        let mut interactions = WorldInteractions::from_level(&level, &mut world);
        interactions.step(&mut world, player(0.0), true, false);
        let events = interactions.step(&mut world, player(10.0), true, false);
        assert!(
            events
                .iter()
                .any(|event| matches!(event, InteractionEvent::BossExited { .. }))
        );
        let events = interactions.step(&mut world, player(18.0), true, false);
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, InteractionEvent::Evacuated(_)))
                .count(),
            1
        );
        let events = interactions.step(&mut world, player(18.0), true, false);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, InteractionEvent::Evacuated(_)))
        );
        assert!(interactions.evacuated());
    }

    #[test]
    fn respawn_preserves_pickup_and_checkpoint_but_resets_transient_objects() {
        let level = level();
        let mut world = PlatformWorld::new();
        let mut interactions = WorldInteractions::from_level(&level, &mut world);
        interactions.step(&mut world, player(0.0), true, true);
        interactions.step(&mut world, player(18.0), true, false);
        interactions.reset_after_death(&mut world);
        assert!(
            interactions
                .collected_artifacts()
                .contains(&Id("artifact.test".to_owned()))
        );
        assert!(interactions.checkpoint().is_some());
        assert!(!interactions.evacuated());
        assert!(
            !interactions
                .object(&Id("door.test".to_owned()))
                .unwrap()
                .open
        );
        let events = interactions.step(&mut world, player(0.0), true, false);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, InteractionEvent::PickedUp { .. }))
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, InteractionEvent::BossEntered { .. }))
        );
        interactions.restart(&mut world);
        assert!(interactions.collected_artifacts().is_empty());
        assert!(interactions.checkpoint().is_none());
        assert!(
            !interactions
                .object(&Id("pickup.test".to_owned()))
                .unwrap()
                .collected
        );
    }

    #[test]
    fn dead_player_cannot_activate_objects() {
        let level = level();
        let mut world = PlatformWorld::new();
        let mut interactions = WorldInteractions::from_level(&level, &mut world);
        assert!(
            interactions
                .step(&mut world, player(0.0), false, true)
                .is_empty()
        );
        assert!(interactions.collected_artifacts().is_empty());
        assert!(interactions.checkpoint().is_none());
    }
}
