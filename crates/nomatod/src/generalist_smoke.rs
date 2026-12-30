use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use nomatod::character_animation::{CharacterVisualState, OperatorAnimationProfile};
use nomatod::combat::{CombatTarget, CombatWorld, DamageSource, DamageTarget, EntityId, Team};
use nomatod::content::GaitStyle;
use nomatod::generalist::{GeneralistCombat, GeneralistInput, RinProfile};
use nomatod::generalist_visual::RinVisual;
use nomatod::localization::Localizer;
use nomatod::movement::{MovementInput, OperatorMovement};
use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowState, run_game,
};
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Fill, Paint, Transform2, VectorPath, VectorPoint};
use syringa_p::input::InputSnapshot;
use syringa_p::physics::{Aabb, Vec2};
use syringa_p::platform::PlatformWorld;
use syringa_p::time::Tick;

#[derive(Default)]
struct SmokeStats {
    presented: u32,
    updates: u64,
    max_projectiles: usize,
    carbine_hits: u32,
    pulse_hit: bool,
    energy_spent: bool,
    cooldown_seen: bool,
    room_completed: bool,
    meshes_valid: bool,
}

struct GeneralistSmoke {
    world: PlatformWorld,
    combat_world: CombatWorld,
    movement: OperatorMovement,
    combat: GeneralistCombat,
    visual: RinVisual,
    tick: u64,
    stats: Rc<RefCell<SmokeStats>>,
}

impl GeneralistSmoke {
    fn new(stats: Rc<RefCell<SmokeStats>>) -> Self {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-5.0, 0.0), Vec2::new(35.0, 1.0)));
        let mut combat_world = CombatWorld::new(world.collision().clone());
        combat_world.insert_target(CombatTarget {
            damage: DamageTarget::new(EntityId(2), Team::Enemy),
            body: Aabb::new(Vec2::new(2.5, 1.0), Vec2::new(3.5, 3.0)),
        });
        Self {
            world,
            combat_world,
            movement: OperatorMovement::new(
                Aabb::new(Vec2::new(0.0, 1.0), Vec2::new(0.85, 2.9)),
                RinProfile::movement_parameters(),
            ),
            combat: GeneralistCombat::new(),
            visual: RinVisual::new(),
            tick: 0,
            stats,
        }
    }
}

impl Game for GeneralistSmoke {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        let body = self.movement.character.body;
        let caster = Vec2::new(body.max.x, (body.min.y + body.max.y) * 0.5);
        self.combat.tick(
            &mut self.combat_world,
            caster,
            Vec2::new(3.0, 2.0),
            GeneralistInput {
                fire: self.tick < 8,
                special_pressed: self.tick == 20,
            },
            DamageSource {
                entity: EntityId(1),
                team: Team::Player,
            },
        );
        let projectile_count = self.combat_world.projectile_count();
        let mut stats = self.stats.borrow_mut();
        stats.max_projectiles = stats.max_projectiles.max(projectile_count);
        drop(stats);
        let move_x = if self.tick > 30 && body.min.x < 28.0 {
            1.0
        } else {
            0.0
        };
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
            attacking: self.tick < 8 || self.tick == 20,
            hit: false,
        });
        self.visual.step();
        self.combat_world.step(1.0 / 60.0);
        self.tick += 1;
        let mut stats = self.stats.borrow_mut();
        stats.updates += 1;
        for hit in self.combat_world.events() {
            if hit.raw_amount == 10.0 {
                stats.carbine_hits += 1;
            } else if hit.raw_amount == 16.0 {
                stats.pulse_hit = true;
            }
        }
        stats.energy_spent |= self.combat.energy() < 90.0;
        stats.cooldown_seen |= self.combat.special_cooldown() > 0;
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
        scene.draw(
            VectorPath::rectangle(VectorPoint::new(2.5, 1.0), VectorPoint::new(3.5, 3.0)),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(1.0, 0.349, 0.392, 1.0),
            }),
        );
        let body = self.movement.character.body;
        self.visual.draw(
            scene,
            Transform2 {
                translation: VectorPoint::new(body.min.x, body.min.y),
                scale: VectorPoint::new(1.0, 1.9),
                ..Transform2::IDENTITY
            },
        );
        self.stats.borrow_mut().meshes_valid |= scene
            .tessellate()
            .is_ok_and(|mesh| !mesh.indices.is_empty());
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        if event == PlatformEvent::FramePresented {
            let mut stats = self.stats.borrow_mut();
            stats.presented += 1;
            if (stats.presented >= 90 && stats.updates >= 280) || stats.presented >= 600 {
                return WindowAction::Exit;
            }
        }
        WindowAction::Continue
    }
}

pub fn run() -> ExitCode {
    let localizer = match Localizer::from_json_catalog(include_str!("../content/locales/en.json")) {
        Ok(localizer) => localizer,
        Err(error) => {
            eprintln!("Generalist smoke localization failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let quotes_valid = (1..=3).all(|index| {
        localizer
            .text(&format!("operator.rin.quote.{index}"))
            .is_ok()
    });
    let rin = RinVisual::new();
    let ivo = OperatorAnimationProfile::for_gait(GaitStyle::Mechanical);
    let profile_distinct = rin.mesh_is_valid()
        && rin.profile().posture_lean != ivo.posture_lean
        && rin.profile().secondary_delay_ticks != ivo.secondary_delay_ticks;
    let specialist_balance = RinProfile::compatibility(false, 2.0) == 1.0
        && RinProfile::SERVICE_CARBINE_COMPATIBILITY < 1.20
        && RinProfile::PULSE_RADIUS < 2.8;
    let stats = Rc::new(RefCell::new(SmokeStats::default()));
    let game = GeneralistSmoke::new(Rc::clone(&stats));
    let result = run_game(
        EngineConfig {
            window: WindowConfig {
                title: "Nomatod generalist smoke".to_owned(),
                ..WindowConfig::default()
            },
            ..EngineConfig::default()
        },
        game,
    );
    let stats = stats.borrow();
    let passed = quotes_valid
        && profile_distinct
        && specialist_balance
        && stats.max_projectiles >= 2
        && stats.carbine_hits >= 3
        && stats.pulse_hit
        && stats.energy_spent
        && stats.cooldown_seen
        && stats.room_completed
        && stats.meshes_valid;
    match result {
        Ok(()) if passed => {
            println!(
                "Generalist smoke passed: Balanced symmetric modules/quotes, three-shot burst/hits, compact pulse, energy/cooldown, specialist limits, room traversal"
            );
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!(
                "Generalist smoke invariant failed: projectiles={}, hits={}, pulse={}, energy={}, cooldown={}, room={}, quotes={}, profile={}",
                stats.max_projectiles,
                stats.carbine_hits,
                stats.pulse_hit,
                stats.energy_spent,
                stats.cooldown_seen,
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
