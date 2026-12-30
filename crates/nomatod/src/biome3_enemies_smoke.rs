use std::process::ExitCode;

use nomatod::biome2_enemies::Biome2EnemyKind;
use nomatod::biome3_enemies::{Biome3EnemyCatalog, Biome3EnemyKind, validate_biome3_levels};
use nomatod::biome3_runtime::Biome3Encounter;
use nomatod::combat::{CombatTarget, DamagePacket, DamageSource, DamageTarget, EntityId, Team};
use nomatod::content::{ArtifactCatalog, DamageType, Id, Level};
use nomatod::localization::Localizer;
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::physics::{Aabb, Vec2};

const DT: f32 = 1.0 / 60.0;

fn level() -> Result<Level, String> {
    serde_json::from_str(include_str!("../content/biome3_level.json"))
        .map_err(|error| error.to_string())
}

fn first_level() -> Result<Level, String> {
    serde_json::from_str(include_str!("../content/vertical_slice.json"))
        .map_err(|error| error.to_string())
}

fn second_level() -> Result<Level, String> {
    serde_json::from_str(include_str!("../content/biome2_level.json"))
        .map_err(|error| error.to_string())
}

fn target(x: f32, y: f32) -> CombatTarget {
    CombatTarget {
        damage: DamageTarget::new(EntityId(1), Team::Player),
        body: Aabb::new(Vec2::new(x, y), Vec2::new(x + 1.0, y + 2.0)),
    }
}

fn campaign_levels() -> Result<Vec<Level>, String> {
    let first = first_level()?;
    let mut levels = vec![first.clone(), second_level()?, level()?];
    for order in 4..=5 {
        let mut level = first.clone();
        level.id = Id(format!("level.test{order}"));
        level.order = order;
        level
            .spawns
            .retain(|spawn| spawn.enemy_id.0 == "enemy.skitter");
        levels.push(level);
    }
    Ok(levels)
}

fn encounter_for(kind: Biome3EnemyKind) -> Result<Biome3Encounter, String> {
    let mut level = level()?;
    level
        .spawns
        .retain(|spawn| Biome3EnemyKind::from_id(&spawn.enemy_id) == Some(kind));
    for spawn in &mut level.spawns {
        spawn.first_tick = 0;
    }
    Biome3Encounter::from_level(
        &level,
        Biome3EnemyCatalog::load_embedded().map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())
}

fn packet(kind: DamageType) -> DamagePacket {
    DamagePacket::new(
        DamageSource {
            entity: EntityId(1),
            team: Team::Player,
        },
        kind,
        20.0,
    )
}

fn verify_validation() -> Result<(), String> {
    let levels = campaign_levels()?;
    validate_biome3_levels(&levels).map_err(|error| error.to_string())?;
    if Biome3EnemyKind::ALL.iter().any(|kind| {
        Biome2EnemyKind::ALL
            .iter()
            .any(|other| other.id() == kind.id())
    }) {
        return Err("biome 2 and biome 3 share archetype IDs".to_owned());
    }
    if levels[2].spawns.len() != 4 {
        return Err("level 3 does not contain four exclusive archetypes".to_owned());
    }
    let mut wrong = levels.clone();
    wrong[1].spawns.push(levels[2].spawns[0].clone());
    if !validate_biome3_levels(&wrong)
        .expect_err("biome 3 enemy on level 2 must fail")
        .to_string()
        .contains("exclusive to level 3")
    {
        return Err("wrong-level diagnostic is unclear".to_owned());
    }
    let mut missing = levels.clone();
    missing[2]
        .spawns
        .retain(|spawn| spawn.enemy_id.0 != "enemy.l3_orbit");
    if validate_biome3_levels(&missing).is_err() {
        return Ok(());
    }
    Err("missing biome 3 archetype was accepted".to_owned())
}

