use std::process::ExitCode;

use nomatod::artifacts::{ArtifactRegistry, ArtifactSlot, Loadout};
use nomatod::content::{
    ArtifactCatalog, ContentBundle, DamageType, GaitStyle, Id, MovementProfile, OPERATOR_IDS,
    Operator, OperatorRole, VectorAppearance,
};
use nomatod::localization::Localizer;

const PROFILES: [(&str, &str, &str, OperatorRole, DamageType); 6] = [
    (
        "operator.arden",
        "artifact.arden_rifle",
        "artifact.needle_carbine",
        OperatorRole::Marksman,
        DamageType::Kinetic,
    ),
    (
        "operator.mira",
        "artifact.mira_staff",
        "artifact.arc_prism",
        OperatorRole::Mage,
        DamageType::Arcane,
    ),
    (
        "operator.tessa",
        "artifact.tessa_mortar",
        "artifact.cluster_launcher",
        OperatorRole::Bombardier,
        DamageType::Explosive,
    ),
    (
        "operator.jae",
        "artifact.jae_gauntlets",
        "artifact.chain_blade",
        OperatorRole::Fighter,
        DamageType::Kinetic,
    ),
    (
        "operator.ivo",
        "artifact.ivo_hive",
        "artifact.arc_welder",
        OperatorRole::Roboticist,
        DamageType::Electric,
    ),
    (
        "operator.rin",
        "artifact.rin_carbine",
        "artifact.multi_tool",
        OperatorRole::General,
        DamageType::Energy,
    ),
];

fn operators() -> Vec<Operator> {
    PROFILES
        .iter()
        .map(|(id, starting, _, role, specialization)| Operator {
            id: Id((*id).to_owned()),
            name: format!("{id}.name"),
            description: format!("{id}.description"),
            age: 22,
            role: *role,
            quotes: Vec::new(),
            movement: MovementProfile {
                run_speed: 8.0,
                ground_acceleration: 60.0,
                air_control: 0.5,
                jump_speed: 15.0,
                gait: GaitStyle::Balanced,
            },
            damage_specialization: *specialization,
            starting_artifacts: vec![Id((*starting).to_owned())],
            appearance: VectorAppearance { shapes: Vec::new() },
        })
        .collect()
}

fn verify() -> Result<Vec<f32>, String> {
    let catalog = ArtifactCatalog::load_embedded().map_err(|error| error.to_string())?;
    if catalog.weapons.len() != 12 || catalog.artifacts.len() != 24 {
        return Err(format!(
            "expected 12 weapons and 24 artifacts, got {} and {}",
            catalog.weapons.len(),
            catalog.artifacts.len()
        ));
    }
    if catalog.level_rewards.len() != 5
        || (1..=5).any(|level| catalog.level_rewards.get(&level).is_none_or(Vec::is_empty))
    {
        return Err("level rewards do not cover levels 1 through 5".to_owned());
    }

    let budgets: Vec<f32> = (1..=5).map(|level| catalog.power_budget(level)).collect();
    if budgets.windows(2).any(|pair| pair[1] <= pair[0]) {
        return Err(format!("power budget does not grow: {budgets:?}"));
    }
    for operator in OPERATOR_IDS {
        if catalog.available_for_operator(operator, 5).len() < 3 {
            return Err(format!("{operator} has fewer than three effective options"));
        }
    }

    let localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
        .map_err(|error| error.to_string())?;
    for key in catalog
        .artifacts
        .iter()
        .flat_map(|artifact| [&artifact.name, &artifact.description])
        .chain(
            catalog
                .weapons
                .iter()
                .flat_map(|weapon| [&weapon.name, &weapon.description]),
        )
    {
        if localizer
            .text(key)
            .map_err(|error| error.to_string())?
            .trim()
            .is_empty()
        {
            return Err(format!("localization key {key} is empty"));
        }
    }

    let content = ContentBundle {
        schema_version: 1,
        operators: operators(),
        weapons: catalog.weapons.clone(),
        artifacts: catalog.artifacts.clone(),
        compatibility: catalog.compatibility.clone(),
        enemies: Vec::new(),
        levels: Vec::new(),
        localizations: Vec::new(),
        music: Vec::new(),
    };
    let registry = ArtifactRegistry::from_content(&content).map_err(|error| error.to_string())?;
    let early_rewards = catalog
        .level_rewards
        .get(&1)
        .ok_or_else(|| "missing level 1 rewards".to_owned())?;
    for (operator, _, alternative, _, _) in PROFILES {
        let operator_id = Id(operator.to_owned());
        let alternative_id = Id(alternative.to_owned());
        let mut loadout = Loadout::new(operator_id);
        registry
            .equip(&mut loadout, &alternative_id)
            .map_err(|error| format!("{operator} cannot equip {alternative}: {error}"))?;
        if loadout.slots.get(&ArtifactSlot::Weapon) != Some(&alternative_id) {
            return Err(format!(
                "{operator} did not equip {alternative} in the weapon slot"
            ));
        }
        registry
            .weapon_for_artifact(&alternative_id)
            .map_err(|error| error.to_string())?;
        if catalog
            .available_for_operator(operator, 1)
            .iter()
            .any(|(artifact, _)| artifact.id == alternative_id)
            || early_rewards.contains(&alternative_id)
        {
            return Err(format!("{alternative} is unlocked too early"));
        }
    }
    Ok(budgets)
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(budgets) => {
            println!(
                "Artifact catalog smoke passed: 12 weapons, 24 artifacts, five reward levels, six alternative loadouts, budgets {budgets:?}"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Artifact catalog smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
