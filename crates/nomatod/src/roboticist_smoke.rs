use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use nomatod::character_animation::{CharacterVisualState, OperatorAnimationProfile};
use nomatod::combat::{CombatTarget, CombatWorld, DamageSource, DamageTarget, EntityId, Team};
use nomatod::content::GaitStyle;
use nomatod::localization::Localizer;
use nomatod::movement::{MovementInput, OperatorMovement};
use nomatod::roboticist::{DroneEvent, IvoProfile, RoboticistCombat, RoboticistInput};
use nomatod::roboticist_visual::IvoVisual;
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
    deployed: u32,
    limit_rejected: bool,
    fired: bool,
    electric_hit: bool,
    expired: bool,
    path_unblocked: bool,
    room_completed: bool,
    meshes_valid: bool,
}

struct RoboticistSmoke {
    world: PlatformWorld,
    combat_world: CombatWorld,
    movement: OperatorMovement,
    combat: RoboticistCombat,
    visual: IvoVisual,
    tick: u64,
    stats: Rc<RefCell<SmokeStats>>,
}

impl RoboticistSmoke {
    fn new(stats: Rc<RefCell<SmokeStats>>) -> Self {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-5.0, 0.0), Vec2::new(35.0, 1.0)));
        let mut combat_world = CombatWorld::new(world.collision().clone());
        combat_world.insert_target(CombatTarget {
            damage: DamageTarget::new(EntityId(2), Team::Enemy),
            body: Aabb::new(Vec2::new(4.0, 1.0), Vec2::new(5.0, 3.0)),
        });
        Self {
            world,
            combat_world,
            movement: OperatorMovement::new(
                Aabb::new(Vec2::new(0.0, 1.0), Vec2::new(0.85, 2.9)),
                IvoProfile::movement_parameters(),
            ),
            combat: RoboticistCombat::new(),
            visual: IvoVisual::new(),
            tick: 0,
            stats,
        }
    }
}

impl Game for RoboticistSmoke {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        let body = self.movement.character.body;
        let caster = Vec2::new(body.min.x, body.max.y);
        let events = self.combat.tick(
            &mut self.combat_world,
            caster,
            Some(Vec2::new(4.5, 2.0)),
            RoboticistInput {
                deploy_pressed: self.tick < 3,
                recall_pressed: false,
            },
            DamageSource {
                entity: EntityId(1),
                team: Team::Player,
            },
        );
        for event in events {
            match event {
                DroneEvent::Deployed(_) => self.stats.borrow_mut().deployed += 1,
                DroneEvent::LimitRejected => self.stats.borrow_mut().limit_rejected = true,
                DroneEvent::Fired(_) => self.stats.borrow_mut().fired = true,
                DroneEvent::Expired(_) => self.stats.borrow_mut().expired = true,
                _ => {}
            }
        }
        if self.tick == 0 {
            let path = self.combat_world.collision.move_body(
                Aabb::new(Vec2::new(0.0, 1.0), Vec2::new(0.85, 2.9)),
                Vec2::new(3.0, 0.0),
            );
            self.stats.borrow_mut().path_unblocked = path.body.min.x == 3.0;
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
            attacking: self.tick < 3,
            hit: false,
        });
        self.visual.step();
        self.combat_world.step(1.0 / 60.0);
        self.tick += 1;
        let mut stats = self.stats.borrow_mut();
        stats.updates += 1;
        stats.electric_hit |= self
            .combat_world
            .events()
            .iter()
            .any(|event| event.kind == nomatod::content::DamageType::Electric);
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
        for position in self.combat.drone_positions() {
            IvoVisual::draw_drone(scene, position);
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
            if (stats.presented >= 90 && stats.updates >= 620) || stats.presented >= 700 {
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
            eprintln!("Roboticist smoke localization failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let quotes_valid = (1..=3).all(|index| {
        localizer
            .text(&format!("operator.ivo.quote.{index}"))
            .is_ok()
    });
    let ivo = IvoVisual::new();
    let jae = OperatorAnimationProfile::for_gait(GaitStyle::Aggressive);
    let profile_distinct = ivo.mesh_is_valid()
        && ivo.profile().run_ticks != jae.run_ticks
        && ivo.profile().secondary_delay_ticks != jae.secondary_delay_ticks;
    let stats = Rc::new(RefCell::new(SmokeStats::default()));
    let game = RoboticistSmoke::new(Rc::clone(&stats));
    let result = run_game(
        EngineConfig {
            window: WindowConfig {
                title: "Nomatod roboticist smoke".to_owned(),
                ..WindowConfig::default()
            },
            ..EngineConfig::default()
        },
        game,
    );
    let stats = stats.borrow();
    let passed = quotes_valid
        && profile_distinct
        && stats.deployed == 2
        && stats.limit_rejected
        && stats.fired
        && stats.electric_hit
        && stats.expired
        && stats.path_unblocked
        && stats.room_completed
        && stats.meshes_valid;
    match result {
        Ok(()) if passed => {
            println!(
                "Roboticist smoke passed: Mechanical backpack/two antennas/quotes, two-drone limit, Electric fire/hit, lifetime expiry, unblocked path, room traversal"
            );
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!(
                "Roboticist smoke invariant failed: deployed={}, limit={}, fired={}, hit={}, expired={}, path={}, room={}, quotes={}, profile={}",
                stats.deployed,
                stats.limit_rejected,
                stats.fired,
                stats.electric_hit,
                stats.expired,
                stats.path_unblocked,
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
