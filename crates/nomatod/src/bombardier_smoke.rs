use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use nomatod::bombardier::{BombardierCombat, BombardierEvent, BombardierInput, TessaProfile};
use nomatod::bombardier_visual::TessaVisual;
use nomatod::character_animation::{CharacterVisualState, OperatorAnimationProfile};
use nomatod::combat::{CombatTarget, CombatWorld, DamageSource, DamageTarget, EntityId, Team};
use nomatod::content::GaitStyle;
use nomatod::localization::Localizer;
use nomatod::movement::{MovementInput, OperatorMovement};
use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowState, run_game,
};
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Fill, Paint, Transform2, VectorPath, VectorPoint};
use syringa_p::input::InputSnapshot;
use syringa_p::physics::{Aabb, CollisionWorld, Vec2};
use syringa_p::platform::PlatformWorld;
use syringa_p::time::Tick;

#[derive(Default)]
struct SmokeStats {
    presented: u32,
    updates: u64,
    explosions: u32,
    group_hits: u32,
    cluster_seen: bool,
    ammo_spent: bool,
    room_completed: bool,
    meshes_valid: bool,
}

struct BombardierSmoke {
    world: PlatformWorld,
    combat_world: CombatWorld,
    movement: OperatorMovement,
    combat: BombardierCombat,
    visual: TessaVisual,
    tick: u64,
    stats: Rc<RefCell<SmokeStats>>,
}

impl BombardierSmoke {
    fn new(stats: Rc<RefCell<SmokeStats>>) -> Self {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-5.0, 0.0), Vec2::new(35.0, 1.0)));
        let mut combat_world = CombatWorld::new(world.collision().clone());
        for (id, x) in [(2, 5.5), (3, 5.5)] {
            combat_world.insert_target(CombatTarget {
                damage: DamageTarget::new(EntityId(id), Team::Enemy),
                body: Aabb::new(Vec2::new(x, 1.0), Vec2::new(x + 1.0, 3.0)),
            });
        }
        Self {
            world,
            combat_world,
            movement: OperatorMovement::new(
                Aabb::new(Vec2::new(0.0, 1.0), Vec2::new(0.85, 2.9)),
                TessaProfile::movement_parameters(),
            ),
            combat: BombardierCombat::new(),
            visual: TessaVisual::new(),
            tick: 0,
            stats,
        }
    }
}

impl Game for BombardierSmoke {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        let body = self.movement.character.body;
        let origin = Vec2::new(body.max.x, (body.min.y + body.max.y) * 0.5);
        let events = self.combat.tick(
            &mut self.combat_world,
            origin,
            BombardierInput {
                fire: self.tick == 0,
                special_pressed: self.tick == 100,
            },
            DamageSource {
                entity: EntityId(1),
                team: Team::Player,
            },
        );
        for event in events {
            match event {
                BombardierEvent::Exploded { .. } => self.stats.borrow_mut().explosions += 1,
                BombardierEvent::ClusterLaunched => self.stats.borrow_mut().cluster_seen = true,
                _ => {}
            }
        }
        let move_x = if body.min.x < 28.0 { 1.0 } else { 0.0 };
        self.movement.step(
            &self.world,
            MovementInput {
                move_x,
                ..MovementInput::default()
            },
            1.0 / 60.0,
        );
        self.visual.update(CharacterVisualState {
            speed: self.movement.character.velocity.x,
            grounded: self.movement.character.grounded,
            attacking: self.tick == 1 || self.tick == 100,
            hit: false,
        });
        self.visual.step();
        self.combat_world.step(1.0 / 60.0);
        self.tick += 1;
        let mut stats = self.stats.borrow_mut();
        stats.updates += 1;
        stats.group_hits += self
            .combat_world
            .events()
            .iter()
            .filter(|event| event.raw_amount == 35.0)
            .count() as u32;
        stats.ammo_spent |= self.combat.ammo() < BombardierCombat::MAX_AMMO;
        stats.room_completed |= self.movement.character.body.min.x >= 28.0;
        WindowAction::Continue
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        let scene = frame.scene_mut();
        scene.clear = Color::rgba(0.043, 0.063, 0.094, 1.0);
        scene.camera.center = VectorPoint::new(14.0, 4.0);
        scene.camera.world_height = 12.0;
        scene.draw(
            VectorPath::rectangle(VectorPoint::new(-5.0, 0.0), VectorPoint::new(35.0, 1.0)),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.192, 0.282, 0.361, 1.0),
            }),
        );
        for x in [5.0, 5.5] {
            scene.draw(
                VectorPath::rectangle(VectorPoint::new(x, 1.0), VectorPoint::new(x + 1.0, 3.0)),
                Transform2::IDENTITY,
                Paint::Fill(Fill {
                    color: Color::rgba(1.0, 0.349, 0.392, 1.0),
                }),
            );
        }
        let body = self.movement.character.body;
        self.visual.draw(
            scene,
            Transform2 {
                translation: VectorPoint::new(body.min.x, body.min.y),
                scale: VectorPoint::new(1.0, 1.9),
                ..Transform2::IDENTITY
            },
        );
        for position in self.combat.shell_positions() {
            scene.draw(
                VectorPath::circle(VectorPoint::new(position.x, position.y), 0.14),
                Transform2::IDENTITY,
                Paint::Fill(Fill {
                    color: Color::rgba(1.0, 0.478, 0.271, 1.0),
                }),
            );
        }
        self.stats.borrow_mut().meshes_valid |= scene
            .tessellate()
            .is_ok_and(|mesh| !mesh.indices.is_empty());
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        if event == PlatformEvent::FramePresented {
            let mut stats = self.stats.borrow_mut();
            stats.presented += 1;
            if (stats.presented >= 90 && stats.updates >= 360) || stats.presented >= 600 {
                return WindowAction::Exit;
            }
        }
        WindowAction::Continue
    }
}

