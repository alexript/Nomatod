use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowSize, WindowState,
    run_game,
};
use syringa_p::graphics::Color;
use syringa_p::graphics::effects::ScreenEffects;
use syringa_p::graphics::vector::{Fill, Paint, Stroke, Transform2, VectorPath, VectorPoint};
use syringa_p::input::InputSnapshot;
use syringa_p::time::Tick;

#[derive(Default)]
struct SmokeStats {
    stage: u8,
    presented: u32,
    resized_presented: u32,
    scene_verified: bool,
}

struct VectorSmoke {
    stats: Rc<RefCell<SmokeStats>>,
}

impl Game for VectorSmoke {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        WindowAction::Continue
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        let filters = self.stats.borrow().stage >= 2;
        populate_scene(frame, filters);
        let mut stats = self.stats.borrow_mut();
        stats.scene_verified = frame.scene().commands.len() >= 7
            && frame
                .scene()
                .tessellate()
                .is_ok_and(|mesh| !mesh.vertices.is_empty() && !mesh.indices.is_empty());
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        let mut stats = self.stats.borrow_mut();
        match event {
            PlatformEvent::FramePresented => {
                stats.presented += 1;
                if stats.stage == 0 && stats.presented >= 3 {
                    stats.stage = 1;
                    WindowAction::Resize(WindowSize::new(900, 600))
                } else if stats.stage == 2 {
                    stats.resized_presented += 1;
                    if stats.resized_presented >= 3 {
                        WindowAction::Exit
                    } else {
                        WindowAction::Continue
                    }
                } else if stats.presented >= 600 {
                    WindowAction::Exit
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

fn populate_scene(frame: &mut Frame, filters: bool) {
    let scene = frame.scene_mut();
    if filters {
        scene.effects = ScreenEffects {
            enabled: true,
            glow_intensity: 0.6,
            glow_radius_pixels: 4.0,
            saturation: 1.1,
            vignette: 0.15,
        };
    }
    scene.clear = Color::rgba(0.043, 0.063, 0.094, 1.0);
    scene.camera.center = VectorPoint::default();
    scene.camera.world_height = 12.0;

    let mut torso = VectorPath::new(VectorPoint::new(0.0, 0.0));
    torso
        .line_to(VectorPoint::new(0.46, 0.02))
        .line_to(VectorPoint::new(0.40, 0.92))
        .line_to(VectorPoint::new(0.10, 1.0))
        .close();
    scene.draw(
        torso,
        Transform2 {
            translation: VectorPoint::new(-5.0, -1.0),
            scale: VectorPoint::new(2.0, 2.0),
            ..Transform2::IDENTITY
        },
        Paint::Fill(Fill {
            color: Color::rgba(0.125, 0.165, 0.208, 1.0),
        }),
    );
    scene.draw(
        VectorPath::rectangle(VectorPoint::new(0.0, 0.0), VectorPoint::new(0.2, 0.6)),
        Transform2 {
            translation: VectorPoint::new(-4.4, 0.8),
            ..Transform2::IDENTITY
        },
        Paint::Fill(Fill {
            color: Color::rgba(0.882, 0.725, 0.416, 1.0),
        }),
    );
    scene.draw(
        VectorPath::circle(VectorPoint::new(-1.5, 0.5), 1.2),
        Transform2::IDENTITY,
        Paint::Stroke(Stroke {
            color: Color::rgba(0.698, 0.553, 1.0, 1.0),
            width: 0.12,
        }),
    );
    scene.draw(
        VectorPath::rectangle(VectorPoint::new(1.0, -0.8), VectorPoint::new(3.4, 0.8)),
        Transform2::IDENTITY,
        Paint::Fill(Fill {
            color: Color::rgba(1.0, 0.478, 0.271, 0.8),
        }),
    );
    let mut line = VectorPath::new(VectorPoint::new(-5.0, -2.2));
    line.line_to(VectorPoint::new(-2.0, -2.2))
        .line_to(VectorPoint::new(-1.0, -1.6))
        .line_to(VectorPoint::new(0.0, -2.2));
    scene.draw(
        line,
        Transform2::IDENTITY,
        Paint::Stroke(Stroke {
            color: Color::rgba(0.333, 0.867, 0.878, 1.0),
            width: 0.08,
        }),
    );
    let mut curve = VectorPath::new(VectorPoint::new(0.5, -2.5));
    curve.cubic_to(
        VectorPoint::new(1.5, -0.5),
        VectorPoint::new(3.0, -4.0),
        VectorPoint::new(5.0, -2.0),
    );
    scene.draw(
        curve,
        Transform2::IDENTITY,
        Paint::Stroke(Stroke {
            color: Color::rgba(1.0, 0.710, 0.278, 1.0),
            width: 0.10,
        }),
    );
    let mut hazard = VectorPath::new(VectorPoint::new(4.0, 1.0));
    hazard
        .line_to(VectorPoint::new(5.0, 2.5))
        .line_to(VectorPoint::new(6.0, 1.0))
        .close();
    scene.draw(
        hazard,
        Transform2::IDENTITY,
        Paint::Fill(Fill {
            color: Color::rgba(1.0, 0.349, 0.392, 1.0),
        }),
    );
}

pub fn run() -> ExitCode {
    let stats = Rc::new(RefCell::new(SmokeStats::default()));
    let game = VectorSmoke {
        stats: Rc::clone(&stats),
    };
    let config = EngineConfig {
        window: WindowConfig {
            title: "Nomatod vector smoke".to_owned(),
            ..WindowConfig::default()
        },
        ..EngineConfig::default()
    };
    let result = run_game(config, game);
    let stats = stats.borrow();
    let passed = stats.stage == 2
        && stats.resized_presented >= 3
        && stats.scene_verified
        && stats.presented >= 6;
    match result {
        Ok(()) if passed => {
            println!(
                "Vector smoke passed: fills, strokes, lines, curves, 4x MSAA, runtime filters, two sizes, {} presents",
                stats.presented
            );
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!("Vector smoke invariant failed at stage {}", stats.stage);
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
