use std::process::ExitCode;

use nomatod::bombardier::TessaProfile;
use nomatod::content::{Id, Level, MovementProfile};
use nomatod::fighter::JaeProfile;
use nomatod::generalist::RinProfile;
use nomatod::level4_runtime::{Level4Route, run_level4_route, validate_level4_content};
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
    let level: Level = serde_json::from_str(include_str!("../content/biome4_level.json"))
        .map_err(|error| error.to_string())?;
    validate_level4_content(&level).map_err(|error| error.to_string())?;
    let reward = Id("artifact.arc_welder".to_owned());
    let mut total_ticks = 0;
    for (name, profile) in operators() {
        for route in [Level4Route::Direct, Level4Route::BossBypass] {
            let result = run_level4_route(&level, &profile, route)
                .map_err(|error| format!("{name} {route:?}: {error}"))?;
            if result.boss_defeated {
                return Err(format!(
                    "{name} {route:?}: route defeated the optional boss"
                ));
            }
            match route {
                Level4Route::Direct if !result.boss_engaged => {
                    return Err(format!("{name}: direct route did not engage the boss"));
                }
                Level4Route::BossBypass if result.boss_engaged => {
                    return Err(format!("{name}: upper bypass engaged the boss"));
                }
                _ => {}
            }
            if !result.artifacts.contains(&reward) {
                return Err(format!("{name} {route:?}: main reward was skipped"));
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
                "Level 4 smoke passed: complex geometry, four unique enemies, artifact budget, optional boss, direct and bypass routes for six operators, {ticks} input ticks"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Level 4 smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
