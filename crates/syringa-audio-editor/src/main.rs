use std::error::Error;
use std::process::ExitCode;

use syringa_audio_editor::EditorApp;
use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowSize, WindowState,
    run_game,
};
use syringa_p::graphics::text::VectorFont;
use syringa_p::input::InputSnapshot;
use syringa_p::time::Tick;

struct EditorWindow {
    app: EditorApp,
    font: VectorFont<'static>,
    frames_remaining: Option<u32>,
}

impl Game for EditorWindow {
    fn update(&mut self, _tick: Tick, input: &InputSnapshot) -> WindowAction {
        self.app.tick_live();
        match self.app.handle_input(input) {
            Ok(true) => WindowAction::Exit,
            Ok(false) => WindowAction::Continue,
            Err(error) => {
                eprintln!("Editor input handling failed: {error}");
                WindowAction::Exit
            }
        }
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        self.app.draw(&self.font, frame.scene_mut());
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        match event {
            PlatformEvent::CloseRequested => WindowAction::Exit,
            PlatformEvent::FramePresented => {
                if let Some(remaining) = &mut self.frames_remaining {
                    *remaining = remaining.saturating_sub(1);
                    if *remaining == 0 {
                        return WindowAction::Exit;
                    }
                }
                WindowAction::Continue
            }
            _ => WindowAction::Continue,
        }
    }
}

fn run_editor(window_smoke: bool) -> Result<(), Box<dyn Error>> {
    let font = VectorFont::roboto().map_err(|error| error.to_string())?;
    let app = EditorApp::new(true).map_err(|error| error.to_string())?;
    let peak = app.last_peak;
    let native = app.native_audio_active;
    run_game(
        EngineConfig {
            window: WindowConfig {
                title: if window_smoke {
                    "syringa-p audio editor (window smoke)".to_owned()
                } else {
                    "syringa-p Music & SFX Editor".to_owned()
                },
                size: WindowSize::new(1280, 720),
                ..WindowConfig::default()
            },
            ..EngineConfig::default()
        },
        EditorWindow {
            app,
            font,
            frames_remaining: if window_smoke { Some(12) } else { None },
        },
    )
    .map_err(|error| error.to_string())?;
    if window_smoke {
        println!(
            "Editor window smoke passed: opened window, presented 12 vector text frames, test note peak={peak:.3} (native_audio={native})"
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.as_slice() {
        [flag] if flag == "--window-smoke" => match run_editor(true) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Editor window smoke failed: {error}");
                ExitCode::FAILURE
            }
        },
        [flag] if flag == "--version" => {
            println!(
                "syringa-audio-editor {} ({})",
                env!("CARGO_PKG_VERSION"),
                syringa_p::ENGINE_NAME
            );
            ExitCode::SUCCESS
        }
        [] => match run_editor(false) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Editor failed: {error}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("Usage: syringa-audio-editor [--window-smoke | --version]");
            ExitCode::from(2)
        }
    }
}
