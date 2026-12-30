use std::process::ExitCode;

use nomatod::biome3_enemies::Biome3EnemyKind;
use nomatod::biome4_enemies::{Biome4EnemyCatalog, Biome4EnemyKind, validate_biome4_levels};
use nomatod::biome4_runtime::Biome4Encounter;
use nomatod::combat::{CombatTarget, DamageTarget, EntityId, Team};
use nomatod::content::{ArtifactCatalog, Id, Level};
use nomatod::health::Health;
use nomatod::localization::Localizer;
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::physics::{Aabb, Vec2};

const DT: f32 = 1.0 / 60.0;

fn level() -> Result<Level, String> {
    serde_json::from_str(include_str!("../content/biome4_level.json"))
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
    let mut levels = vec![first.clone(), second, third, level()?];
    let mut fifth = first;
    fifth.id = Id("level.test5".to_owned());
    fifth.order = 5;
    fifth
        .spawns
        .retain(|spawn| spawn.enemy_id.0 == "enemy.skitter");
    levels.push(fifth);
    Ok(levels)
}

fn encounter_for(kind: Biome4EnemyKind) -> Result<Biome4Encounter, String> {
    let mut level = level()?;
    level
        .spawns
        .retain(|spawn| Biome4EnemyKind::from_id(&spawn.enemy_id) == Some(kind));
    for spawn in &mut level.spawns {
        spawn.first_tick = 0;
    }
    Biome4Encounter::from_level(
        &level,
        Biome4EnemyCatalog::load_embedded().map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())
}

fn verify_validation() -> Result<(), String> {
    let levels = campaign_levels()?;
    validate_biome4_levels(&levels).map_err(|error| error.to_string())?;
    if Biome4EnemyKind::ALL.iter().any(|kind| {
        Biome3EnemyKind::ALL
            .iter()
            .any(|other| other.id() == kind.id())
    }) {
        return Err("biome 3 and biome 4 share archetype IDs".to_owned());
    }
    if levels[3].spawns.len() != 4 {
        return Err("level 4 does not contain four exclusive archetypes".to_owned());
    }
    let mut wrong = levels.clone();
    wrong[2].spawns.push(levels[3].spawns[0].clone());
    if !validate_biome4_levels(&wrong)
        .expect_err("biome 4 enemy on level 3 must fail")
        .to_string()
        .contains("exclusive to level 4")
    {
        return Err("wrong-level diagnostic is unclear".to_owned());
    }
    let mut missing = levels.clone();
    missing[3]
        .spawns
        .retain(|spawn| spawn.enemy_id.0 != "enemy.l4_skater");
    if validate_biome4_levels(&missing).is_err() {
        return Ok(());
    }
    Err("missing biome 4 archetype was accepted".to_owned())
}

fn verify_timeline_and_visuals() -> Result<usize, String> {
    let mut encounter = Biome4Encounter::from_level(
        &level()?,
        Biome4EnemyCatalog::load_embedded().map_err(|error| error.to_string())?,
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
            .map_err(|error| format!("biome 4 tessellation: {error}"))?;
        if mesh.indices.is_empty()
            || mesh
                .vertices
                .iter()
                .any(|vertex| vertex.position.iter().any(|value| !value.is_finite()))
        {
            return Err("biome 4 produced invalid vector geometry".to_owned());
        }
        rendered += 1;
    }
    Ok(rendered)
}

fn verify_geometry() -> Result<(), String> {
    let mut rammer = encounter_for(Biome4EnemyKind::Rammer)?;
    for _ in 0..50 {
        rammer.step(target(7.5, 1.0), true, DT).unwrap();
    }
    if rammer.combat().area_count() == 0
        || rammer
            .enemy(Biome4EnemyKind::Rammer)
            .unwrap()
            .actor()
            .body()
            .max
            .x
            > 10.001
    {
        return Err("rammer did not rebound from the level wall".to_owned());
    }

    let mut climber = encounter_for(Biome4EnemyKind::Climber)?;
    let mut health = Health::new(100, 0);
    for _ in 0..70 {
        climber.step(target(9.0, 1.2), true, DT).unwrap();
        climber.combat_mut().step(DT);
        for hit in climber.combat().events() {
            hit.apply(&mut health);
        }
    }
    if health.current == 100 {
        return Err("climber did not hit below its line".to_owned());
    }

    let mut catapult = encounter_for(Biome4EnemyKind::Catapult)?;
    for _ in 0..37 {
        catapult.step(target(17.0, 1.0), true, DT).unwrap();
    }
    if catapult
        .enemy(Biome4EnemyKind::Catapult)
        .unwrap()
        .shells()
        .len()
        != 1
    {
        return Err("catapult did not launch its shell".to_owned());
    }
    for _ in 0..60 {
        catapult.step(target(17.0, 1.0), true, DT).unwrap();
    }
    if !catapult
        .enemy(Biome4EnemyKind::Catapult)
        .unwrap()
        .shells()
        .is_empty()
        || catapult.combat().area_count() == 0
    {
        return Err("catapult shell did not detonate on geometry".to_owned());
    }

    let mut skater = encounter_for(Biome4EnemyKind::Skater)?;
    for _ in 0..15 {
        skater.step(target(16.5, 3.0), true, DT).unwrap();
    }
    if skater
        .enemy(Biome4EnemyKind::Skater)
        .unwrap()
        .actor()
        .body()
        .min
        .y
        >= 3.8
    {
        return Err("skater did not drop through the one-way platform".to_owned());
    }
    for _ in 0..45 {
        skater.step(target(16.5, 3.0), true, DT).unwrap();
    }
    if skater.combat().area_count() == 0 {
        return Err("skater mine did not detonate".to_owned());
    }
    Ok(())
}

fn verify_content_links() -> Result<(), String> {
    let localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
        .map_err(|error| error.to_string())?;
    for kind in Biome4EnemyKind::ALL {
        localizer
            .text(&format!("{}.name", kind.id()))
            .map_err(|error| error.to_string())?;
        localizer
            .text(&format!("{}.attack", kind.id()))
            .map_err(|error| error.to_string())?;
    }
    let catalog = ArtifactCatalog::load_embedded().map_err(|error| error.to_string())?;
    if catalog.power_budget(4) <= catalog.power_budget(3) {
        return Err("artifact power does not increase through level 4".to_owned());
    }
    for reward in &level()?.rewards {
        let artifact = catalog
            .artifacts
            .iter()
            .find(|artifact| artifact.id == *reward)
            .ok_or_else(|| format!("unknown level 4 reward {}", reward.0))?;
        if artifact.quality != 4 {
            return Err("level 4 reward has the wrong quality budget".to_owned());
        }
    }
    Ok(())
}

fn verify() -> Result<usize, String> {
    verify_validation()?;
    verify_content_links()?;
    verify_geometry()?;
    verify_timeline_and_visuals()
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(rendered) => {
            println!(
                "Biome 4 enemies smoke passed: exclusive spawns, wall rebound, downward bolt, ballistic collision, drop-through/mine, artifact/localization budgets, {rendered} vector scenes"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Biome 4 enemies smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
