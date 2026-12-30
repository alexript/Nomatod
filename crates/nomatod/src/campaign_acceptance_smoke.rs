use std::fs;
use std::path::Path;
use std::process::ExitCode;

use nomatod::biome2_enemies::Biome2EnemyCatalog;
use nomatod::biome2_runtime::Biome2Encounter;
use nomatod::biome4_enemies::Biome4EnemyCatalog;
use nomatod::biome4_runtime::Biome4Encounter;
use nomatod::campaign_balance::{balance_operators, load_campaign_levels};
use nomatod::campaign_flow::{CampaignFlow, CampaignState, FlowCommand};
use nomatod::campaign_routes::{run_campaign_route, validate_campaign_routes};
use nomatod::combat::{CombatTarget, DamagePacket, DamageSource, DamageTarget, EntityId, Team};
use nomatod::content::{ArtifactCatalog, ContentBundle, DamageType};
use nomatod::controls::{Action, ControlSettings};
use nomatod::inventory::BrigadeInventory;
use nomatod::save::{SaveData, SaveStore};
use syringa_p::input::{ButtonState, GamepadId, Input};
use syringa_p::physics::{Aabb, Vec2};

#[derive(Clone, Copy)]
enum Source {
    Keyboard,
    Gamepad(GamepadId),
}

#[derive(Debug, PartialEq)]
struct AcceptanceOutcome {
    state: CampaignState,
    completed: usize,
    unlocked: usize,
    artifacts: usize,
    loadouts: usize,
    ticks: u32,
}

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
    source: Source,
    input: &mut Input,
    settings: &ControlSettings,
    flow: &mut CampaignFlow,
    inventory: &mut BrigadeInventory,
    action: Action,
) -> Result<(), String> {
    let binding = &settings.bindings[&action];
    match source {
        Source::Keyboard => input.set_key(binding.keyboard[0], true),
        Source::Gamepad(id) => input.set_gamepad_button(id, binding.gamepad[0], true),
    }
    if settings.action_state(action, &input.snapshot()) != ButtonState::JustPressed {
        return Err(format!("{action:?} did not produce JustPressed"));
    }
    let command = match action {
        Action::Confirm => FlowCommand::Confirm,
        Action::Cancel => FlowCommand::Cancel,
        Action::Pause => FlowCommand::Pause,
        Action::Restart => FlowCommand::Restart,
        Action::Special => FlowCommand::OpenEquipment,
        _ => return Err(format!("unsupported acceptance action {action:?}")),
    };
    flow.command(command, inventory)
        .map_err(|error| error.to_string())?;
    match source {
        Source::Keyboard => input.set_key(binding.keyboard[0], false),
        Source::Gamepad(id) => input.set_gamepad_button(id, binding.gamepad[0], false),
    }
    input.snapshot();
    Ok(())
}

