use std::process::ExitCode;

use nomatod::bombardier::TessaProfile;
use nomatod::content::{Level, MovementProfile};
use nomatod::fighter::JaeProfile;
use nomatod::generalist::RinProfile;
use nomatod::level2_runtime::{Level2Route, run_level2_route, validate_level2_content};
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
    let level: Level = serde_json::from_str(include_str!("../content/biome2_level.json"))
        .map_err(|error| error.to_string())?;
    validate_level2_content(&level).map_err(|error| error.to_string())?;
    let mut total_ticks = 0;
    for (name, profile) in operators() {
        for route in [Level2Route::Direct, Level2Route::BossBypass] {
            let result = run_level2_route(&level, &profile, route)
                .map_err(|error| format!("{name} {route:?}: {error}"))?;
            if result.boss_defeated {
                return Err(format!(
                    "{name} {route:?}: route defeated the optional boss"
                ));
            }
            match route {
                Level2Route::Direct if !result.boss_engaged => {
                    return Err(format!("{name}: direct route did not engage the boss"));
                }
                Level2Route::BossBypass if result.boss_engaged => {
                    return Err(format!("{name}: upper bypass engaged the boss"));
                }
                _ => {}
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
                "Level 2 smoke passed: four unique enemies, artifact budget, optional boss, direct and bypass routes for six operators, {ticks} input ticks"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Level 2 smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
