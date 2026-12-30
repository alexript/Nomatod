use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use nomatod::character_animation::{CharacterVisualState, OperatorAnimationProfile};
use nomatod::combat::{CombatTarget, CombatWorld, DamageSource, DamageTarget, EntityId, Team};
use nomatod::content::GaitStyle;
use nomatod::fighter::{FighterCombat, FighterEvent, FighterInput, JaeProfile};
use nomatod::fighter_visual::JaeVisual;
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
    active_stages: u8,
    close_hits: u32,
    far_hits: u32,
    startup_verified: bool,
    guard_started: bool,
    guard_ended: bool,
    guard_reduces_damage: bool,
    room_completed: bool,
    meshes_valid: bool,
}

struct FighterSmoke {
    world: PlatformWorld,
    combat_world: CombatWorld,
    movement: OperatorMovement,
    combat: FighterCombat,
    visual: JaeVisual,
    tick: u64,
    stats: Rc<RefCell<SmokeStats>>,
}

impl FighterSmoke {
    fn new(stats: Rc<RefCell<SmokeStats>>) -> Self {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-5.0, 0.0), Vec2::new(35.0, 1.0)));
        let mut combat_world = CombatWorld::new(world.collision().clone());
        for (id, x) in [(2, 1.0), (3, 10.0)] {
            combat_world.insert_target(CombatTarget {
                damage: DamageTarget::new(EntityId(id), Team::Enemy),
                body: Aabb::new(Vec2::new(x, 1.0), Vec2::new(x + 0.8, 2.9)),
            });
        }
        Self {
            world,
            combat_world,
            movement: OperatorMovement::new(
                Aabb::new(Vec2::new(0.0, 1.0), Vec2::new(0.85, 2.9)),
                JaeProfile::movement_parameters(),
            ),
            combat: FighterCombat::new(),
            visual: JaeVisual::new(),
            tick: 0,
            stats,
        }
    }
}

impl Game for FighterSmoke {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        let body = self.movement.character.body;
        let events = self.combat.tick(
            &mut self.combat_world,
            body,
            1.0,
            FighterInput {
                attack_pressed: matches!(self.tick, 0 | 8 | 22),
                guard_pressed: self.tick == 60,
            },
            DamageSource {
                entity: EntityId(1),
                team: Team::Player,
            },
        );
        for event in events {
            let mut stats = self.stats.borrow_mut();
            match event {
                FighterEvent::Active(stage) => stats.active_stages |= 1 << stage,
                FighterEvent::GuardStarted => {
                    stats.guard_started = true;
                    stats.guard_reduces_damage = self.combat.damage_multiplier() == 0.35;
                }
                FighterEvent::GuardEnded => stats.guard_ended = true,
                _ => {}
            }
        }
        let move_x = if self.tick > 40 && body.min.x < 28.0 {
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
        self.visual.update(
            CharacterVisualState {
                speed: self.movement.character.velocity.x,
                grounded: self.movement.character.grounded,
                attacking: self.combat.is_active(),
                hit: false,
            },
            self.combat.is_guarding(),
        );
        self.visual.step();
        self.combat_world.step(1.0 / 60.0);
        if self.tick < 2 && self.combat_world.events().is_empty() {
            self.stats.borrow_mut().startup_verified = true;
        }
        for hit in self.combat_world.events() {
            if hit.target == EntityId(2) {
                self.stats.borrow_mut().close_hits += 1;
            } else if hit.target == EntityId(3) {
                self.stats.borrow_mut().far_hits += 1;
            }
        }
        self.tick += 1;
        let mut stats = self.stats.borrow_mut();
        stats.updates += 1;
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
            if (stats.presented >= 90 && stats.updates >= 300) || stats.presented >= 600 {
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
            eprintln!("Fighter smoke localization failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let quotes_valid = (1..=3).all(|index| {
        localizer
            .text(&format!("operator.jae.quote.{index}"))
            .is_ok()
    });
    let jae = JaeVisual::new();
    let tessa = OperatorAnimationProfile::for_gait(GaitStyle::Heavy);
    let profile_distinct = jae.mesh_is_valid()
        && jae.profile().run_ticks != tessa.run_ticks
        && jae.profile().posture_lean != tessa.posture_lean;
    let stats = Rc::new(RefCell::new(SmokeStats::default()));
    let game = FighterSmoke::new(Rc::clone(&stats));
    let result = run_game(
        EngineConfig {
            window: WindowConfig {
                title: "Nomatod fighter smoke".to_owned(),
                ..WindowConfig::default()
            },
            ..EngineConfig::default()
        },
        game,
    );
    let stats = stats.borrow();
    let passed = quotes_valid
        && profile_distinct
        && stats.active_stages == 0b111
        && stats.close_hits >= 3
        && stats.far_hits == 0
        && stats.startup_verified
        && stats.guard_started
        && stats.guard_ended
        && stats.guard_reduces_damage
        && stats.room_completed
        && stats.meshes_valid;
    match result {
        Ok(()) if passed => {
            println!(
                "Fighter smoke passed: Aggressive wedge/two fists/quotes, three combo actives, startup/melee range, finite guard, room traversal"
            );
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!(
                "Fighter smoke invariant failed: stages={:#b}, close={}, far={}, startup={}, guard={}/{}/{}, room={}, quotes={}, profile={}",
                stats.active_stages,
                stats.close_hits,
                stats.far_hits,
                stats.startup_verified,
                stats.guard_started,
                stats.guard_ended,
                stats.guard_reduces_damage,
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
