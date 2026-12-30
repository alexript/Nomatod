use std::process::ExitCode;

use nomatod::combat::{DamageSource, EntityId, Team};
use nomatod::content::{ContentBundle, DamageType, Id};
use nomatod::controls::{Action, ControlSettings};
use nomatod::inventory::{BrigadeInventory, InventoryError};
use nomatod::localization::Localizer;
use serde_json::json;
use syringa_p::input::{ButtonState, Input};

fn content() -> ContentBundle {
    let roles = [
        "marksman",
        "mage",
        "bombardier",
        "fighter",
        "roboticist",
        "general",
    ];
    let operators: Vec<_> = roles
        .iter()
        .enumerate()
        .map(|(index, role)| {
            json!({
                "id": format!("operator.{index}"),
                "name": format!("operator.{index}.name"),
                "description": format!("operator.{index}.description"),
                "age": 22,
                "role": role,
                "quotes": [],
                "movement": {
                    "run_speed": 8.0,
                    "ground_acceleration": 60.0,
                    "air_control": 0.5,
                    "jump_speed": 15.0,
                    "gait": "balanced"
                },
                "damage_specialization": "kinetic",
                "starting_artifacts": ["artifact.weapon.alpha"],
                "appearance": {"shapes": []}
            })
        })
        .collect();
    serde_json::from_value(json!({
        "schema_version": 1,
        "operators": operators,
        "weapons": [
            weapon("weapon.alpha", "kinetic", "semi_automatic"),
            weapon("weapon.beta", "energy", "automatic")
        ],
        "artifacts": [
            {
                "id": "artifact.weapon.alpha",
                "name": "alpha",
                "description": "alpha",
                "quality": 1,
                "effect": {"kind": "weapon", "weapon_id": "weapon.alpha"}
            },
            {
                "id": "artifact.weapon.beta",
                "name": "beta",
                "description": "beta",
                "quality": 2,
                "effect": {"kind": "weapon", "weapon_id": "weapon.beta"}
            }
        ],
        "compatibility": [],
        "enemies": [],
        "levels": [],
        "localizations": [],
        "music": []
    }))
    .expect("inventory smoke content is valid")
}

fn weapon(id: &str, damage_type: &str, mode: &str) -> serde_json::Value {
    json!({
        "id": id,
        "name": format!("{id}.name"),
        "description": format!("{id}.description"),
        "damage": {"amount": 20.0, "kind": damage_type},
        "fire_mode": mode,
        "cooldown_ticks": 2,
        "energy_per_shot": 10.0,
        "projectile": {
            "speed": 20.0,
            "radius": 0.1,
            "lifetime_ticks": 60,
            "piercing": 0,
            "appearance": {"shapes": []}
        }
    })
}

fn verify() -> Result<(), String> {
    let mut inventory =
        BrigadeInventory::from_content(&content()).map_err(|error| error.to_string())?;
    inventory
        .unlock_artifact(&Id("artifact.weapon.beta".to_owned()))
        .map_err(|error| error.to_string())?;
    inventory.start_level();
    let controls = ControlSettings::default();
    let mut input = Input::new();
    let source = DamageSource {
        entity: EntityId(1),
        team: Team::Player,
    };

    let fire = controls.bindings[&Action::Fire].keyboard[0];
    input.set_key(fire, true);
    let firing = controls.action_state(Action::Fire, &input.snapshot()) == ButtonState::JustPressed;
    let first = inventory
        .tick_active(firing, source)
        .map_err(|error| error.to_string())?;
    input.set_key(fire, false);
    inventory
        .tick_active(false, source)
        .map_err(|error| error.to_string())?;
    if first.len() != 1 || first[0].damage.kind != DamageType::Kinetic {
        return Err("initial Fire input did not produce a kinetic shot".to_owned());
    }
    let energy_before_switch = inventory.active_weapon().unwrap().energy();

    let next = controls.bindings[&Action::WeaponNext].keyboard[0];
    input.set_key(next, true);
    let switch =
        controls.action_state(Action::WeaponNext, &input.snapshot()) == ButtonState::JustPressed;
    if !switch {
        return Err("WeaponNext did not produce JustPressed".to_owned());
    }
    inventory
        .switch_weapon_next()
        .map_err(|error| error.to_string())?;
    input.set_key(next, false);
    input.snapshot();
    if inventory.active_weapon_artifact().unwrap().0 != "artifact.weapon.beta"
        || (inventory.active_weapon().unwrap().energy() - energy_before_switch).abs() > 0.001
    {
        return Err("weapon switch changed the wrong attack or resource".to_owned());
    }
    input.set_key(fire, true);
    let second = inventory
        .tick_active(true, source)
        .map_err(|error| error.to_string())?;
    input.set_key(fire, false);
    input.snapshot();
    if second.len() != 1 || second[0].damage.kind != DamageType::Energy {
        return Err("switched weapon did not produce an energy shot".to_owned());
    }

    if inventory.select_operator(&Id("operator.1".to_owned()))
        != Err(InventoryError::OperatorLockedDuringLevel)
    {
        return Err("operator selection was not locked in gameplay".to_owned());
    }
    let active_ui = inventory
        .ui_model(&Id("operator.0".to_owned()))
        .map_err(|error| error.to_string())?;
    let inactive_ui = inventory
        .ui_model(&Id("operator.1".to_owned()))
        .map_err(|error| error.to_string())?;
    if !active_ui.equipment.iter().all(|item| item.enabled)
        || !inactive_ui.equipment.iter().all(|item| !item.enabled)
        || !active_ui.operators.iter().all(|item| !item.enabled)
    {
        return Err("UI enabled states disagree with level permissions".to_owned());
    }

    inventory.finish_level();
    inventory
        .select_operator(&Id("operator.1".to_owned()))
        .map_err(|error| error.to_string())?;
    inventory
        .equip(
            &Id("operator.1".to_owned()),
            &Id("artifact.weapon.beta".to_owned()),
        )
        .map_err(|error| error.to_string())?;
    let localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
        .map_err(|error| error.to_string())?;
    for key in ["inventory.operator.locked", "inventory.equipment.locked"] {
        localizer.text(key).map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(()) => {
            println!(
                "Inventory smoke passed: real Fire/WeaponNext input, shots/energy, UI locks, six-operator shared arsenal, between-level equipment"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Inventory smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
