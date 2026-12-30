use std::process::ExitCode;

use nomatod::campaign_balance::{balance_operators, campaign_balance_report, load_campaign_levels};
use nomatod::level2_runtime::{Level2Route, run_level2_route};
use nomatod::level3_runtime::{Level3Route, run_level3_route};
use nomatod::level4_runtime::{Level4Route, run_level4_route};
use nomatod::level5_runtime::run_level5_route;

fn verify() -> Result<u32, String> {
    let levels = load_campaign_levels();
    let reports = campaign_balance_report(&levels).map_err(|error| error.to_string())?;
    for report in &reports {
        println!(
            "{}: mandatory threat {:.1}, optional boss threat {:.1}",
            report.level_id.0, report.mandatory_threat, report.optional_boss_threat
        );
    }
    for power in &reports[4].operators {
        println!(
            "{}: {} DPS {:.2}, {} compatible options",
            power.operator_id.0, power.weapon_id.0, power.damage_per_second, power.options
        );
    }

    let mut ticks = 0;
    for operator in balance_operators() {
        let name = operator.id.0;
        ticks += run_level2_route(&levels[1], &operator.movement, Level2Route::Direct)
            .map_err(|error| format!("{name} level 2: {error}"))?
            .ticks;
        ticks += run_level3_route(&levels[2], &operator.movement, Level3Route::Lower)
            .map_err(|error| format!("{name} level 3: {error}"))?
            .ticks;
        ticks += run_level4_route(&levels[3], &operator.movement, Level4Route::BossBypass)
            .map_err(|error| format!("{name} level 4: {error}"))?
            .ticks;
        ticks += run_level5_route(&levels[4], &operator.movement)
            .map_err(|error| format!("{name} level 5: {error}"))?
            .ticks;
    }
    Ok(ticks)
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(ticks) => {
            println!(
                "Campaign balance smoke passed: rising mandatory/boss threat, six distinct final weapons, compatible upgrades, 24 operator routes, {ticks} input ticks"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Campaign balance smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
