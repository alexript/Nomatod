use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use nomatod::content::{
    Briefing, Id, InteractiveKind, InteractiveObject, Level, Rect, TriggerZone, Vec2,
};
use nomatod::controls::{Action, ControlSettings};
use nomatod::health::{ContactDamage, DamageOutcome, LevelSession, PlayerLife};
use nomatod::interaction_visual::draw_interactions;
use nomatod::interactions::{InteractionEvent, WorldInteractions};
use nomatod::movement::MovementParameters;
use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowState, run_game,
};
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Fill, Paint, Transform2, VectorPath, VectorPoint};
use syringa_p::input::{ButtonState, Input, InputSnapshot};
use syringa_p::physics::{Aabb, Vec2 as PhysicsVec2};
use syringa_p::platform::PlatformWorld;
use syringa_p::time::Tick;

#[derive(Default)]
struct SmokeStats {
    presented: u32,
    updates: u64,
    pickups: u32,
    checkpoints: u32,
    door_opens: u32,
    boss_entries: u32,
    evacuations: u32,
    deaths: u32,
    respawns: u32,
    retries: u32,
    checkpoint_respawn_verified: bool,
    persistent_pickup_verified: bool,
    retry_reset_verified: bool,
    meshes_valid: bool,
    markers_rendered: bool,
}

struct InteractionSmoke {
    world: PlatformWorld,
    interactions: WorldInteractions,
    session: LevelSession,
    controls: ControlSettings,
    tick: u64,
    stats: Rc<RefCell<SmokeStats>>,
}

impl InteractionSmoke {
    fn new(stats: Rc<RefCell<SmokeStats>>) -> Self {
        let level = test_level();
        let mut world = PlatformWorld::new();
        world.collision_mut().add_solid(Aabb::new(
            PhysicsVec2::new(-2.0, -1.0),
            PhysicsVec2::new(12.0, 0.0),
        ));
        let interactions = WorldInteractions::from_level(&level, &mut world);
        let session = LevelSession::new(
            Aabb::new(PhysicsVec2::new(0.0, 0.0), PhysicsVec2::new(0.85, 1.9)),
            MovementParameters::default(),
            100,
            0,
            -20.0,
        );
        Self {
            world,
            interactions,
            session,
            controls: ControlSettings::default(),
            tick: 0,
            stats,
        }
    }
}

impl Game for InteractionSmoke {
    fn update(&mut self, _tick: Tick, input: &InputSnapshot) -> WindowAction {
        self.session.tick();
        match self.tick {
            40 => {
                let outcome = self.session.apply_contact_damage(
                    ContactDamage {
                        amount: 100,
                        knockback: PhysicsVec2::ZERO,
                    },
                    0.0,
                );
                if outcome == DamageOutcome::Died {
                    self.stats.borrow_mut().deaths += 1;
                }
            }
            45 => {
                self.interactions.reset_after_death(&mut self.world);
                let persistent = self
                    .interactions
                    .collected_artifacts()
                    .contains(&Id("artifact.test".to_owned()));
                if self.session.respawn() {
                    let mut stats = self.stats.borrow_mut();
                    stats.respawns += 1;
                    stats.persistent_pickup_verified = persistent;
                    stats.checkpoint_respawn_verified =
                        self.session.movement.character.body.min.x == 2.0;
                }
            }
            55 => {
                self.session.movement.character.body =
                    Aabb::new(PhysicsVec2::new(0.0, 0.0), PhysicsVec2::new(0.85, 1.9));
            }
            80 | 140 => {
                self.session.movement.character.body =
                    Aabb::new(PhysicsVec2::new(8.0, 0.0), PhysicsVec2::new(8.85, 1.9));
            }
            100 => {
                self.session.restart_attempt();
                self.interactions.restart(&mut self.world);
                let mut stats = self.stats.borrow_mut();
                stats.retries += 1;
                stats.retry_reset_verified = self.interactions.collected_artifacts().is_empty()
                    && self.interactions.checkpoint().is_none()
                    && !self
                        .interactions
                        .object(&Id("door.test".to_owned()))
                        .unwrap()
                        .open;
            }
            _ => {}
        }
        let interact = matches!(self.tick, 10 | 60 | 120)
            || self.controls.action_state(Action::Interact, input) == ButtonState::JustPressed;
        let alive = self.session.life == PlayerLife::Alive;
        let events = self.interactions.step(
            &mut self.world,
            self.session.movement.character.body,
            alive,
            interact,
        );
        for event in events {
            match event {
                InteractionEvent::PickedUp { artifact_id, .. } => {
                    self.session
                        .runtime
                        .collected_artifacts
                        .insert(artifact_id.clone());
                    self.stats.borrow_mut().pickups += 1;
                }
                InteractionEvent::CheckpointReached(checkpoint) => {
                    self.session.activate_checkpoint(checkpoint.clone());
                    self.stats.borrow_mut().checkpoints += 1;
                }
                InteractionEvent::DoorChanged { open: true, .. } => {
                    self.stats.borrow_mut().door_opens += 1;
                }
                InteractionEvent::BossEntered { .. } => {
                    self.stats.borrow_mut().boss_entries += 1;
                }
                InteractionEvent::Evacuated(_) => {
                    self.stats.borrow_mut().evacuations += 1;
                }
                _ => {}
            }
        }
        self.tick += 1;
        self.stats.borrow_mut().updates += 1;
        WindowAction::Continue
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        let scene = frame.scene_mut();
        scene.clear = Color::rgba(0.043, 0.063, 0.094, 1.0);
        scene.camera.center = VectorPoint::new(4.0, 3.0);
        scene.camera.world_height = 12.0;
        scene.draw(
            VectorPath::rectangle(VectorPoint::new(-2.0, -1.0), VectorPoint::new(12.0, 0.0)),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.192, 0.282, 0.361, 1.0),
            }),
        );
        draw_interactions(scene, &self.interactions);
        let body = self.session.movement.character.body;
        scene.draw(
            VectorPath::rectangle(
                VectorPoint::new(body.min.x, body.min.y),
                VectorPoint::new(body.max.x, body.max.y),
            ),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.333, 0.867, 0.878, 1.0),
            }),
        );
        let valid = scene
            .tessellate()
            .is_ok_and(|mesh| !mesh.indices.is_empty());
        let mut stats = self.stats.borrow_mut();
        stats.meshes_valid |= valid;
        stats.markers_rendered |= valid && scene.commands.len() >= 8;
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        if event == PlatformEvent::FramePresented {
            let mut stats = self.stats.borrow_mut();
            stats.presented += 1;
            if (stats.presented >= 90 && stats.updates >= 180) || stats.presented >= 600 {
                return WindowAction::Exit;
            }
        }
        WindowAction::Continue
    }
}

