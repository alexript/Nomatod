use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowSize, WindowState,
    run_game,
};
use syringa_p::graphics::Color;
use syringa_p::graphics::camera::{CameraParameters, GameCamera};
use syringa_p::graphics::parallax::{ParallaxLayer, ParallaxScene};
use syringa_p::graphics::vector::{Fill, Paint, Stroke, Transform2, VectorPath, VectorPoint};
use syringa_p::input::InputSnapshot;
use syringa_p::physics::{Aabb, Vec2};
use syringa_p::time::Tick;

const BOUNDS: Aabb = Aabb::new(Vec2::new(0.0, 0.0), Vec2::new(40.0, 20.0));

#[derive(Default)]
struct SmokeStats {
    stage: u8,
    presented: u32,
    resized_presented: u32,
    updates: u64,
    bounds_violations: u32,
    look_ahead_seen: bool,
    shake_seen: bool,
    shake_disabled_verified: bool,
    left_bound_seen: bool,
    right_bound_seen: bool,
    parallax_rendered: bool,
    meshes_valid: bool,
}

struct CameraSmoke {
    camera: GameCamera,
    parallax: ParallaxScene,
    target: Vec2,
    tick: u64,
    stats: Rc<RefCell<SmokeStats>>,
}

impl CameraSmoke {
    fn new(stats: Rc<RefCell<SmokeStats>>) -> Self {
        let mut camera = GameCamera::new(
            BOUNDS,
            Vec2::new(1280.0, 720.0),
            CameraParameters::default(),
            77,
        );
        camera.snap(Vec2::new(0.0, 8.0));
        Self {
            camera,
            parallax: make_parallax(),
            target: Vec2::new(0.0, 8.0),
            tick: 0,
            stats,
        }
    }
}

impl Game for CameraSmoke {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        let velocity = if self.tick < 90 {
            self.target = Vec2::new(self.tick as f32 * 0.5, 8.0);
            Vec2::new(8.0, 0.0)
        } else {
            self.target = Vec2::new(44.5 - (self.tick - 89) as f32 * 0.5, 8.0);
            Vec2::new(-8.0, 0.0)
        };
        if self.tick % 20 == 0 {
            self.camera.add_shake(0.8);
        }
        if self.tick == 70 {
            self.camera.set_shake_enabled(false);
        }
        if self.tick == 75 {
            self.camera.add_shake(2.0);
        }
        if self.tick == 95 {
            self.camera.set_shake_enabled(true);
            self.camera.add_shake(0.8);
        }
        if self.tick == 130 {
            self.camera.set_parameters(CameraParameters {
                shake_intensity: 0.2,
                ..CameraParameters::default()
            });
            self.camera.add_shake(1.0);
        }
        self.camera.update(self.target, velocity, 1.0 / 60.0);
        self.tick += 1;

        let position = self.camera.render_position();
        let half = self.camera.view_size() * 0.5;
        let mut stats = self.stats.borrow_mut();
        stats.updates += 1;
        if position.x - half.x < -0.001
            || position.x + half.x > 40.001
            || position.y - half.y < -0.001
            || position.y + half.y > 20.001
        {
            stats.bounds_violations += 1;
        }
        stats.look_ahead_seen |= self.camera.look_ahead().x > 0.1;
        stats.shake_seen |= self.camera.shake_offset() != Vec2::ZERO;
        stats.shake_disabled_verified |= self.tick >= 75
            && self.tick < 95
            && !self.camera.shake_enabled()
            && self.camera.shake_offset() == Vec2::ZERO
            && self.camera.shake_strength() == 0.0;
        stats.left_bound_seen |= (position.x - half.x).abs() < 0.01;
        stats.right_bound_seen |= (position.x + half.x - 40.0).abs() < 0.01;
        WindowAction::Continue
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        let camera = self.camera.camera2();
        let scene = frame.scene_mut();
        scene.camera = camera;
        scene.clear = Color::rgba(0.043, 0.063, 0.094, 1.0);
        self.parallax.draw(scene, camera);
        scene.draw(
            VectorPath::rectangle(VectorPoint::new(0.0, 0.0), VectorPoint::new(40.0, 1.0)),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.192, 0.282, 0.361, 1.0),
            }),
        );
        scene.draw(
            VectorPath::rectangle(
                VectorPoint::new(self.target.x - 0.4, self.target.y - 0.9),
                VectorPoint::new(self.target.x + 0.4, self.target.y + 0.9),
            ),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.333, 0.867, 0.878, 1.0),
            }),
        );
        let valid = scene.tessellate().is_ok_and(|mesh| {
            !mesh.indices.is_empty()
                && mesh
                    .vertices
                    .iter()
                    .all(|vertex| vertex.position.iter().all(|value| value.is_finite()))
        });
        let mut stats = self.stats.borrow_mut();
        stats.meshes_valid |= valid;
        stats.parallax_rendered |= valid && self.parallax.layer_count() == 3;
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, state: &WindowState) -> WindowAction {
        if let PlatformEvent::Resized(size) = event {
            self.camera
                .resize(Vec2::new(size.width as f32, size.height as f32));
        }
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
                    if stats.resized_presented >= 100 && stats.updates >= 180 {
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
            _ => {
                let _ = state;
                WindowAction::Continue
            }
        }
    }
}

