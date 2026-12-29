use std::process::ExitCode;

use nomatod::content::ContentBundle;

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
        _ => {
            eprintln!("Usage: nomatod [--validate-content <path>]");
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
