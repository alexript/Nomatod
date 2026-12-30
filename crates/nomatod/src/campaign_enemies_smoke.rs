use std::process::ExitCode;

use nomatod::campaign_enemies::{
    EnemyBehaviorCatalog, LevelEnemyReport, load_enemy_definitions, validate_campaign_enemies,
    validate_campaign_enemies_with,
};
use nomatod::content::{ArtifactCatalog, Level};

fn levels() -> Result<Vec<Level>, String> {
    [
        include_str!("../content/vertical_slice.json"),
        include_str!("../content/biome2_level.json"),
        include_str!("../content/biome3_level.json"),
        include_str!("../content/biome4_level.json"),
        include_str!("../content/biome5_level.json"),
    ]
    .into_iter()
    .map(|json| serde_json::from_str(json).map_err(|error| error.to_string()))
    .collect()
}

fn verify() -> Result<Vec<LevelEnemyReport>, String> {
    let levels = levels()?;
    let reports = validate_campaign_enemies(&levels).map_err(|error| error.to_string())?;
    if reports.len() != 5 || reports.iter().any(|report| report.ratio < 0.6) {
        return Err("campaign uniqueness report is incomplete".to_owned());
    }

    let mut invalid = EnemyBehaviorCatalog::load_embedded().map_err(|error| error.to_string())?;
    for record in &mut invalid.enemies {
        if matches!(
            record.enemy_id.0.as_str(),
            "enemy.l1_pouncer" | "enemy.l1_evader"
        ) {
            record.exclusive_to = None;
        }
    }
    let error = validate_campaign_enemies_with(
        &levels,
        &load_enemy_definitions().map_err(|error| error.to_string())?,
        &invalid,
        &ArtifactCatalog::load_embedded().map_err(|error| error.to_string())?,
    )
    .expect_err("a campaign below the uniqueness threshold must fail CI validation");
    if !error.0.contains("below 60%") {
        return Err(format!(
            "threshold failure has unclear diagnostics: {error}"
        ));
    }
    Ok(reports)
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(reports) => {
            for report in reports {
                println!("{report}");
            }
            println!(
                "Campaign enemies smoke passed: 24 behavior IDs, bosses included, artifact/damage/resistance budgets, negative threshold check"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Campaign enemies smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
