use std::process::ExitCode;

use nomatod::bombardier::TessaProfile;
use nomatod::campaign_flow::{CampaignFlow, CampaignState, FlowCommand};
use nomatod::content::{
    ContentBundle, DamageType, GaitStyle, Id, Level, MovementProfile, Operator, OperatorRole,
    VectorAppearance,
};
use nomatod::fighter::JaeProfile;
use nomatod::generalist::RinProfile;
use nomatod::inventory::BrigadeInventory;
use nomatod::level5_runtime::{run_level5_route, validate_level5_content};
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

fn inventory() -> Result<BrigadeInventory, String> {
    let operator = Operator {
        id: Id("operator.test".to_owned()),
        name: "operator.test.name".to_owned(),
        description: "operator.test.description".to_owned(),
        age: 22,
        role: OperatorRole::General,
        quotes: Vec::new(),
        movement: MovementProfile {
            run_speed: 8.0,
            ground_acceleration: 60.0,
            air_control: 0.5,
            jump_speed: 15.0,
            gait: GaitStyle::Balanced,
        },
        damage_specialization: DamageType::Energy,
        starting_artifacts: Vec::new(),
        appearance: VectorAppearance { shapes: Vec::new() },
    };
    BrigadeInventory::from_content(&ContentBundle {
        schema_version: 1,
        operators: vec![operator],
        weapons: Vec::new(),
        artifacts: Vec::new(),
        compatibility: Vec::new(),
        enemies: Vec::new(),
        levels: Vec::new(),
        localizations: Vec::new(),
        music: Vec::new(),
    })
    .map_err(|error| error.to_string())
}

fn verify_campaign_complete() -> Result<(), String> {
    let levels = [
        "level.biome1",
        "level.biome2",
        "level.biome3",
        "level.biome4",
        "level.biome5",
    ]
    .into_iter()
    .map(|id| Id(id.to_owned()))
    .collect();
    let mut inventory = inventory()?;
    let mut flow = CampaignFlow::new(levels, vec![Id("operator.test".to_owned())])
        .map_err(|error| error.to_string())?;
    for index in 0..5 {
        if index == 0 {
            flow.command(FlowCommand::Confirm, &mut inventory)
                .map_err(|error| error.to_string())?;
        }
        flow.select_level(index)
            .map_err(|error| error.to_string())?;
        for _ in 0..3 {
            flow.command(FlowCommand::Confirm, &mut inventory)
                .map_err(|error| error.to_string())?;
        }
        flow.command(FlowCommand::Evacuated, &mut inventory)
            .map_err(|error| error.to_string())?;
        flow.command(FlowCommand::Confirm, &mut inventory)
            .map_err(|error| error.to_string())?;
    }
    if flow.state() != CampaignState::CampaignComplete || flow.completed_levels() != 5 {
        return Err(format!(
            "final evacuation ended in {:?} with {} completed levels",
            flow.state(),
            flow.completed_levels()
        ));
    }
    Ok(())
}

fn verify() -> Result<u32, String> {
    let level: Level = serde_json::from_str(include_str!("../content/biome5_level.json"))
        .map_err(|error| error.to_string())?;
    validate_level5_content(&level).map_err(|error| error.to_string())?;
    let reward = Id("artifact.field_kit".to_owned());
    let mut total_ticks = 0;
    for (name, profile) in operators() {
        let result =
            run_level5_route(&level, &profile).map_err(|error| format!("{name}: {error}"))?;
        if !result.artifacts.contains(&reward) {
            return Err(format!("{name}: final Field Kit was skipped"));
        }
        total_ticks += result.ticks;
    }
    verify_campaign_complete()?;
    Ok(total_ticks)
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(ticks) => {
            println!(
                "Level 5 smoke passed: four unique enemies, final artifacts, six operator evacuations, CampaignComplete screen, {ticks} input ticks"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Level 5 smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
