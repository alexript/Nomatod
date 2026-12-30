use std::process::ExitCode;

use nomatod::campaign_balance::{balance_operators, load_campaign_levels};
use nomatod::campaign_flow::FlowCommand;
use nomatod::campaign_manifest::{CampaignLevelEntry, CampaignManifest};
use nomatod::campaign_screens::CampaignScreens;
use nomatod::content::{ArtifactCatalog, ContentBundle, Id, Level, ResourcePack};
use nomatod::controls::{Action, ControlSettings};
use nomatod::inventory::BrigadeInventory;
use nomatod::level_runtime::CompiledLevel;
use nomatod::movement::{MovementInput, MovementParameters, OperatorMovement};
use syringa_p::input::Input;

fn inventory() -> Result<BrigadeInventory, String> {
    let artifacts = ArtifactCatalog::load_embedded().map_err(|error| error.to_string())?;
    BrigadeInventory::from_content(&ContentBundle {
        schema_version: 1,
        operators: balance_operators(),
        weapons: artifacts.weapons,
        artifacts: artifacts.artifacts,
        compatibility: artifacts.compatibility,
        enemies: Vec::new(),
        levels: load_campaign_levels(),
        localizations: Vec::new(),
        music: Vec::new(),
    })
    .map_err(|error| error.to_string())
}

fn expansion() -> Result<(CampaignManifest, Vec<Level>), String> {
    let mut manifest = CampaignManifest::embedded();
    let base = load_campaign_levels().remove(0);
    let mut entries = Vec::new();
    for level in load_campaign_levels() {
        let entry = manifest
            .levels
            .iter()
            .find(|entry| entry.order == level.order)
            .expect("embedded level entry");
        entries.push((
            entry.path.clone(),
            serde_json::to_vec(&level).map_err(|error| error.to_string())?,
        ));
    }
    for order in 6..=30 {
        let id = Id(format!("level.expansion{order}"));
        let path = format!("expansion/{order}.json");
        let mut level = base.clone();
        level.id = id.clone();
        level.order = order;
        manifest
            .register(CampaignLevelEntry {
                id,
                order,
                path: path.clone(),
                budget: manifest.budget_for_level(order).unwrap(),
            })
            .map_err(|error| error.to_string())?;
        entries.push((
            path,
            serde_json::to_vec(&level).map_err(|error| error.to_string())?,
        ));
    }
    let pack = ResourcePack::from_entries(entries).map_err(|error| error.to_string())?;
    let levels = manifest
        .load_levels(&pack)
        .map_err(|error| error.to_string())?;
    if levels.len() != 30 || levels[29].order != 30 {
        return Err("independent map registration did not produce 30 levels".to_owned());
    }
    Ok((manifest, levels))
}

fn verify_menu(levels: &[Level]) -> Result<(), String> {
    let mut screens = CampaignScreens::new(levels.to_vec(), balance_operators(), 5)
        .map_err(|error| error.to_string())?;
    let mut inventory = inventory()?;
    screens
        .flow_mut()
        .command(FlowCommand::Confirm, &mut inventory)
        .map_err(|error| error.to_string())?;
    for index in 0..29 {
        screens
            .flow_mut()
            .select_level(index)
            .map_err(|error| error.to_string())?;
        for _ in 0..3 {
            screens
                .flow_mut()
                .command(FlowCommand::Confirm, &mut inventory)
                .map_err(|error| error.to_string())?;
        }
        screens
            .flow_mut()
            .command(FlowCommand::Evacuated, &mut inventory)
            .map_err(|error| error.to_string())?;
        screens
            .flow_mut()
            .command(FlowCommand::Confirm, &mut inventory)
            .map_err(|error| error.to_string())?;
    }
    screens.sync_progress();
    let settings = ControlSettings::default();
    let mut input = Input::new();
    for _ in 0..29 {
        input.set_key(settings.bindings[&Action::Down].keyboard[0], true);
        screens
            .handle_input(&settings, &input.snapshot(), &mut inventory)
            .map_err(|error| error.to_string())?;
        input.set_key(settings.bindings[&Action::Down].keyboard[0], false);
        input.snapshot();
    }
    if screens.level_focus() != 29
        || !screens
            .visible_level_items()
            .iter()
            .any(|item| item.order == 30)
        || screens.level_scroll() == 0
    {
        let orders: Vec<_> = screens
            .visible_level_items()
            .into_iter()
            .map(|item| item.order)
            .collect();
        return Err(format!(
            "campaign UI cannot scroll to level 30: focus={}, selected={}, scroll={}, visible={orders:?}",
            screens.level_focus(),
            screens.flow().selected_level().0,
            screens.level_scroll()
        ));
    }
    Ok(())
}

fn verify_level30(level: &Level) -> Result<(), String> {
    let mut compiled = CompiledLevel::compile(level).map_err(|error| error.to_string())?;
    let mut movement = OperatorMovement::new(compiled.player_spawn, MovementParameters::default());
    for tick in 0..300 {
        movement.step(
            &compiled.platform,
            MovementInput {
                move_x: 1.0,
                jump_pressed: tick % 50 == 0,
                jump_held: tick % 50 < 18,
                drop_pressed: false,
            },
            1.0 / 60.0,
        );
        let evacuated = compiled
            .interactions
            .step(&mut compiled.platform, movement.character.body, true, false)
            .iter()
            .any(|event| matches!(event, nomatod::interactions::InteractionEvent::Evacuated(_)));
        if evacuated {
            return Ok(());
        }
    }
    Err("level 30 was not traversable to extraction".to_owned())
}

fn verify() -> Result<(), String> {
    let (manifest, levels) = expansion()?;
    manifest.validate().map_err(|error| error.to_string())?;
    for order in 6..=30 {
        let current = manifest.budget_for_level(order).unwrap();
        let previous = manifest.budget_for_level(order - 1).unwrap();
        if current.normal_health <= previous.normal_health
            || current.normal_attack <= previous.normal_attack
            || current.artifact_quality <= previous.artifact_quality
        {
            return Err(format!("level {order} budget does not grow"));
        }
    }
    verify_menu(&levels)?;
    verify_level30(&levels[29])
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(()) => {
            println!(
                "Campaign manifest smoke passed: independent map registration and budgets through level 30, ResourcePack loading, UI scroll and level 30 extraction"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Campaign manifest smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
