use std::process::ExitCode;

use nomatod::campaign_flow::{CampaignFlow, CampaignState, FlowCommand};
use nomatod::content::{
    ContentBundle, DamageType, GaitStyle, Id, MovementProfile, Operator, OperatorRole,
    VectorAppearance,
};
use nomatod::controls::{Action, ControlSettings};
use nomatod::inventory::BrigadeInventory;
use syringa_p::input::{ButtonState, GamepadId, Input};

#[derive(Clone, Copy)]
enum Source {
    Keyboard,
    Gamepad(GamepadId),
}

fn inventory() -> BrigadeInventory {
    let operators = [OperatorRole::Marksman, OperatorRole::General]
        .into_iter()
        .enumerate()
        .map(|(index, role)| Operator {
            id: Id(format!("operator.op{index}")),
            name: format!("operator.op{index}.name"),
            description: format!("operator.op{index}.description"),
            age: 22,
            role,
            quotes: Vec::new(),
            movement: MovementProfile {
                run_speed: 8.0,
                ground_acceleration: 60.0,
                air_control: 0.5,
                jump_speed: 15.0,
                gait: GaitStyle::Balanced,
            },
            damage_specialization: DamageType::Kinetic,
            starting_artifacts: Vec::new(),
            appearance: VectorAppearance { shapes: Vec::new() },
        })
        .collect();
    BrigadeInventory::from_content(&ContentBundle {
        schema_version: 1,
        operators,
        weapons: Vec::new(),
        artifacts: Vec::new(),
        compatibility: Vec::new(),
        enemies: Vec::new(),
        levels: Vec::new(),
        localizations: Vec::new(),
        music: Vec::new(),
    })
    .unwrap()
}

fn tap(
    input: &mut Input,
    settings: &ControlSettings,
    flow: &mut CampaignFlow,
    inventory: &mut BrigadeInventory,
    visited: &mut Vec<CampaignState>,
    source: Source,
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
    if action == Action::Right {
        flow.select_next_operator()
            .map_err(|error| error.to_string())?;
    } else {
        let command = match action {
            Action::Confirm => FlowCommand::Confirm,
            Action::Cancel => FlowCommand::Cancel,
            Action::Pause => FlowCommand::Pause,
            Action::Restart => FlowCommand::Restart,
            Action::Special => FlowCommand::OpenEquipment,
            _ => return Err(format!("unsupported flow action {action:?}")),
        };
        flow.command(command, inventory)
            .map_err(|error| error.to_string())?;
    }
    visited.push(flow.state());
    match source {
        Source::Keyboard => input.set_key(binding.keyboard[0], false),
        Source::Gamepad(id) => input.set_gamepad_button(id, binding.gamepad[0], false),
    }
    input.snapshot();
    Ok(())
}

fn run_source(source: Source) -> Result<Vec<CampaignState>, String> {
    let settings = ControlSettings::default();
    let mut input = Input::new();
    let mut inventory = inventory();
    let mut flow = CampaignFlow::new(
        vec![Id("level.one".to_owned()), Id("level.two".to_owned())],
        vec![Id("operator.op0".to_owned()), Id("operator.op1".to_owned())],
    )
    .map_err(|error| error.to_string())?;
    let mut visited = vec![flow.state()];
    for action in [
        Action::Confirm,
        Action::Confirm,
        Action::Special,
        Action::Cancel,
        Action::Confirm,
        Action::Confirm,
        Action::Pause,
        Action::Pause,
    ] {
        tap(
            &mut input,
            &settings,
            &mut flow,
            &mut inventory,
            &mut visited,
            source,
            action,
        )?;
    }
    flow.command(FlowCommand::Died, &mut inventory)
        .map_err(|error| error.to_string())?;
    visited.push(flow.state());
    tap(
        &mut input,
        &settings,
        &mut flow,
        &mut inventory,
        &mut visited,
        source,
        Action::Restart,
    )?;
    if flow.attempt_operator().unwrap().0 != "operator.op0" {
        return Err("retry changed the locked attempt operator".to_owned());
    }
    flow.command(FlowCommand::Died, &mut inventory)
        .map_err(|error| error.to_string())?;
    visited.push(flow.state());
    for action in [
        Action::Cancel,
        Action::Right,
        Action::Confirm,
        Action::Confirm,
    ] {
        tap(
            &mut input,
            &settings,
            &mut flow,
            &mut inventory,
            &mut visited,
            source,
            action,
        )?;
    }
    if flow.attempt_operator().unwrap().0 != "operator.op1" {
        return Err("between-attempt operator selection did not change".to_owned());
    }
    flow.command(FlowCommand::Evacuated, &mut inventory)
        .map_err(|error| error.to_string())?;
    visited.push(flow.state());
    tap(
        &mut input,
        &settings,
        &mut flow,
        &mut inventory,
        &mut visited,
        source,
        Action::Confirm,
    )?;
    if flow.unlocked_levels() != 2 {
        return Err("evacuation did not unlock the next level".to_owned());
    }
    Ok(visited)
}

pub fn run() -> ExitCode {
    match (
        run_source(Source::Keyboard),
        run_source(Source::Gamepad(GamepadId(9))),
    ) {
        (Ok(keyboard), Ok(gamepad)) if keyboard == gamepad => {
            println!(
                "Campaign flow smoke passed: keyboard/gamepad identical full cycle, equipment/briefing/pause/retry/operator change/evacuation, {} states",
                keyboard.len()
            );
            ExitCode::SUCCESS
        }
        (Ok(_), Ok(_)) => {
            eprintln!("Campaign flow smoke failed: keyboard and gamepad states differ");
            ExitCode::FAILURE
        }
        (Err(error), _) | (_, Err(error)) => {
            eprintln!("Campaign flow smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
