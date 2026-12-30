use std::collections::BTreeSet;
use std::process::ExitCode;

use nomatod::biome1_enemies::Biome1EnemyKind;
use nomatod::biome2_enemies::{Biome2EnemyCatalog, Biome2EnemyKind, validate_biome2_levels};
use nomatod::biome2_runtime::Biome2Encounter;
use nomatod::combat::{CombatTarget, DamagePacket, DamageSource, DamageTarget, EntityId, Team};
use nomatod::content::{ArtifactCatalog, DamageType, Id, Level};
use nomatod::health::Health;
use nomatod::localization::Localizer;
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::physics::{Aabb, Vec2};

const DT: f32 = 1.0 / 60.0;

fn level() -> Result<Level, String> {
    serde_json::from_str(include_str!("../content/biome2_level.json"))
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
    let second = level()?;
    let mut levels = vec![first.clone(), second];
    for order in 3..=5 {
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

fn encounter_for(kind: Biome2EnemyKind) -> Result<Biome2Encounter, String> {
    let mut level = level()?;
    level
        .spawns
        .retain(|spawn| Biome2EnemyKind::from_id(&spawn.enemy_id) == Some(kind));
    for spawn in &mut level.spawns {
        spawn.first_tick = 0;
    }
    Biome2Encounter::from_level(
        &level,
        Biome2EnemyCatalog::load_embedded().map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())
}

fn verify_validation() -> Result<(), String> {
    let levels = campaign_levels()?;
    validate_biome2_levels(&levels).map_err(|error| error.to_string())?;
    if Biome2EnemyKind::ALL.iter().any(|kind| {
        Biome1EnemyKind::ALL
            .iter()
            .any(|other| other.id() == kind.id())
    }) {
        return Err("biome 1 and biome 2 share archetype IDs".to_owned());
    }
    let archetypes: BTreeSet<_> = levels[1]
        .spawns
        .iter()
        .map(|spawn| &spawn.enemy_id)
        .collect();
    if archetypes.len() != 4 {
        return Err("level 2 does not contain four exclusive archetypes".to_owned());
    }
    let mut wrong = levels.clone();
    wrong[0].spawns.push(levels[1].spawns[0].clone());
    if !validate_biome2_levels(&wrong)
        .expect_err("biome 2 enemy on level 1 must fail")
        .to_string()
        .contains("exclusive to level 2")
    {
        return Err("wrong-level diagnostic is unclear".to_owned());
    }
    let mut missing = levels.clone();
    missing[1]
        .spawns
        .retain(|spawn| spawn.enemy_id.0 != "enemy.l2_mortar");
    if validate_biome2_levels(&missing).is_err() {
        return Ok(());
    }
    Err("missing biome 2 archetype was accepted".to_owned())
}

fn verify_timeline_and_visuals() -> Result<usize, String> {
    let mut encounter = Biome2Encounter::from_level(
        &level()?,
        Biome2EnemyCatalog::load_embedded().map_err(|error| error.to_string())?,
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
            .map_err(|error| format!("biome 2 tessellation: {error}"))?;
        if mesh.indices.is_empty()
            || mesh
                .vertices
                .iter()
                .any(|vertex| vertex.position.iter().any(|value| !value.is_finite()))
        {
            return Err("biome 2 produced invalid vector geometry".to_owned());
        }
        rendered += 1;
    }
    Ok(rendered)
}

fn verify_behaviors() -> Result<(), String> {
    let mut charger = encounter_for(Biome2EnemyKind::Charger)?;
    charger.step(target(7.5, 1.0), true, DT).unwrap();
    charger.step(target(7.5, 1.0), true, DT).unwrap();
    if charger
        .enemy(Biome2EnemyKind::Charger)
        .unwrap()
        .actor()
        .character()
        .velocity
        .x
        <= 7.0
    {
        return Err("charger did not dash on the real level geometry".to_owned());
    }

    let mut mortar = encounter_for(Biome2EnemyKind::Mortar)?;
    for _ in 0..37 {
        mortar.step(target(11.0, 3.5), true, DT).unwrap();
    }
    if mortar.combat().area_count() != 3 {
        return Err("mortar did not produce three target areas".to_owned());
    }

    let mut drifter = encounter_for(Biome2EnemyKind::Drifter)?;
    drifter
        .enemy_mut(Biome2EnemyKind::Drifter)
        .unwrap()
        .apply_damage(DamagePacket::new(
            DamageSource {
                entity: EntityId(1),
                team: Team::Player,
            },
            DamageType::Kinetic,
            5.0,
        ))
        .unwrap();
    drifter.step(target(17.0, 4.0), true, DT).unwrap();
    if drifter
        .enemy(Biome2EnemyKind::Drifter)
        .unwrap()
        .actor()
        .body()
        .max
        .x
        >= 12.0
    {
        return Err("drifter did not phase-shift after damage".to_owned());
    }

    let mut minelayer = encounter_for(Biome2EnemyKind::MineLayer)?;
    minelayer.step(target(17.0, 1.0), true, DT).unwrap();
    minelayer.step(target(17.0, 1.0), true, DT).unwrap();
    if minelayer
        .enemy(Biome2EnemyKind::MineLayer)
        .unwrap()
        .actor()
        .character()
        .velocity
        .x
        >= 0.0
    {
        return Err("minelayer did not retreat".to_owned());
    }
    for _ in 0..32 {
        minelayer.step(target(17.0, 1.0), true, DT).unwrap();
    }
    if minelayer
        .enemy(Biome2EnemyKind::MineLayer)
        .unwrap()
        .mines()
        .len()
        != 1
    {
        return Err("minelayer did not place its mine".to_owned());
    }
    let mut health = Health::new(100, 0);
    for _ in 0..47 {
        minelayer.step(target(17.0, 1.0), true, DT).unwrap();
        minelayer.combat_mut().step(DT);
        for hit in minelayer.combat().events() {
            hit.apply(&mut health);
        }
    }
    if health.current != 85 {
        return Err("mine did not detonate exactly once for 15 damage".to_owned());
    }
    Ok(())
}

fn verify_content_links() -> Result<(), String> {
    let localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
        .map_err(|error| error.to_string())?;
    for kind in Biome2EnemyKind::ALL {
        localizer
            .text(&format!("{}.name", kind.id()))
            .map_err(|error| error.to_string())?;
        localizer
            .text(&format!("{}.attack", kind.id()))
            .map_err(|error| error.to_string())?;
    }
    let catalog = ArtifactCatalog::load_embedded().map_err(|error| error.to_string())?;
    if catalog.power_budget(2) <= catalog.power_budget(1) {
        return Err("artifact power does not increase through level 2".to_owned());
    }
    Ok(())
}

fn verify() -> Result<usize, String> {
    verify_validation()?;
    verify_content_links()?;
    let rendered = verify_timeline_and_visuals()?;
    verify_behaviors()?;
    Ok(rendered)
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(rendered) => {
            println!(
                "Biome 2 enemies smoke passed: four exclusive data-driven spawns, dash/mortar/phase/mine, artifact budget, localization, {rendered} vector scenes"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Biome 2 enemies smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
