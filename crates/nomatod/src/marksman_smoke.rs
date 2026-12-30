use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use nomatod::character_animation::{CharacterVisualState, OperatorAnimationProfile};
use nomatod::combat::{CombatTarget, CombatWorld, DamageSource, DamageTarget, EntityId, Team};
use nomatod::content::GaitStyle;
use nomatod::localization::Localizer;
use nomatod::marksman::{ArdenProfile, MarksmanCombat, MarksmanInput};
use nomatod::marksman_visual::ArdenVisual;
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
    precision_hit: bool,
    special_hit: bool,
    focus_spent: bool,
    cooldown_seen: bool,
    room_completed: bool,
    meshes_valid: bool,
}

struct MarksmanSmoke {
    world: PlatformWorld,
    combat_world: CombatWorld,
    movement: OperatorMovement,
    combat: MarksmanCombat,
    visual: ArdenVisual,
    tick: u64,
    stats: Rc<RefCell<SmokeStats>>,
}

impl MarksmanSmoke {
    fn new(stats: Rc<RefCell<SmokeStats>>) -> Self {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-5.0, 0.0), Vec2::new(35.0, 1.0)));
        let mut combat_world = CombatWorld::new(world.collision().clone());
        combat_world.insert_target(CombatTarget {
            damage: DamageTarget::new(EntityId(2), Team::Enemy),
            body: Aabb::new(Vec2::new(25.0, 1.0), Vec2::new(26.0, 3.0)),
        });
        Self {
            world,
            combat_world,
            movement: OperatorMovement::new(
                Aabb::new(Vec2::new(0.0, 1.0), Vec2::new(0.85, 2.9)),
                ArdenProfile::movement_parameters(),
            ),
            combat: MarksmanCombat::new(),
            visual: ArdenVisual::new(),
            tick: 0,
            stats,
        }
    }
}

impl Game for MarksmanSmoke {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        let source = DamageSource {
            entity: EntityId(1),
            team: Team::Player,
        };
        let shots = self.combat.tick(
            MarksmanInput {
                fire: self.tick == 0,
                special: (60..100).contains(&self.tick),
            },
            source,
        );
        let body = self.movement.character.body;
        let origin = Vec2::new(body.max.x, (body.min.y + body.max.y) * 0.5);
        for shot in &shots {
            shot.spawn(
                &mut self.combat_world,
                origin,
                Vec2::new(25.5, 2.0) - origin,
                true,
            );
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
        self.visual.update(
            CharacterVisualState {
                speed: self.movement.character.velocity.x,
                grounded: self.movement.character.grounded,
                attacking: !shots.is_empty(),
                hit: false,
            },
            self.combat.special_charge(),
        );
        self.visual.step();
        self.combat_world.step(1.0 / 60.0);
        self.tick += 1;
        let mut stats = self.stats.borrow_mut();
        stats.updates += 1;
        for hit in self.combat_world.events() {
            if hit.raw_amount == 22.0 {
                stats.precision_hit = true;
            } else if hit.raw_amount == 35.0 {
                stats.special_hit = true;
            }
        }
        stats.focus_spent |= self.combat.focus() < 95.0;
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
            VectorPath::rectangle(VectorPoint::new(25.0, 1.0), VectorPoint::new(26.0, 3.0)),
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
            if (stats.presented >= 90 && stats.updates >= 240) || stats.presented >= 600 {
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
            eprintln!("Marksman smoke localization failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let quotes_valid = [
        "operator.arden.quote.1",
        "operator.arden.quote.2",
        "operator.arden.quote.3",
    ]
    .iter()
    .all(|key| localizer.text(key).is_ok());
    let precise = ArdenVisual::new();
    let balanced = OperatorAnimationProfile::for_gait(GaitStyle::Balanced);
    let profile_distinct = precise.mesh_is_valid()
        && precise.profile().amplitude != balanced.amplitude
        && precise.profile().recoil != balanced.recoil;
    let stats = Rc::new(RefCell::new(SmokeStats::default()));
    let game = MarksmanSmoke::new(Rc::clone(&stats));
    let result = run_game(
        EngineConfig {
            window: WindowConfig {
                title: "Nomatod marksman smoke".to_owned(),
                ..WindowConfig::default()
            },
            ..EngineConfig::default()
        },
        game,
    );
    let stats = stats.borrow();
    let passed = quotes_valid
        && profile_distinct
        && stats.precision_hit
        && stats.special_hit
        && stats.focus_spent
        && stats.cooldown_seen
        && stats.room_completed
        && stats.meshes_valid;
    match result {
        Ok(()) if passed => {
            println!(
                "Marksman smoke passed: Arden vector rig/Precise gait/quotes, room traversal, 25-unit weak-point rifle and charged special, focus/cooldown"
            );
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!(
                "Marksman smoke invariant failed: precision={}, special={}, focus={}, cooldown={}, room={}, quotes={}, profile={}",
                stats.precision_hit,
                stats.special_hit,
                stats.focus_spent,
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
