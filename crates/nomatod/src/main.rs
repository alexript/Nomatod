use std::process::ExitCode;

use nomatod::content::ContentBundle;
use syringa_p::app::{PlatformEvent, WindowAction, WindowConfig, run_window};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.as_slice() {
        [] => {
            println!(
                "Nomatod {} powered by {}",
                env!("CARGO_PKG_VERSION"),
                syringa_p::ENGINE_NAME
            );
            ExitCode::SUCCESS
        }
        [flag, path] if flag == "--validate-content" => validate_content(path),
        [flag] if flag == "--window-smoke" => window_smoke(),
        _ => {
            eprintln!("Usage: nomatod [--validate-content <path> | --window-smoke]");
            ExitCode::from(2)
        }
    }
}

fn validate_content(path: &str) -> ExitCode {
    match ContentBundle::load_json(path) {
        Ok(bundle) => {
            println!(
                "Content valid: {} operators, {} levels, {} enemies",
                bundle.operators.len(),
                bundle.levels.len(),
                bundle.enemies.len()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn window_smoke() -> ExitCode {
    let config = WindowConfig {
        title: "Nomatod".to_owned(),
        ..WindowConfig::default()
    };
    let mut frames = 0_u8;
    let result = run_window(config, move |event, _state| {
        if event == PlatformEvent::RedrawRequested {
            frames += 1;
            if frames == 3 {
                return WindowAction::Exit;
            }
        }
        WindowAction::Continue
    });
    match result {
        Ok(()) => {
            println!("Window smoke passed");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
