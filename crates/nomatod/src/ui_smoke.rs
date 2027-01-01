use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use nomatod::localization::Localizer;
use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowSize, WindowState,
    run_game,
};
use syringa_p::graphics::Color;
use syringa_p::graphics::text::{TextAlign, TextRun, TextStyle, VectorFont};
use syringa_p::graphics::ui::{self, UiIcon, UiRect};
use syringa_p::graphics::vector::VectorPoint;
use syringa_p::input::InputSnapshot;
use syringa_p::time::Tick;

#[derive(Default)]
struct SmokeStats {
    stage: u8,
    presented: u32,
    resized_presented: u32,
    lines: usize,
    mesh_ok: bool,
}

struct UiSmoke {
    font: VectorFont<'static>,
    localizer: Localizer,
    stats: Rc<RefCell<SmokeStats>>,
}

impl Game for UiSmoke {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        WindowAction::Continue
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        let scene = frame.scene_mut();
        scene.clear = Color::rgba(0.043, 0.063, 0.094, 1.0);
        ui::panel(
            scene,
            UiRect::new(VectorPoint::new(-6.0, -4.0), VectorPoint::new(6.0, 4.0)),
            true,
        );
        ui::health(
            scene,
            UiRect::new(VectorPoint::new(-5.0, -2.0), VectorPoint::new(-1.0, -1.6)),
            65.0,
            100.0,
        );
        ui::energy(
            scene,
            UiRect::new(VectorPoint::new(-5.0, -3.0), VectorPoint::new(-1.0, -2.7)),
            0.7,
        );
        ui::cooldown(scene, VectorPoint::new(0.0, -2.0), 0.6, 0.6);
        for (index, icon) in [UiIcon::Confirm, UiIcon::GamepadSouth, UiIcon::Warning]
            .into_iter()
            .enumerate()
        {
            ui::icon(scene, icon, VectorPoint::new(2.0 + index as f32, -2.0), 0.7);
        }
        let text = self.localizer.text("operator.tessa.description").unwrap();
        let layout = TextRun {
            origin: VectorPoint::new(-2.0, 0.5),
            color: Color::rgba(0.96, 0.97, 0.98, 1.0),
            style: TextStyle {
                font_size: 0.35,
                line_height: 0.5,
                max_width: Some(4.0),
                align: TextAlign::Center,
            },
        }
        .draw(&self.font, scene, text);
        let mut stats = self.stats.borrow_mut();
        stats.lines = layout.lines.len();
        stats.mesh_ok = scene
            .tessellate()
            .is_ok_and(|mesh| !mesh.indices.is_empty());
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

pub fn run() -> ExitCode {
    let stats = Rc::new(RefCell::new(SmokeStats::default()));
    let game = UiSmoke {
        font: VectorFont::neurocast().unwrap(),
        localizer: Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
            .unwrap(),
        stats: Rc::clone(&stats),
    };
    let config = EngineConfig {
        window: WindowConfig {
            title: "Nomatod UI smoke".to_owned(),
            ..WindowConfig::default()
        },
        ..EngineConfig::default()
    };
    let result = run_game(config, game);
    let stats = stats.borrow();
    let passed = stats.stage == 2
        && stats.resized_presented >= 3
        && stats.lines > 1
        && stats.mesh_ok
        && stats.presented >= 6;
    match result {
        Ok(()) if passed => {
            println!(
                "UI smoke passed: vector text, {} wrapped lines, panels, icons, indicators, two sizes",
                stats.lines
            );
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!("UI smoke invariant failed at stage {}", stats.stage);
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
