use std::fs;
use std::path::Path;
use std::process::ExitCode;

use nomatod::campaign_balance::{balance_operators, load_campaign_levels};
use nomatod::campaign_flow::{CampaignState, FlowCommand};
use nomatod::campaign_screens::CampaignScreens;
use nomatod::combat::{DamageSource, EntityId, Team};
use nomatod::content::{ArtifactCatalog, ContentBundle, Id, Operator};
use nomatod::controls::{Action, ControlSettings};
use nomatod::health::{ContactDamage, PlayerLife};
use nomatod::inventory::BrigadeInventory;
use nomatod::movement::MovementInput;
use nomatod::save::{SaveData, SaveStore};
use nomatod::vertical_slice::{VerticalSliceInput, VerticalSliceRoom};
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

fn tap(
    input: &mut Input,
    settings: &ControlSettings,
    screens: &mut CampaignScreens,
    inventory: &mut BrigadeInventory,
    action: Action,
) -> Result<(), String> {
    let binding = settings.bindings[&action].keyboard[0];
    input.set_key(binding, true);
    screens
        .handle_input(settings, &input.snapshot(), inventory)
        .map_err(|error| error.to_string())?;
    input.set_key(binding, false);
    input.snapshot();
    Ok(())
}

fn drive_to_evacuation(operator: &Operator) -> Result<VerticalSliceRoom, String> {
    let mut room = VerticalSliceRoom::load_level1_with_operator(operator.clone())
        .map_err(|error| error.to_string())?;
    for tick in 0..2_000 {
        room.step(VerticalSliceInput {
            movement: MovementInput {
                move_x: 1.0,
                jump_pressed: tick % 50 == 0,
                jump_held: tick % 50 < 18,
                drop_pressed: false,
            },
            fire: tick % 12 == 0,
            interact_pressed: false,
            retry_pressed: false,
            ..VerticalSliceInput::default()
        })
        .map_err(|error| error.to_string())?;
        if room.evacuated() {
            return Ok(room);
        }
        if room.session().life != PlayerLife::Alive {
            return Err(format!("{} died during the second strategy", operator.id.0));
        }
    }
    Err("second strategy did not reach evacuation".to_owned())
}

