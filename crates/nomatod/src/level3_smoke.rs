use std::process::ExitCode;

use nomatod::bombardier::TessaProfile;
use nomatod::content::{Id, Level, MovementProfile};
use nomatod::fighter::JaeProfile;
use nomatod::generalist::RinProfile;
use nomatod::level3_runtime::{Level3Route, run_level3_route, validate_level3_content};
use nomatod::mage::MiraProfile;
use nomatod::marksman::ArdenProfile;
use nomatod::roboticist::IvoProfile;

fn operators() -> [(&'static str, MovementProfile); 6] {
    [
        ("Arden", ArdenProfile::movement_profile()),
        ("Mira", MiraProfile::movement_profile()),
        ("Tessa", TessaProfile::movement_profile()),
        ("Jae", JaeProfile::movement_profile()),
        ("Ivo", IvoProfile::movement_profile()),
        ("Rin", RinProfile::movement_profile()),
    ]
}

fn verify() -> Result<u32, String> {
    let level: Level = serde_json::from_str(include_str!("../content/biome3_level.json"))
        .map_err(|error| error.to_string())?;
    validate_level3_content(&level).map_err(|error| error.to_string())?;
    let shaped = Id("artifact.shaped_charge".to_owned());
    let arc = Id("artifact.arc_prism".to_owned());
    let mut total_ticks = 0;
    for (name, profile) in operators() {
        for route in [Level3Route::Lower, Level3Route::Upper] {
            let result = run_level3_route(&level, &profile, route)
                .map_err(|error| format!("{name} {route:?}: {error}"))?;
            let expected = match route {
                Level3Route::Lower => &shaped,
                Level3Route::Upper => &arc,
            };
            let other = match route {
                Level3Route::Lower => &arc,
                Level3Route::Upper => &shaped,
            };
            if !result.artifacts.contains(expected) || result.artifacts.contains(other) {
                return Err(format!(
                    "{name} {route:?}: wrong route artifacts {:?}",
                    result.artifacts
                ));
            }
            total_ticks += result.ticks;
        }
    }
    Ok(total_ticks)
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(ticks) => {
            println!(
                "Level 3 smoke passed: four unique enemies, compatible artifact choices, lower/upper routes for six operators, {ticks} input ticks"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Level 3 smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