fn verify_boss_rewards() -> Result<(), String> {
    let target = CombatTarget {
        damage: DamageTarget::new(EntityId(1), Team::Player),
        body: Aabb::new(Vec2::new(17.2, 1.0), Vec2::new(18.05, 2.9)),
    };
    let packet = DamagePacket::new(
        DamageSource {
            entity: EntityId(1),
            team: Team::Player,
        },
        DamageType::Arcane,
        400.0,
    );
    let mut level2 = load_campaign_levels().remove(1);
    level2.spawns.clear();
    let mut second = Biome2Encounter::from_level(
        &level2,
        Biome2EnemyCatalog::load_embedded().map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    second.step_level(target, true, 1.0 / 60.0).unwrap();
    second.boss_mut().unwrap().apply_damage(packet).unwrap();
    second.step_level(target, true, 1.0 / 60.0).unwrap();
    if second.boss_rewards().len() != 1 || second.boss_rewards()[0].0 != "artifact.echo_coil" {
        return Err("optional level 2 boss did not grant Echo Coil".to_owned());
    }
    second.retry().unwrap();
    if second
        .boss()
        .is_none_or(|boss| boss.active() || boss.actor().ai().health().current != 180)
    {
        return Err("level 2 boss retry did not reset the fight".to_owned());
    }

    let mut level4 = load_campaign_levels().remove(3);
    level4.spawns.clear();
    let mut fourth = Biome4Encounter::from_level(
        &level4,
        Biome4EnemyCatalog::load_embedded().map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    fourth.step_level(target, true, 1.0 / 60.0).unwrap();
    fourth.boss_mut().unwrap().apply_damage(packet).unwrap();
    fourth.step_level(target, true, 1.0 / 60.0).unwrap();
    if fourth.boss_rewards().len() != 1 || fourth.boss_rewards()[0].0 != "artifact.adaptive_core" {
        return Err("optional level 4 boss did not grant Adaptive Core".to_owned());
    }
    fourth.retry().unwrap();
    if fourth
        .boss()
        .is_none_or(|boss| boss.active() || boss.actor().ai().health().current != 320)
    {
        return Err("level 4 boss retry did not reset the fight".to_owned());
    }
    Ok(())
}

fn run_acceptance(source: Source, root: &Path) -> Result<AcceptanceOutcome, String> {
    let levels = load_campaign_levels();
    let operators = balance_operators();
    let mut inventory = inventory()?;
    let mut flow = CampaignFlow::new(
        levels.iter().map(|level| level.id.clone()).collect(),
        operators
            .iter()
            .map(|operator| operator.id.clone())
            .collect(),
    )
    .map_err(|error| error.to_string())?;
    let settings = ControlSettings::default();
    let mut input = Input::new();
    if let Source::Gamepad(id) = source {
        input.connect_gamepad(id);
    }
    let mut data = SaveData::default();
    let mut ticks = 0;
    tap(
        source,
        &mut input,
        &settings,
        &mut flow,
        &mut inventory,
        Action::Confirm,
    )?;
    for (index, level) in levels.iter().enumerate() {
        flow.select_level(index)
            .map_err(|error| error.to_string())?;
        tap(
            source,
            &mut input,
            &settings,
            &mut flow,
            &mut inventory,
            Action::Confirm,
        )?;
        for _ in 0..6 {
            if flow.selected_operator_index() == index {
                break;
            }
            flow.select_next_operator()
                .map_err(|error| error.to_string())?;
        }
        tap(
            source,
            &mut input,
            &settings,
            &mut flow,
            &mut inventory,
            Action::Confirm,
        )?;
        tap(
            source,
            &mut input,
            &settings,
            &mut flow,
            &mut inventory,
            Action::Confirm,
        )?;
        let attempt_operator = flow.attempt_operator().cloned();
        if attempt_operator != Some(operators[index].id.clone()) {
            return Err(format!("wrong operator locked on level {}", level.order));
        }
        if inventory
            .select_operator(&operators[(index + 1) % 6].id)
            .is_ok()
        {
            return Err("campaign allowed operator change during an attempt".to_owned());
        }
        if index == 0 {
            flow.command(FlowCommand::Died, &mut inventory)
                .map_err(|error| error.to_string())?;
            tap(
                source,
                &mut input,
                &settings,
                &mut flow,
                &mut inventory,
                Action::Restart,
            )?;
            if flow.attempt_operator() != attempt_operator.as_ref() {
                return Err("retry changed the locked attempt operator".to_owned());
            }
        }
        let route = run_campaign_route(level, &operators[index])
            .map_err(|error| format!("{}: {error}", level.id.0))?;
        ticks += route.ticks;
        if level.order == 2 && !route.boss_engaged {
            return Err("level 2 direct route did not engage the optional boss".to_owned());
        }
        if level.order == 4 && route.boss_engaged {
            return Err("level 4 bypass activated the optional boss".to_owned());
        }
        data.artifacts.extend(level.rewards.iter().cloned());
        flow.command(FlowCommand::Evacuated, &mut inventory)
            .map_err(|error| error.to_string())?;
        tap(
            source,
            &mut input,
            &settings,
            &mut flow,
            &mut inventory,
            Action::Confirm,
        )?;
    }
    if flow.state() != CampaignState::CampaignComplete || flow.completed_levels() != 5 {
        return Err("campaign did not reach its final screen".to_owned());
    }
    data.completed_levels = levels.iter().map(|level| level.id.clone()).collect();
    data.unlocked_levels = data.completed_levels.clone();
    data.loadouts = inventory.loadouts().cloned().collect();
    let store = SaveStore::new(root);
    store.save(&data).map_err(|error| error.to_string())?;
    let reopened = store.load().map_err(|error| error.to_string())?;
    if reopened.data != data {
        return Err("reopened campaign save differs from the completed state".to_owned());
    }
    Ok(AcceptanceOutcome {
        state: flow.state(),
        completed: reopened.data.completed_levels.len(),
        unlocked: reopened.data.unlocked_levels.len(),
        artifacts: reopened.data.artifacts.len(),
        loadouts: reopened.data.loadouts.len(),
        ticks,
    })
}

fn verify() -> Result<AcceptanceOutcome, String> {
    if validate_campaign_routes(&load_campaign_levels())
        .map_err(|error| error.to_string())?
        .len()
        != 30
    {
        return Err("not every operator completed every level".to_owned());
    }
    verify_boss_rewards()?;
    let root = Path::new("target/verification/campaign-acceptance");
    let keyboard = run_acceptance(Source::Keyboard, &root.join("keyboard"))?;
    let gamepad = run_acceptance(Source::Gamepad(GamepadId(41)), &root.join("gamepad"))?;
    if keyboard != gamepad {
        return Err(format!(
            "keyboard and gamepad outcomes differ: {keyboard:?} vs {gamepad:?}"
        ));
    }
    Ok(keyboard)
}

pub fn run() -> ExitCode {
    let root = Path::new("target/verification/campaign-acceptance");
    let _ = fs::remove_dir_all(root);
    let result = verify();
    let cleanup = fs::remove_dir_all(root);
    match (result, cleanup) {
        (Ok(outcome), Ok(())) => {
            println!(
                "Campaign acceptance smoke passed: new save to CampaignComplete, death/retry, both optional bosses, all operators on all levels, keyboard/gamepad identical progress, {} artifacts, {} ticks",
                outcome.artifacts, outcome.ticks
            );
            ExitCode::SUCCESS
        }
        (Err(error), _) => {
            eprintln!("Campaign acceptance smoke failed: {error}");
            ExitCode::FAILURE
        }
        (_, Err(error)) => {
            eprintln!("Campaign acceptance cleanup failed: {error}");
            ExitCode::FAILURE
        }
    }
}