fn verify_timeline_and_visuals() -> Result<usize, String> {
    let mut encounter = Biome3Encounter::from_level(
        &level()?,
        Biome3EnemyCatalog::load_embedded().map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    for (deadline, count) in [(0, 1), (90, 2), (180, 3), (270, 4)] {
        while encounter.ticks() < deadline {
            encounter
                .step(target(30.0, 1.0), false, DT)
                .map_err(|error| error.to_string())?;
        }
        if encounter.enemies().len() != count {
            return Err(format!(
                "tick {deadline} spawned {} actors instead of {count}",
                encounter.enemies().len()
            ));
        }
    }
    let mut rendered = 0;
    for viewport in [
        VectorPoint::new(1920.0, 1080.0),
        VectorPoint::new(900.0, 600.0),
    ] {
        let mut scene = Scene::new(
            Color::rgba(0.043, 0.063, 0.094, 1.0),
            Camera2 {
                center: VectorPoint::new(12.0, 4.0),
                viewport,
                world_height: 12.0,
            },
        );
        encounter.draw(&mut scene);
        let mesh = scene
            .tessellate()
            .map_err(|error| format!("biome 3 tessellation: {error}"))?;
        if mesh.indices.is_empty()
            || mesh
                .vertices
                .iter()
                .any(|vertex| vertex.position.iter().any(|value| !value.is_finite()))
        {
            return Err("biome 3 produced invalid vector geometry".to_owned());
        }
        rendered += 1;
    }
    Ok(rendered)
}

fn verify_mitigation() -> Result<(), String> {
    let mut bulwark = encounter_for(Biome3EnemyKind::Bulwark)?;
    bulwark
        .enemy_mut(Biome3EnemyKind::Bulwark)
        .unwrap()
        .apply_damage(packet(DamageType::Kinetic))
        .unwrap();
    if bulwark
        .enemy(Biome3EnemyKind::Bulwark)
        .unwrap()
        .actor()
        .ai()
        .health()
        .current
        != 93
    {
        return Err("bulwark did not reduce kinetic damage to 35%".to_owned());
    }
    for _ in 0..3 {
        bulwark.step(target(30.0, 1.0), false, DT).unwrap();
    }
    bulwark
        .enemy_mut(Biome3EnemyKind::Bulwark)
        .unwrap()
        .apply_damage(packet(DamageType::Arcane))
        .unwrap();
    if bulwark
        .enemy(Biome3EnemyKind::Bulwark)
        .unwrap()
        .actor()
        .ai()
        .health()
        .current
        != 73
    {
        return Err("bulwark blocked a different specialization".to_owned());
    }

    let mut prism = encounter_for(Biome3EnemyKind::Prism)?;
    prism
        .enemy_mut(Biome3EnemyKind::Prism)
        .unwrap()
        .apply_damage(packet(DamageType::Electric))
        .unwrap();
    if prism
        .enemy(Biome3EnemyKind::Prism)
        .unwrap()
        .actor()
        .ai()
        .health()
        .current
        != 57
    {
        return Err("prism did not reduce electric damage to 40%".to_owned());
    }
    for _ in 0..3 {
        prism.step(target(30.0, 1.0), false, DT).unwrap();
    }
    prism
        .enemy_mut(Biome3EnemyKind::Prism)
        .unwrap()
        .apply_damage(packet(DamageType::Kinetic))
        .unwrap();
    if prism
        .enemy(Biome3EnemyKind::Prism)
        .unwrap()
        .actor()
        .ai()
        .health()
        .current
        != 37
    {
        return Err("prism blocked kinetic damage".to_owned());
    }
    Ok(())
}

fn verify_spatial_attacks() -> Result<(), String> {
    let mut orbit = encounter_for(Biome3EnemyKind::Orbit)?;
    orbit.step(target(14.0, 3.5), true, DT).unwrap();
    orbit.step(target(14.0, 3.5), true, DT).unwrap();
    if orbit
        .enemy(Biome3EnemyKind::Orbit)
        .unwrap()
        .actor()
        .character()
        .velocity
        .y
        .abs()
        <= 2.0
    {
        return Err("orbit did not move perpendicular to its target".to_owned());
    }
    for _ in 0..32 {
        orbit.step(target(14.0, 3.5), true, DT).unwrap();
    }
    if orbit.combat().area_count() != 4 {
        return Err("orbit did not emit four radial areas".to_owned());
    }

    let mut spiker = encounter_for(Biome3EnemyKind::Spiker)?;
    for _ in 0..33 {
        spiker.step(target(17.0, 1.0), true, DT).unwrap();
    }
    if spiker.combat().area_count() != 1
        || spiker
            .enemy(Biome3EnemyKind::Spiker)
            .unwrap()
            .spikes()
            .len()
            != 3
    {
        return Err("spiker did not begin its sequence correctly".to_owned());
    }
    let mut counts = Vec::new();
    for _ in 0..21 {
        spiker.step(target(17.0, 1.0), true, DT).unwrap();
        counts.push(spiker.combat().area_count());
        spiker.combat_mut().step(DT);
    }
    if counts
        != [
            1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0,
        ]
    {
        return Err(format!("spiker sequence is incorrect: {counts:?}"));
    }
    Ok(())
}

fn verify_content_links() -> Result<(), String> {
    let localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
        .map_err(|error| error.to_string())?;
    for kind in Biome3EnemyKind::ALL {
        localizer
            .text(&format!("{}.name", kind.id()))
            .map_err(|error| error.to_string())?;
        localizer
            .text(&format!("{}.attack", kind.id()))
            .map_err(|error| error.to_string())?;
    }
    let catalog = ArtifactCatalog::load_embedded().map_err(|error| error.to_string())?;
    if catalog.power_budget(3) <= catalog.power_budget(2) {
        return Err("artifact power does not increase through level 3".to_owned());
    }
    for reward in &level()?.rewards {
        let artifact = catalog
            .artifacts
            .iter()
            .find(|artifact| artifact.id == *reward)
            .ok_or_else(|| format!("unknown level 3 reward {}", reward.0))?;
        if artifact.quality != 3 {
            return Err("level 3 reward has the wrong quality budget".to_owned());
        }
    }
    Ok(())
}

fn verify() -> Result<usize, String> {
    verify_validation()?;
    verify_content_links()?;
    verify_mitigation()?;
    verify_spatial_attacks()?;
    verify_timeline_and_visuals()
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(rendered) => {
            println!(
                "Biome 3 enemies smoke passed: exclusive spawns, specialization mitigation without immunity, orbit/radial areas, sequential spikes, artifact/localization budgets, {rendered} vector scenes"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Biome 3 enemies smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