fn verify_arcs() -> bool {
    fn height_after_charge(charge_ticks: u32) -> f32 {
        let mut combat = BombardierCombat::new();
        let mut world = CombatWorld::new(CollisionWorld::new());
        let source = DamageSource {
            entity: EntityId(1),
            team: Team::Player,
        };
        for _ in 0..charge_ticks {
            combat.tick(
                &mut world,
                Vec2::ZERO,
                BombardierInput {
                    fire: true,
                    ..Default::default()
                },
                source,
            );
        }
        combat.tick(&mut world, Vec2::ZERO, BombardierInput::default(), source);
        for _ in 0..10 {
            combat.tick(&mut world, Vec2::ZERO, BombardierInput::default(), source);
        }
        combat.shell_positions().next().unwrap().y
    }
    height_after_charge(40) > height_after_charge(1) + 0.2
}

pub fn run() -> ExitCode {
    if !verify_arcs() {
        eprintln!("Bombardier smoke arc comparison failed");
        return ExitCode::FAILURE;
    }
    let localizer = match Localizer::from_json_catalog(include_str!("../content/locales/en.json")) {
        Ok(localizer) => localizer,
        Err(error) => {
            eprintln!("Bombardier smoke localization failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let quotes_valid = (1..=3).all(|index| {
        localizer
            .text(&format!("operator.tessa.quote.{index}"))
            .is_ok()
    });
    let tessa = TessaVisual::new();
    let mira = OperatorAnimationProfile::for_gait(GaitStyle::Graceful);
    let profile_distinct = tessa.mesh_is_valid()
        && tessa.profile().recoil != mira.recoil
        && tessa.profile().posture_lean != mira.posture_lean;
    let stats = Rc::new(RefCell::new(SmokeStats::default()));
    let game = BombardierSmoke::new(Rc::clone(&stats));
    let result = run_game(
        EngineConfig {
            window: WindowConfig {
                title: "Nomatod bombardier smoke".to_owned(),
                ..WindowConfig::default()
            },
            ..EngineConfig::default()
        },
        game,
    );
    let stats = stats.borrow();
    let passed = quotes_valid
        && profile_distinct
        && stats.explosions > 0
        && stats.group_hits >= 2
        && stats.cluster_seen
        && stats.ammo_spent
        && stats.room_completed
        && stats.meshes_valid;
    match result {
        Ok(()) if passed => {
            println!(
                "Bombardier smoke passed: Heavy vector tanks/barrel/quotes, distinct mortar arcs, floor explosions, group AoE, cluster/ammo, room traversal"
            );
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!(
                "Bombardier smoke invariant failed: explosions={}, hits={}, cluster={}, ammo={}, room={}, quotes={}, profile={}",
                stats.explosions,
                stats.group_hits,
                stats.cluster_seen,
                stats.ammo_spent,
                stats.room_completed,
                quotes_valid,
                profile_distinct
            );
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