fn make_parallax() -> ParallaxScene {
    let mut result = ParallaxScene::new();
    let mut far = ParallaxLayer::new(VectorPoint::new(0.1, 0.15), VectorPoint::new(16.0, 12.0));
    far.add_object(
        VectorPath::rectangle(VectorPoint::default(), VectorPoint::new(16.0, 12.0)),
        Transform2::IDENTITY,
        Paint::Fill(Fill {
            color: Color::rgba(0.067, 0.110, 0.157, 1.0),
        }),
    );
    let mut far_line = VectorPath::new(VectorPoint::new(1.0, 0.0));
    far_line.line_to(VectorPoint::new(1.0, 12.0));
    far.add_object(
        far_line,
        Transform2::IDENTITY,
        Paint::Stroke(Stroke {
            color: Color::rgba(0.192, 0.282, 0.361, 1.0),
            width: 0.08,
        }),
    );
    result.add_layer(far);

    let mut middle = ParallaxLayer::new(VectorPoint::new(0.35, 0.3), VectorPoint::new(12.0, 10.0));
    let mut beam = VectorPath::new(VectorPoint::new(0.0, 2.0));
    beam.line_to(VectorPoint::new(6.0, 8.0))
        .line_to(VectorPoint::new(12.0, 2.0));
    middle.add_object(
        beam,
        Transform2::IDENTITY,
        Paint::Stroke(Stroke {
            color: Color::rgba(0.333, 0.867, 0.878, 0.25),
            width: 0.1,
        }),
    );
    result.add_layer(middle);

    let mut near = ParallaxLayer::new(VectorPoint::new(0.65, 0.55), VectorPoint::new(10.0, 8.0));
    near.add_object(
        VectorPath::circle(VectorPoint::new(5.0, 4.0), 2.0),
        Transform2::IDENTITY,
        Paint::Stroke(Stroke {
            color: Color::rgba(0.698, 0.553, 1.0, 0.18),
            width: 0.06,
        }),
    );
    result.add_layer(near);
    result
}

pub fn run() -> ExitCode {
    let stats = Rc::new(RefCell::new(SmokeStats::default()));
    let game = CameraSmoke::new(Rc::clone(&stats));
    let config = EngineConfig {
        window: WindowConfig {
            title: "Nomatod camera smoke".to_owned(),
            ..WindowConfig::default()
        },
        ..EngineConfig::default()
    };
    let result = run_game(config, game);
    let stats = stats.borrow();
    let passed = stats.stage == 2
        && stats.resized_presented >= 100
        && stats.updates >= 180
        && stats.bounds_violations == 0
        && stats.look_ahead_seen
        && stats.shake_seen
        && stats.shake_disabled_verified
        && stats.left_bound_seen
        && stats.right_bound_seen
        && stats.parallax_rendered
        && stats.meshes_valid;
    match result {
        Ok(()) if passed => {
            println!(
                "Camera smoke passed: follow/look-ahead, both level bounds, three vector parallax layers, resize, shake enable/disable"
            );
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!(
                "Camera smoke invariant failed: stage={}, updates={}, violations={}, left={}, right={}, look_ahead={}, shake={}, disabled={}",
                stats.stage,
                stats.updates,
                stats.bounds_violations,
                stats.left_bound_seen,
                stats.right_bound_seen,
                stats.look_ahead_seen,
                stats.shake_seen,
                stats.shake_disabled_verified
            );
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
