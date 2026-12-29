use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowSize, WindowState,
    run_game,
};
use syringa_p::graphics::Color;
use syringa_p::graphics::effects::ScreenEffects;
use syringa_p::graphics::shadows::{ShadowSettings, draw_dynamic_shadow};
use syringa_p::graphics::vector::{Fill, Paint, Stroke, Transform2, VectorPath, VectorPoint};
use syringa_p::input::InputSnapshot;
use syringa_p::particles::{
    EffectProfile, EmitterId, ParticleBudget, ParticleEmission, ParticlePriority, ParticleSpace,
    ParticleSystem, UI_PARTICLE_LIMIT, WORLD_PARTICLE_LIMIT,
};
use syringa_p::physics::{Aabb, Vec2};
use syringa_p::time::Tick;

const FILTERS: ScreenEffects = ScreenEffects {
    enabled: true,
    glow_intensity: 0.75,
    glow_radius_pixels: 6.0,
    saturation: 1.15,
    vignette: 0.25,
};

#[derive(Default)]
struct SmokeStats {
    stage: u8,
    presented: u32,
    resized_presented: u32,
    updates: u64,
    profiles_emitted: u8,
    filters_rendered: bool,
    reduced_rendered: bool,
    bypass_rendered: bool,
    telegraph_at_zero_intensity: bool,
    shadows_rendered: bool,
    meshes_valid: bool,
    budgets_respected: bool,
    dropped_observed: bool,
    max_world: usize,
    max_ui: usize,
}

struct EffectsSmoke {
    particles: ParticleSystem,
    ambient: EmitterId,
    body: Aabb,
    shadows: ShadowSettings,
    tick: u64,
    stats: Rc<RefCell<SmokeStats>>,
}

impl EffectsSmoke {
    fn new(stats: Rc<RefCell<SmokeStats>>) -> Self {
        let mut particles = ParticleSystem::new(0x5eed, ParticleBudget::default());
        let ambient = particles
            .add_emitter(
                ParticleEmission::new(
                    EffectProfile::Ambient,
                    ParticleSpace::World,
                    Vec2::new(-1.0, 1.2),
                ),
                8,
                None,
            )
            .expect("emitter capacity is available");
        Self {
            particles,
            ambient,
            body: Aabb::new(Vec2::new(-3.0, 1.2), Vec2::new(-2.1, 3.1)),
            shadows: ShadowSettings::default(),
            tick: 0,
            stats,
        }
    }

    fn emit(&mut self, profile: EffectProfile, position: Vec2, bit: u8) {
        self.particles.emit(ParticleEmission::new(
            profile,
            ParticleSpace::World,
            position,
        ));
        self.stats.borrow_mut().profiles_emitted |= bit;
    }
}

impl Game for EffectsSmoke {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        match self.tick {
            0 => self.emit(EffectProfile::Shot, Vec2::new(-4.0, 2.0), 1),
            5 => self.emit(EffectProfile::Explosion, Vec2::new(0.0, 2.0), 2),
            10 => self.emit(EffectProfile::Hit, Vec2::new(2.0, 2.0), 4),
            20 => {
                self.particles.set_intensity(0.35);
                self.particles.set_reduced_motion(true);
                self.shadows.light_direction = Vec2::new(-0.6, -1.0);
            }
            30 => self.particles.set_intensity(0.0),
            35 => {
                let emitted = self.particles.emit(ParticleEmission::new(
                    EffectProfile::Telegraph,
                    ParticleSpace::World,
                    Vec2::new(2.0, 2.0),
                ));
                self.stats.borrow_mut().telegraph_at_zero_intensity = emitted == 16;
            }
            50 => {
                self.particles.set_intensity(0.8);
                self.particles.set_reduced_motion(false);
            }
            70 => {
                for _ in 0..100 {
                    let mut emission =
                        ParticleEmission::new(EffectProfile::Hit, ParticleSpace::World, Vec2::ZERO);
                    emission.count = 24;
                    self.particles.emit(emission);
                    emission.space = ParticleSpace::Ui;
                    self.particles.emit(emission);
                }
            }
            100 => {
                self.particles.set_intensity(1.0);
                self.particles.remove_emitter(self.ambient);
                self.emit(EffectProfile::Shot, Vec2::new(-2.0, 3.0), 1);
            }
            _ => {}
        }
        let phase = self.tick as f32 * 0.04;
        let x = -3.0 + phase.sin() * 1.5;
        let y = 1.2 + (phase * 0.7).sin().max(0.0) * 1.5;
        self.body = Aabb::new(Vec2::new(x, y), Vec2::new(x + 0.9, y + 1.9));
        self.particles.step(1.0 / 60.0);
        self.tick += 1;

