use std::process::ExitCode;

use nomatod::biome4_enemies::Biome4EnemyKind;
use nomatod::biome5_enemies::{Biome5EnemyCatalog, Biome5EnemyKind, validate_biome5_levels};
use nomatod::biome5_runtime::Biome5Encounter;
use nomatod::combat::{CombatTarget, DamagePacket, DamageSource, DamageTarget, EntityId, Team};
use nomatod::content::{ArtifactCatalog, DamageType, Id, Level};
use nomatod::localization::Localizer;
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::physics::{Aabb, Vec2};

const DT: f32 = 1.0 / 60.0;

fn level() -> Result<Level, String> {
    serde_json::from_str(include_str!("../content/biome5_level.json"))
        .map_err(|error| error.to_string())
}

fn first_level() -> Result<Level, String> {
    serde_json::from_str(include_str!("../content/vertical_slice.json"))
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
    let second: Level = serde_json::from_str(include_str!("../content/biome2_level.json"))
        .map_err(|error| error.to_string())?;
    let third: Level = serde_json::from_str(include_str!("../content/biome3_level.json"))
        .map_err(|error| error.to_string())?;
    let fourth: Level = serde_json::from_str(include_str!("../content/biome4_level.json"))
        .map_err(|error| error.to_string())?;
    let mut levels = vec![first.clone(), second, third, fourth];
    let mut common = first;
    common.id = Id("level.common".to_owned());
    common.order = 4;
    common
        .spawns
        .retain(|spawn| spawn.enemy_id.0 == "enemy.skitter");
    levels.insert(3, common);
    levels.push(level()?);
    Ok(levels)
}

fn encounter_for(kind: Biome5EnemyKind) -> Result<Biome5Encounter, String> {
    let mut level = level()?;
    level
        .spawns
        .retain(|spawn| Biome5EnemyKind::from_id(&spawn.enemy_id) == Some(kind));
    for spawn in &mut level.spawns {
        spawn.first_tick = 0;
    }
    Biome5Encounter::from_level(
        &level,
        Biome5EnemyCatalog::load_embedded().map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())
}

fn packet(kind: DamageType, amount: f32) -> DamagePacket {
    DamagePacket::new(
        DamageSource {
            entity: EntityId(1),
            team: Team::Player,
        },
        kind,
        amount,
    )
}

fn verify_validation() -> Result<(), String> {
    let levels = campaign_levels()?;
    validate_biome5_levels(&levels).map_err(|error| error.to_string())?;
    if Biome5EnemyKind::ALL.iter().any(|kind| {
        Biome4EnemyKind::ALL
            .iter()
            .any(|other| other.id() == kind.id())
    }) {
        return Err("biome 4 and biome 5 share archetype IDs".to_owned());
    }
    if levels[5].spawns.len() != 4 {
        return Err("level 5 does not contain four exclusive archetypes".to_owned());
    }
    let mut wrong = levels.clone();
    wrong[3].spawns.push(levels[5].spawns[0].clone());
    if !validate_biome5_levels(&wrong)
        .expect_err("biome 5 enemy on level 4 must fail")
        .to_string()
        .contains("exclusive to level 5")
    {
        return Err("wrong-level diagnostic is unclear".to_owned());
    }
    let mut missing = levels.clone();
    missing[5]
        .spawns
        .retain(|spawn| spawn.enemy_id.0 != "enemy.l5_harbinger");
    if validate_biome5_levels(&missing).is_err() {
        return Ok(());
    }
    Err("missing biome 5 archetype was accepted".to_owned())
}

fn verify_timeline_and_visuals() -> Result<usize, String> {
    let mut encounter = Biome5Encounter::from_level(
        &level()?,
        Biome5EnemyCatalog::load_embedded().map_err(|error| error.to_string())?,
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
            .map_err(|error| format!("biome 5 tessellation: {error}"))?;
        if mesh.indices.is_empty()
            || mesh
                .vertices
                .iter()
                .any(|vertex| vertex.position.iter().any(|value| !value.is_finite()))
        {
            return Err("biome 5 produced invalid vector geometry".to_owned());
        }
        rendered += 1;
    }
    Ok(rendered)
}

fn verify_specializations() -> Result<(), String> {
    let mut aegis = encounter_for(Biome5EnemyKind::Aegis)?;
    aegis
        .enemy_mut(Biome5EnemyKind::Aegis)
        .unwrap()
        .apply_damage(packet(DamageType::Kinetic, 20.0))
        .unwrap();
    if aegis
        .enemy(Biome5EnemyKind::Aegis)
        .unwrap()
        .actor()
        .ai()
        .health()
        .current
        != 120
    {
        return Err("aegis did not reduce kinetic damage".to_owned());
    }
    for _ in 0..3 {
        aegis.step(target(30.0, 1.0), false, DT).unwrap();
    }
    aegis
        .enemy_mut(Biome5EnemyKind::Aegis)
        .unwrap()
        .apply_damage(packet(DamageType::Arcane, 20.0))
        .unwrap();
    if aegis
        .enemy(Biome5EnemyKind::Aegis)
        .unwrap()
        .actor()
        .ai()
        .health()
        .current
        != 100
    {
        return Err("aegis blocked arcane damage".to_owned());
    }

    let mut nullifier = encounter_for(Biome5EnemyKind::Nullifier)?;
    nullifier
        .enemy_mut(Biome5EnemyKind::Nullifier)
        .unwrap()
        .apply_damage(packet(DamageType::Energy, 20.0))
        .unwrap();
    if nullifier
        .enemy(Biome5EnemyKind::Nullifier)
        .unwrap()
        .actor()
        .ai()
        .health()
        .current
        != 70
    {
        return Err("nullifier did not reduce energy damage".to_owned());
    }
    for _ in 0..3 {
        nullifier.step(target(30.0, 1.0), false, DT).unwrap();
    }
    nullifier
        .enemy_mut(Biome5EnemyKind::Nullifier)
        .unwrap()
        .apply_damage(packet(DamageType::Kinetic, 20.0))
        .unwrap();
    if nullifier
        .enemy(Biome5EnemyKind::Nullifier)
        .unwrap()
        .actor()
        .ai()
        .health()
        .current
        != 50
    {
        return Err("nullifier blocked kinetic damage".to_owned());
    }
    nullifier.step(target(17.0, 4.0), true, DT).unwrap();
    if nullifier
        .enemy(Biome5EnemyKind::Nullifier)
        .unwrap()
        .actor()
        .body()
        .max
        .x
        >= 9.0
    {
        return Err("nullifier did not phase-shift after damage".to_owned());
    }
    Ok(())
}

