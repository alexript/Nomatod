use std::collections::BTreeMap;
use std::process::ExitCode;

use nomatod::campaign_balance::load_campaign_levels;
use nomatod::campaign_routes::{validate_campaign_routes, validate_level_structures};
use nomatod::content::InteractiveKind;

fn verify() -> Result<usize, String> {
    let levels = load_campaign_levels();
    let reports = validate_campaign_routes(&levels).map_err(|error| error.to_string())?;
    if reports.len() != 30 {
        return Err(format!("expected 30 routes, got {}", reports.len()));
    }
    let mut ticks = BTreeMap::new();
    for report in reports {
        *ticks.entry(report.level_id.0).or_insert(0_u32) += report.ticks;
    }
    for (level, total) in ticks {
        println!("{level}: six reproducible operator routes, {total} input ticks");
    }

    let mut invalid = levels;
    invalid[0]
        .interactives
        .retain(|interactive| !matches!(interactive.kind, InteractiveKind::Checkpoint { .. }));
    let error = validate_level_structures(&invalid).expect_err("missing checkpoint must fail");
    if !error.0.contains("checkpoint") {
        return Err(format!(
            "structural failure has unclear diagnostics: {error}"
        ));
    }
    Ok(30)
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(routes) => {
            println!(
                "Campaign routes smoke passed: start/support/checkpoints/rewards/bounds/encounter references, {routes} fixed-tick completions, negative structural check"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Campaign routes smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