        let world = self.particles.len(ParticleSpace::World);
        let ui = self.particles.len(ParticleSpace::Ui);
        let mut stats = self.stats.borrow_mut();
        stats.updates += 1;
        stats.max_world = stats.max_world.max(world);
        stats.max_ui = stats.max_ui.max(ui);
        stats.budgets_respected = world <= WORLD_PARTICLE_LIMIT && ui <= UI_PARTICLE_LIMIT;
        stats.dropped_observed |= self.particles.dropped() > 0;
        WindowAction::Continue
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        let scene = frame.scene_mut();
        scene.clear = Color::rgba(0.043, 0.063, 0.094, 1.0);
        scene.camera.center = VectorPoint::new(0.0, 3.0);
        scene.camera.world_height = 12.0;
        scene.effects = match self.tick {
            40..80 => FILTERS.reduced(),
            80..100 => ScreenEffects::default(),
            _ => FILTERS,
        };
        scene.draw(
            VectorPath::rectangle(VectorPoint::new(-8.0, 0.0), VectorPoint::new(8.0, 1.0)),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.192, 0.282, 0.361, 1.0),
            }),
        );
        draw_dynamic_shadow(
            scene,
            self.body,
            1.0,
            self.shadows,
            self.particles.intensity(),
        );
        scene.draw(
            VectorPath::rectangle(
                VectorPoint::new(self.body.min.x, self.body.min.y),
                VectorPoint::new(self.body.max.x, self.body.max.y),
            ),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.333, 0.867, 0.878, 1.0),
            }),
        );
        scene.draw(
            VectorPath::circle(VectorPoint::new(2.0, 2.0), 1.2),
            Transform2::IDENTITY,
            Paint::Stroke(Stroke {
                color: Color::rgba(1.0, 0.710, 0.278, 1.0),
                width: 0.04,
            }),
        );
        self.particles.draw(scene);
        let valid = scene.tessellate().is_ok_and(|mesh| {
            !mesh.indices.is_empty()
                && mesh.vertices.iter().all(|vertex| {
                    vertex.position.iter().all(|value| value.is_finite())
                        && vertex.color.iter().all(|value| value.is_finite())
                })
        });
        let telegraph_present = self
            .particles
            .particles()
            .iter()
            .any(|particle| particle.priority == ParticlePriority::Telegraph);
        let mut stats = self.stats.borrow_mut();
        stats.meshes_valid |= valid;
        stats.shadows_rendered |= valid && scene.commands.len() >= 5;
        stats.filters_rendered |= valid && scene.effects.is_active() && self.tick < 40;
        stats.reduced_rendered |= valid
            && telegraph_present
            && self.particles.intensity() == 0.0
            && scene.effects.is_active()
            && scene.effects.glow_intensity < FILTERS.glow_intensity;
        stats.bypass_rendered |= valid && !scene.effects.is_active();
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        let mut stats = self.stats.borrow_mut();
        match event {
            PlatformEvent::FramePresented => {
                stats.presented += 1;
                if stats.presented >= 600 {
                    WindowAction::Exit
                } else if stats.stage == 0 && stats.presented >= 3 {
                    stats.stage = 1;
                    WindowAction::Resize(WindowSize::new(900, 600))
                } else if stats.stage == 2 {
                    stats.resized_presented += 1;
                    if stats.resized_presented >= 90 && stats.updates >= 130 {
                        WindowAction::Exit
                    } else {
                        WindowAction::Continue
                    }
                } else {
                    WindowAction::Continue
                }
            }
            PlatformEvent::Resized(size)
                if stats.stage == 1 && size.width > 0 && size.height > 0 =>
            {
                stats.stage = 2;
                WindowAction::Continue
            }
            _ => WindowAction::Continue,
        }
    }
}

pub fn run() -> ExitCode {
    let stats = Rc::new(RefCell::new(SmokeStats::default()));
    let game = EffectsSmoke::new(Rc::clone(&stats));
    let config = EngineConfig {
        window: WindowConfig {
            title: "Nomatod effects smoke".to_owned(),
            ..WindowConfig::default()
        },
        ..EngineConfig::default()
    };
    let result = run_game(config, game);
    let stats = stats.borrow();
    let passed = stats.stage == 2
        && stats.resized_presented >= 90
        && stats.updates >= 130
        && stats.profiles_emitted & 0b111 == 0b111
        && stats.filters_rendered
        && stats.reduced_rendered
        && stats.bypass_rendered
        && stats.telegraph_at_zero_intensity
        && stats.shadows_rendered
        && stats.meshes_valid
        && stats.budgets_respected
        && stats.dropped_observed
        && stats.max_world == WORLD_PARTICLE_LIMIT
        && stats.max_ui == UI_PARTICLE_LIMIT;
    match result {
        Ok(()) if passed => {
            println!(
                "Effects smoke passed: shot/explosion/hit/ambient, filters/bypass, dynamic shadows, resize, budgets {}/{}, telegraphs at zero intensity",
                stats.max_world, stats.max_ui
            );
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!(
                "Effects smoke invariant failed: stage={}, updates={}, world={}, ui={}, profiles={:#b}, filters={}, reduced={}, bypass={}, telegraph={}, shadows={}",
                stats.stage,
                stats.updates,
                stats.max_world,
                stats.max_ui,
                stats.profiles_emitted,
                stats.filters_rendered,
                stats.reduced_rendered,
                stats.bypass_rendered,
                stats.telegraph_at_zero_intensity,
                stats.shadows_rendered
            );
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