fn verify_phases() -> Result<(), String> {
    let mut overlord = encounter_for(Biome5EnemyKind::Overlord)?;
    for _ in 0..3 {
        overlord.step(target(13.5, 1.0), true, DT).unwrap();
    }
    if overlord
        .enemy(Biome5EnemyKind::Overlord)
        .unwrap()
        .actor()
        .character()
        .velocity
        .x
        <= 7.0
    {
        return Err("overlord did not dash in phase one".to_owned());
    }
    for _ in 0..30 {
        overlord.step(target(13.5, 1.0), true, DT).unwrap();
    }
    overlord
        .enemy_mut(Biome5EnemyKind::Overlord)
        .unwrap()
        .apply_damage(packet(DamageType::Arcane, 60.0))
        .unwrap();
    for _ in 0..80 {
        overlord.step(target(13.5, 1.0), true, DT).unwrap();
    }
    if overlord.combat().area_count() != 4 {
        return Err("overlord did not switch to radial areas at half health".to_owned());
    }

    let mut harbinger = encounter_for(Biome5EnemyKind::Harbinger)?;
    for _ in 0..2 {
        harbinger.step(target(17.0, 3.5), true, DT).unwrap();
    }
    if harbinger
        .enemy(Biome5EnemyKind::Harbinger)
        .unwrap()
        .actor()
        .character()
        .velocity
        .y
        .abs()
        <= 2.0
    {
        return Err("harbinger did not orbit".to_owned());
    }
    for _ in 0..34 {
        harbinger.step(target(17.0, 3.5), true, DT).unwrap();
    }
    if harbinger.combat().area_count() != 4
        || harbinger
            .enemy(Biome5EnemyKind::Harbinger)
            .unwrap()
            .vulnerable_ticks()
            == 0
    {
        return Err("harbinger did not burst and open its vulnerability window".to_owned());
    }
    harbinger
        .enemy_mut(Biome5EnemyKind::Harbinger)
        .unwrap()
        .apply_damage(packet(DamageType::Kinetic, 20.0))
        .unwrap();
    if harbinger
        .enemy(Biome5EnemyKind::Harbinger)
        .unwrap()
        .actor()
        .ai()
        .health()
        .current
        != 60
    {
        return Err("harbinger did not take 150% damage in its window".to_owned());
    }
    for _ in 0..27 {
        harbinger.step(target(17.0, 3.5), true, DT).unwrap();
    }
    harbinger
        .enemy_mut(Biome5EnemyKind::Harbinger)
        .unwrap()
        .apply_damage(packet(DamageType::Kinetic, 20.0))
        .unwrap();
    if harbinger
        .enemy(Biome5EnemyKind::Harbinger)
        .unwrap()
        .actor()
        .ai()
        .health()
        .current
        != 40
    {
        return Err("harbinger did not return to normal damage after its window".to_owned());
    }
    Ok(())
}

fn verify_content_links() -> Result<(), String> {
    let localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
        .map_err(|error| error.to_string())?;
    for kind in Biome5EnemyKind::ALL {
        localizer
            .text(&format!("{}.name", kind.id()))
            .map_err(|error| error.to_string())?;
        localizer
            .text(&format!("{}.attack", kind.id()))
            .map_err(|error| error.to_string())?;
    }
    let catalog = ArtifactCatalog::load_embedded().map_err(|error| error.to_string())?;
    if catalog.power_budget(5) <= catalog.power_budget(4) {
        return Err("artifact power does not increase through level 5".to_owned());
    }
    for reward in &level()?.rewards {
        let artifact = catalog
            .artifacts
            .iter()
            .find(|artifact| artifact.id == *reward)
            .ok_or_else(|| format!("unknown level 5 reward {}", reward.0))?;
        if artifact.quality != 5 {
            return Err("level 5 reward has the wrong quality budget".to_owned());
        }
    }
    Ok(())
}

fn verify() -> Result<usize, String> {
    verify_validation()?;
    verify_content_links()?;
    verify_specializations()?;
    verify_phases()?;
    verify_timeline_and_visuals()
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(rendered) => {
            println!(
                "Biome 5 enemies smoke passed: exclusive spawns, specialization weaknesses, phase shift, Overlord phases, Harbinger vulnerability window, artifact/localization budgets, {rendered} vector scenes"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Biome 5 enemies smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