fn verify(root: &Path) -> Result<(), String> {
    let operators = balance_operators();
    let mut screens = CampaignScreens::new(load_campaign_levels(), operators.clone(), 5)
        .map_err(|error| error.to_string())?;
    let mut inventory = inventory()?;
    let settings = ControlSettings::default();
    let mut input = Input::new();
    for _ in 0..3 {
        tap(
            &mut input,
            &settings,
            &mut screens,
            &mut inventory,
            Action::Confirm,
        )?;
    }
    let briefing = screens.briefing();
    if briefing.unknown.len() != 2
        || briefing
            .intel
            .iter()
            .chain(std::iter::once(&briefing.summary))
            .any(|text| text.contains("enemy.") || text.contains("artifact."))
    {
        return Err("briefing exposed exact enemy or reward identifiers".to_owned());
    }
    tap(
        &mut input,
        &settings,
        &mut screens,
        &mut inventory,
        Action::Confirm,
    )?;
    if screens.flow().state() != CampaignState::Playing
        || screens.flow().attempt_operator() != Some(&operators[0].id)
    {
        return Err("first attempt did not preserve the selected operator".to_owned());
    }

    let mut failed_room = VerticalSliceRoom::load_level1_with_operator(operators[0].clone())
        .map_err(|error| error.to_string())?;
    failed_room.session_mut().apply_contact_damage(
        ContactDamage {
            amount: 1_000,
            knockback: syringa_p::physics::Vec2::ZERO,
        },
        0.0,
    );
    failed_room
        .step(VerticalSliceInput::default())
        .map_err(|error| error.to_string())?;
    if failed_room.session().life != PlayerLife::Dead(nomatod::health::DeathCause::Damage) {
        return Err("first attempt did not produce a real failure".to_owned());
    }
    screens
        .flow_mut()
        .command(FlowCommand::Died, &mut inventory)
        .map_err(|error| error.to_string())?;
    screens
        .flow_mut()
        .command(FlowCommand::Cancel, &mut inventory)
        .map_err(|error| error.to_string())?;
    tap(
        &mut input,
        &settings,
        &mut screens,
        &mut inventory,
        Action::Right,
    )?;
    if screens.flow().selected_operator_index() != 1 {
        return Err("between-attempt operator selection did not change".to_owned());
    }
    tap(
        &mut input,
        &settings,
        &mut screens,
        &mut inventory,
        Action::Confirm,
    )?;

    let source = DamageSource {
        entity: EntityId(1),
        team: Team::Player,
    };
    inventory
        .tick_active(true, source)
        .map_err(|error| error.to_string())?;
    let staff_shots = inventory
        .tick_active(false, source)
        .map_err(|error| error.to_string())?;
    let staff_damage: f32 = staff_shots
        .iter()
        .map(|shot| shot.damage.base_amount * shot.damage.specialization_multiplier)
        .sum();
    let prism = Id("artifact.arc_prism".to_owned());
    inventory
        .unlock_artifact(&prism)
        .map_err(|error| error.to_string())?;
    inventory
        .equip(&operators[1].id, &prism)
        .map_err(|error| error.to_string())?;
    let prism_shots = inventory
        .tick_active(true, source)
        .map_err(|error| error.to_string())?;
    let prism_damage: f32 = prism_shots
        .iter()
        .map(|shot| shot.damage.base_amount * shot.damage.specialization_multiplier)
        .sum();
    if prism_damage <= staff_damage {
        return Err(format!(
            "learned equipment did not improve damage: staff={staff_damage}, prism={prism_damage}"
        ));
    }
    tap(
        &mut input,
        &settings,
        &mut screens,
        &mut inventory,
        Action::Confirm,
    )?;
    if inventory.select_operator(&operators[2].id).is_ok()
        || inventory.equip(&operators[0].id, &prism).is_ok()
    {
        return Err("attempt allowed operator or inactive-brigade equipment changes".to_owned());
    }

    let completed_room = drive_to_evacuation(&operators[1])?;
    screens
        .flow_mut()
        .command(FlowCommand::Evacuated, &mut inventory)
        .map_err(|error| error.to_string())?;
    if screens.flow().completed_levels() != 1 || screens.flow().unlocked_levels() != 2 {
        return Err("evacuation did not unlock exactly the next level".to_owned());
    }
    if inventory
        .unlock_artifact(&prism)
        .map_err(|error| error.to_string())?
    {
        return Err("second unlock duplicated an artifact".to_owned());
    }
    screens
        .flow_mut()
        .command(FlowCommand::Confirm, &mut inventory)
        .map_err(|error| error.to_string())?;
    screens.sync_progress();
    if screens.flow().state() != CampaignState::LevelSelect {
        return Err("results did not return to level selection".to_owned());
    }
    let completed: Vec<_> = screens
        .visible_level_items()
        .into_iter()
        .filter(|item| item.completed)
        .map(|item| item.id.0)
        .collect();
    if completed != ["level.vertical_slice"] {
        return Err(format!("completed level list is wrong: {completed:?}"));
    }

    let store = SaveStore::new(root);
    let mut data = SaveData::default();
    data.completed_levels
        .insert(completed_room.level().id.clone());
    data.unlocked_levels
        .insert(completed_room.level().id.clone());
    data.unlocked_levels
        .insert(load_campaign_levels()[1].id.clone());
    data.artifacts = completed_room.session().runtime.collected_artifacts.clone();
    data.loadouts = inventory.loadouts().cloned().collect();
    store.save(&data).map_err(|error| error.to_string())?;
    store.save(&data).map_err(|error| error.to_string())?;
    let loaded = store.load().map_err(|error| error.to_string())?;
    if loaded.data.completed_levels.len() != 1
        || loaded.data.unlocked_levels.len() != 2
        || loaded.data.artifacts.len() != 1
        || loaded.data.loadouts.len() != 6
        || loaded.data != data
    {
        return Err("save duplicated or lost experiment progress".to_owned());
    }
    Ok(())
}

pub fn run() -> ExitCode {
    let root = Path::new("target/verification/experiment-smoke");
    let _ = fs::remove_dir_all(root);
    let result = verify(root);
    let cleanup = fs::remove_dir_all(root);
    match (result, cleanup) {
        (Ok(()), Ok(())) => {
            println!(
                "Experiment smoke passed: incomplete briefing, real failure, operator/equipment strategy change, locked attempt, evacuation, nonduplicated artifacts and save progress"
            );
            ExitCode::SUCCESS
        }
        (Err(error), _) => {
            eprintln!("Experiment smoke failed: {error}");
            ExitCode::FAILURE
        }
        (_, Err(error)) => {
            eprintln!("Experiment smoke cleanup failed: {error}");
            ExitCode::FAILURE
        }
    }
}