fn test_level() -> Level {
    Level {
        id: Id("level.interaction.smoke".to_owned()),
        order: 1,
        title: "level.interaction.smoke".to_owned(),
        briefing: Briefing {
            summary: "level.interaction.smoke".to_owned(),
            intel: Vec::new(),
        },
        music_id: Id("music.test".to_owned()),
        bounds: Rect {
            min: Vec2 { x: -2.0, y: -1.0 },
            max: Vec2 { x: 12.0, y: 10.0 },
        },
        player_spawn: Vec2 { x: 0.0, y: 0.0 },
        visual_layers: Vec::new(),
        geometry: Vec::new(),
        spawns: Vec::new(),
        extraction: zone(8.0),
        interactives: vec![
            object(
                "trigger.test",
                0.0,
                InteractiveKind::Trigger {
                    message: "interaction.smoke.trigger".to_owned(),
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
                    spawn: Vec2 { x: 2.0, y: 0.0 },
                },
            ),
            object(
                "boss.test",
                0.0,
                InteractiveKind::BossZone {
                    boss_id: Id("enemy.boss".to_owned()),
                },
            ),
            object(
                "door.test",
                5.0,
                InteractiveKind::Door {
                    initially_open: false,
                },
            ),
        ],
        rewards: Vec::new(),
    }
}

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

fn verify_real_input() -> Result<(), String> {
    let level = test_level();
    let mut world = PlatformWorld::new();
    let mut interactions = WorldInteractions::from_level(&level, &mut world);
    let controls = ControlSettings::default();
    let mut input = Input::new();
    let key = controls.bindings[&Action::Interact].keyboard[0];
    input.set_key(key, true);
    let snapshot = input.snapshot();
    let pressed = controls.action_state(Action::Interact, &snapshot) == ButtonState::JustPressed;
    interactions.step(
        &mut world,
        Aabb::new(PhysicsVec2::new(0.0, 0.0), PhysicsVec2::new(0.85, 1.9)),
        true,
        pressed,
    );
    input.set_key(key, false);
    input.snapshot();
    if pressed
        && interactions
            .object(&Id("door.test".to_owned()))
            .unwrap()
            .open
    {
        Ok(())
    } else {
        Err("Interact binding did not open the data-driven door".to_owned())
    }
}

pub fn run() -> ExitCode {
    if let Err(error) = verify_real_input() {
        eprintln!("Interaction smoke input failed: {error}");
        return ExitCode::FAILURE;
    }
    let stats = Rc::new(RefCell::new(SmokeStats::default()));
    let game = InteractionSmoke::new(Rc::clone(&stats));
    let config = EngineConfig {
        window: WindowConfig {
            title: "Nomatod interaction smoke".to_owned(),
            ..WindowConfig::default()
        },
        ..EngineConfig::default()
    };
    let result = run_game(config, game);
    let stats = stats.borrow();
    let passed = stats.updates >= 180
        && stats.pickups >= 2
        && stats.checkpoints >= 2
        && stats.door_opens >= 3
        && stats.boss_entries >= 3
        && stats.evacuations >= 2
        && stats.deaths == 1
        && stats.respawns == 1
        && stats.retries == 1
        && stats.checkpoint_respawn_verified
        && stats.persistent_pickup_verified
        && stats.retry_reset_verified
        && stats.meshes_valid
        && stats.markers_rendered;
    match result {
        Ok(()) if passed => {
            println!(
                "Interaction smoke passed: real Interact input, pickup/door/checkpoint/boss/extraction, death/respawn/retry, {} pickups",
                stats.pickups
            );
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!(
                "Interaction smoke invariant failed: updates={}, pickups={}, checkpoints={}, doors={}, bosses={}, evac={}, death/respawn/retry={}/{}/{}",
                stats.updates,
                stats.pickups,
                stats.checkpoints,
                stats.door_opens,
                stats.boss_entries,
                stats.evacuations,
                stats.deaths,
                stats.respawns,
                stats.retries
            );
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
