use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use nomatod::combat::{
    CombatTarget, CombatWorld, DamagePacket, DamageSource, DamageTarget, EntityId, Team,
};
use nomatod::content::{
    Attack, Damage, DamageType, EnemyMovement, EnemyMovementKind, Projectile, VectorAppearance,
};
use nomatod::enemy_actor::{EnemyActor, EnemyBehavior};
use nomatod::enemy_ai::{AiEvent, AiParameters, AiState};
use nomatod::enemy_visual::{EnemyDebugDraw, draw_enemy};
use nomatod::health::{DamageOutcome, Health};
use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowState, run_game,
};
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Camera2, Fill, Paint, Scene, Transform2, VectorPath, VectorPoint,
};
use syringa_p::input::InputSnapshot;
use syringa_p::physics::{Aabb, Vec2};
use syringa_p::platform::PlatformWorld;
use syringa_p::time::Tick;

const DT: f32 = 1.0 / 60.0;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct RoomCounts {
    detected: u32,
    lost: u32,
    attacks: u32,
    deaths: u32,
}

#[derive(Clone)]
struct EnemyRoom {
    world: PlatformWorld,
    combat: CombatWorld,
    enemies: Vec<EnemyActor>,
    player_health: Health,
    tick: u64,
    counts: RoomCounts,
}

impl EnemyRoom {
    fn new() -> Self {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-10.0, 0.0), Vec2::new(10.0, 1.0)));
        world.add_one_way(Aabb::new(Vec2::new(-1.0, 3.0), Vec2::new(2.0, 3.2)));
        let combat = CombatWorld::new(world.collision().clone());
        let enemies = vec![
            enemy(
                10,
                EnemyMovementKind::Ground,
                Aabb::new(Vec2::new(-4.0, 1.0), Vec2::new(-3.1, 2.5)),
                false,
                2.0,
            ),
            enemy(
                11,
                EnemyMovementKind::Flying,
                Aabb::new(Vec2::new(0.0, 4.0), Vec2::new(1.0, 5.2)),
                true,
                3.0,
            ),
            enemy(
                12,
                EnemyMovementKind::Stationary,
                Aabb::new(Vec2::new(3.0, 1.0), Vec2::new(4.0, 2.8)),
                true,
                6.0,
            ),
        ];
        Self {
            world,
            combat,
            enemies,
            player_health: Health::new(1000, 10),
            tick: 0,
            counts: RoomCounts::default(),
        }
    }

    fn player_target() -> CombatTarget {
        CombatTarget {
            damage: DamageTarget::new(EntityId(1), Team::Player),
            body: Aabb::new(Vec2::new(-2.0, 1.0), Vec2::new(-1.15, 2.9)),
        }
    }

    fn player_visible(&self) -> bool {
        self.tick < 60 || (90..120).contains(&self.tick)
    }

    fn step(&mut self) {
        self.player_health.tick();
        if self.tick == 120 {
            for enemy in &mut self.enemies {
                let packet = DamagePacket::new(
                    DamageSource {
                        entity: EntityId(1),
                        team: Team::Player,
                    },
                    DamageType::Energy,
                    100.0,
                );
                if enemy.apply_damage(packet) == Ok(DamageOutcome::Died) {
                    self.counts.deaths += 1;
                }
            }
        }
        let alive = self.player_visible();
        let target = Self::player_target();
        for enemy in &mut self.enemies {
            for event in enemy.step(&self.world, &mut self.combat, target, alive, DT) {
                match event {
                    AiEvent::Detected { .. } => self.counts.detected += 1,
                    AiEvent::Lost => self.counts.lost += 1,
                    AiEvent::Attack { .. } => self.counts.attacks += 1,
                    _ => {}
                }
            }
        }
        self.combat.step(DT);
        for hit in self.combat.events() {
            hit.apply(&mut self.player_health);
        }
        self.tick += 1;
    }

    fn draw(&self, scene: &mut Scene) -> bool {
        scene.commands.clear();
        scene.clear = Color::rgba(0.043, 0.063, 0.094, 1.0);
        scene.camera = Camera2 {
            center: VectorPoint::new(0.0, 4.0),
            viewport: scene.camera.viewport,
            world_height: 12.0,
        };
        scene.draw(
            VectorPath::rectangle(VectorPoint::new(-10.0, 0.0), VectorPoint::new(10.0, 1.0)),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.192, 0.282, 0.361, 1.0),
            }),
        );
        scene.draw(
            VectorPath::rectangle(VectorPoint::new(-1.0, 3.0), VectorPoint::new(2.0, 3.2)),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.325, 0.384, 0.451, 1.0),
            }),
        );
        let player = Self::player_target().body;
        scene.draw(
            VectorPath::rectangle(
                VectorPoint::new(player.min.x, player.min.y),
                VectorPoint::new(player.max.x, player.max.y),
            ),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.333, 0.867, 0.878, 1.0),
            }),
        );
        for enemy in &self.enemies {
            draw_enemy(scene, enemy, EnemyDebugDraw::default());
        }
        scene
            .tessellate()
            .is_ok_and(|mesh| !mesh.vertices.is_empty() && !mesh.indices.is_empty())
    }

    fn signature(&self) -> (Vec<(AiState, Aabb, u32)>, RoomCounts, u32) {
        (
            self.enemies
                .iter()
                .map(|enemy| {
                    (
                        enemy.ai().state(),
                        enemy.body(),
                        enemy.ai().health().current,
                    )
                })
                .collect(),
            self.counts,
            self.player_health.current,
        )
    }
}

