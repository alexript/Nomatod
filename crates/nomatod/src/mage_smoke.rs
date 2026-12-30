use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use nomatod::character_animation::{CharacterVisualState, OperatorAnimationProfile};
use nomatod::combat::{CombatTarget, CombatWorld, DamageSource, DamageTarget, EntityId, Team};
use nomatod::content::GaitStyle;
use nomatod::localization::Localizer;
use nomatod::mage::{MageCombat, MageEvent, MageInput, MiraProfile};
use nomatod::mage_visual::MiraVisual;
use nomatod::movement::{MovementInput, OperatorMovement};
use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowState, run_game,
};
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Fill, Paint, Stroke, Transform2, VectorPath, VectorPoint};
use syringa_p::input::InputSnapshot;
use syringa_p::physics::{Aabb, Vec2};
use syringa_p::platform::PlatformWorld;
use syringa_p::time::Tick;

#[derive(Default)]
struct SmokeStats {
    presented: u32,
    updates: u64,
    guided_hit: bool,
    area_hits: u32,
    telegraph_seen: bool,
    resonance_spent: bool,
    cooldown_seen: bool,
    room_completed: bool,
    meshes_valid: bool,
}

struct MageSmoke {
    world: PlatformWorld,
    combat_world: CombatWorld,
    movement: OperatorMovement,
    combat: MageCombat,
    visual: MiraVisual,
    area_telegraph: Option<(Vec2, f32, u32)>,
    tick: u64,
    stats: Rc<RefCell<SmokeStats>>,
}

impl MageSmoke {
    fn new(stats: Rc<RefCell<SmokeStats>>) -> Self {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-5.0, 0.0), Vec2::new(35.0, 1.0)));
        let mut combat_world = CombatWorld::new(world.collision().clone());
        for (id, x) in [(2, 15.0), (3, 16.0)] {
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
                MiraProfile::movement_parameters(),
            ),
            combat: MageCombat::new(),
            visual: MiraVisual::new(),
            area_telegraph: None,
            tick: 0,
            stats,
        }
    }
}

impl Game for MageSmoke {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        let body = self.movement.character.body;
        let caster = Vec2::new(body.max.x, (body.min.y + body.max.y) * 0.5);
        let target = if self.tick < 10 {
            Vec2::new(14.0, 5.0)
        } else {
            Vec2::new(15.5, 2.0)
        };
        let events = self.combat.tick(
            &mut self.combat_world,
            caster,
            target,
            MageInput {
                fire_pressed: self.tick == 0,
                special_pressed: self.tick == 60,
            },
            DamageSource {
                entity: EntityId(1),
                team: Team::Player,
            },
        );
        for event in events {
            if let MageEvent::AreaTelegraphed {
                center,
                radius,
                ticks,
            } = event
            {
                self.area_telegraph = Some((center, radius, ticks));
                self.stats.borrow_mut().telegraph_seen = true;
            }
        }
        if let Some((_, _, remaining)) = &mut self.area_telegraph {
            *remaining = remaining.saturating_sub(1);
            if *remaining == 0 {
                self.area_telegraph = None;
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
            attacking: self.tick == 0 || self.tick == 60,
            hit: false,
        });
        self.visual.step();
        self.combat_world.step(1.0 / 60.0);
        self.tick += 1;
        let mut stats = self.stats.borrow_mut();
        stats.updates += 1;
        for hit in self.combat_world.events() {
            if hit.raw_amount == 18.0 {
                stats.guided_hit = true;
            } else if hit.raw_amount == 26.0 {
                stats.area_hits += 1;
            }
        }
        stats.resonance_spent |= self.combat.resonance() < 90.0;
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
        for x in [15.0, 16.0] {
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
        if let Some(position) = self.combat.guided_position() {
            scene.draw(
                VectorPath::circle(VectorPoint::new(position.x, position.y), 0.18),
                Transform2::IDENTITY,
                Paint::Stroke(Stroke {
                    color: Color::rgba(0.698, 0.553, 1.0, 1.0),
                    width: 0.04,
                }),
            );
        }
        if let Some((center, radius, _)) = self.area_telegraph {
            scene.draw(
                VectorPath::circle(VectorPoint::new(center.x, center.y), radius),
                Transform2::IDENTITY,
                Paint::Stroke(Stroke {
                    color: Color::rgba(1.0, 0.710, 0.278, 1.0),
                    width: 0.04,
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
            eprintln!("Mage smoke localization failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let quotes_valid = (1..=3).all(|index| {
        localizer
            .text(&format!("operator.mira.quote.{index}"))
            .is_ok()
    });
    let mira = MiraVisual::new();
    let arden = OperatorAnimationProfile::for_gait(GaitStyle::Precise);
    let profile_distinct = mira.mesh_is_valid()
        && mira.profile().amplitude != arden.amplitude
        && mira.profile().secondary_delay_ticks != arden.secondary_delay_ticks;
    let stats = Rc::new(RefCell::new(SmokeStats::default()));
    let game = MageSmoke::new(Rc::clone(&stats));
    let result = run_game(
        EngineConfig {
            window: WindowConfig {
                title: "Nomatod mage smoke".to_owned(),
                ..WindowConfig::default()
            },
            ..EngineConfig::default()
        },
        game,
    );
    let stats = stats.borrow();
    let passed = quotes_valid
        && profile_distinct
        && stats.guided_hit
        && stats.area_hits >= 2
        && stats.telegraph_seen
        && stats.resonance_spent
        && stats.cooldown_seen
        && stats.room_completed
        && stats.meshes_valid;
    match result {
        Ok(()) if passed => {
            println!(
                "Mage smoke passed: Graceful vector ring/mantle/quotes, guided steering, two-target telegraphed AoE, resonance/cooldown, room traversal"
            );
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!(
                "Mage smoke invariant failed: guided={}, area={}, telegraph={}, resource={}, cooldown={}, room={}, quotes={}, profile={}",
                stats.guided_hit,
                stats.area_hits,
                stats.telegraph_seen,
                stats.resonance_spent,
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