fn enemy(id: u64, kind: EnemyMovementKind, body: Aabb, projectile: bool, range: f32) -> EnemyActor {
    let projectile = projectile.then_some(Projectile {
        speed: 8.0,
        radius: 0.12,
        lifetime_ticks: 90,
        piercing: 0,
        appearance: VectorAppearance { shapes: Vec::new() },
    });
    EnemyActor::new(
        EntityId(id),
        body,
        30,
        AiParameters {
            detection_range: 12.0,
            field_of_view_degrees: 360.0,
            memory_ticks: 6,
            telegraph_ticks: 6,
            attack_ticks: 2,
            hurt_ticks: 2,
            invulnerability_ticks: 0,
            ..AiParameters::default()
        },
        EnemyBehavior {
            movement: EnemyMovement {
                kind,
                speed: 3.5,
                acceleration: 30.0,
                jump_speed: Some(10.0),
            },
            attack: Attack {
                name: format!("enemy.smoke.{id}.attack"),
                damage: Damage {
                    amount: 5.0,
                    kind: DamageType::Electric,
                },
                cooldown_ticks: 30,
                range,
                projectile,
            },
            patrol_radius: 1.5,
            gravity: 35.0,
            max_fall_speed: 20.0,
        },
    )
}

#[derive(Default)]
struct SmokeStats {
    presented: u32,
    updates: u64,
    counts: RoomCounts,
    meshes_valid: bool,
    telegraph_rendered: bool,
}

struct EnemySmoke {
    room: EnemyRoom,
    stats: Rc<RefCell<SmokeStats>>,
}

impl Game for EnemySmoke {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        if self.room.tick < 150 {
            self.room.step();
            let mut stats = self.stats.borrow_mut();
            stats.updates += 1;
            stats.counts = self.room.counts;
        }
        WindowAction::Continue
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        let valid = self.room.draw(frame.scene_mut());
        let mut stats = self.stats.borrow_mut();
        stats.meshes_valid |= valid;
        stats.telegraph_rendered |= valid
            && self
                .room
                .enemies
                .iter()
                .any(|enemy| enemy.ai().state() == AiState::Telegraph);
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        if event == PlatformEvent::FramePresented {
            let mut stats = self.stats.borrow_mut();
            stats.presented += 1;
            if (stats.presented >= 90 && stats.updates >= 150) || stats.presented >= 600 {
                return WindowAction::Exit;
            }
        }
        WindowAction::Continue
    }
}

fn frame_schedule_signature(schedule: &[u8]) -> (Vec<(AiState, Aabb, u32)>, RoomCounts, u32) {
    let mut room = EnemyRoom::new();
    let mut scene = Scene::new(
        Color::rgba(0.0, 0.0, 0.0, 1.0),
        Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(960.0, 540.0),
            world_height: 12.0,
        },
    );
    for tick in 0..150 {
        room.step();
        for _ in 0..schedule[tick % schedule.len()] {
            assert!(room.draw(&mut scene));
        }
    }
    room.signature()
}

pub fn run() -> ExitCode {
    let sparse = frame_schedule_signature(&[0, 1, 0, 2]);
    let dense = frame_schedule_signature(&[3, 1, 2, 0, 1]);
    let frame_rate_independent = sparse == dense
        && sparse.1.detected >= 6
        && sparse.1.lost >= 3
        && sparse.1.attacks >= 3
        && sparse.1.deaths == 3;
    if !frame_rate_independent {
        eprintln!("Enemy smoke fixed-tick invariant failed: {:?}", sparse.1);
        return ExitCode::FAILURE;
    }

    let stats = Rc::new(RefCell::new(SmokeStats::default()));
    let game = EnemySmoke {
        room: EnemyRoom::new(),
        stats: Rc::clone(&stats),
    };
    let config = EngineConfig {
        window: WindowConfig {
            title: "Nomatod enemy smoke".to_owned(),
            ..WindowConfig::default()
        },
        ..EngineConfig::default()
    };
    let result = run_game(config, game);
    let stats = stats.borrow();
    let passed = stats.meshes_valid
        && stats.telegraph_rendered
        && stats.updates >= 150
        && stats.counts.detected >= 6
        && stats.counts.lost >= 3
        && stats.counts.attacks >= 3
        && stats.counts.deaths == 3;
    match result {
        Ok(()) if passed => {
            println!(
                "Enemy smoke passed: ground/flying/stationary, detect/lose/attack/death, frame-rate independent, {} attacks",
                stats.counts.attacks
            );
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!(
                "Enemy smoke invariant failed: updates={}, presents={}, counts={:?}",
                stats.updates, stats.presented, stats.counts
            );
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
