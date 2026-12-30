use std::collections::BTreeSet;
use std::process::ExitCode;

use nomatod::biome1_enemies::{Biome1EnemyCatalog, Biome1EnemyKind, validate_biome1_levels};
use nomatod::biome1_runtime::Biome1Encounter;
use nomatod::combat::{CombatTarget, DamagePacket, DamageSource, DamageTarget, EntityId, Team};
use nomatod::content::{ArtifactCatalog, DamageType, Level};
use nomatod::health::Health;
use nomatod::localization::Localizer;
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::physics::{Aabb, Vec2};

const DT: f32 = 1.0 / 60.0;

fn level() -> Result<Level, String> {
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
    let first = level()?;
    let mut levels = vec![first.clone()];
    for order in 2..=5 {
        let mut level = first.clone();
        level.id = nomatod::content::Id(format!("level.test{order}"));
        level.order = order;
        level
            .spawns
            .retain(|spawn| spawn.enemy_id.0 == "enemy.skitter");
        levels.push(level);
    }
    Ok(levels)
}

fn encounter_for(kind: Biome1EnemyKind) -> Result<Biome1Encounter, String> {
    let mut level = level()?;
    level
        .spawns
        .retain(|spawn| Biome1EnemyKind::from_id(&spawn.enemy_id) == Some(kind));
    for spawn in &mut level.spawns {
        spawn.first_tick = 0;
    }
    Biome1Encounter::from_level(
        &level,
        Biome1EnemyCatalog::load_embedded().map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())
}

fn verify_validation() -> Result<(), String> {
    let levels = campaign_levels()?;
    validate_biome1_levels(&levels).map_err(|error| error.to_string())?;
    let first = &levels[0];
    let archetypes: BTreeSet<_> = first.spawns.iter().map(|spawn| &spawn.enemy_id).collect();
    if archetypes.len() != 5 || Biome1EnemyKind::ALL.len() * 5 < archetypes.len() * 3 {
        return Err("level 1 does not meet the unique archetype budget".to_owned());
    }
    let mut wrong_level = levels.clone();
    wrong_level[1].spawns.push(first.spawns[4].clone());
    if validate_biome1_levels(&wrong_level)
        .expect_err("biome 1 enemy on level 2 must fail")
        .to_string()
        .contains("exclusive to level 1")
    {
        let mut missing = levels.clone();
        missing[0]
            .spawns
            .retain(|spawn| spawn.enemy_id.0 != "enemy.l1_evader");
        if validate_biome1_levels(&missing).is_err() {
            return Ok(());
        }
    }
    Err("biome 1 exclusivity validation did not reject invalid campaigns".to_owned())
}

fn verify_timeline_and_visuals() -> Result<usize, String> {
    let mut encounter = Biome1Encounter::from_level(
        &level()?,
        Biome1EnemyCatalog::load_embedded().map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let mut rendered = 0;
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
    for kind in Biome1EnemyKind::ALL {
        if encounter.enemy(kind).is_none() {
            return Err(format!("{} was not spawned from level data", kind.id()));
        }
    }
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
            .map_err(|error| format!("biome 1 tessellation: {error}"))?;
        if mesh.indices.is_empty()
            || mesh
                .vertices
                .iter()
                .any(|vertex| vertex.position.iter().any(|value| !value.is_finite()))
        {
            return Err("biome 1 produced invalid vector geometry".to_owned());
        }
        rendered += 1;
    }
    Ok(rendered)
}

fn verify_behaviors() -> Result<(), String> {
    let mut pouncer = encounter_for(Biome1EnemyKind::Pouncer)?;
    pouncer.step(target(9.0, 1.0), true, DT).unwrap();
    pouncer.step(target(9.0, 1.0), true, DT).unwrap();
    if pouncer
        .enemy(Biome1EnemyKind::Pouncer)
        .unwrap()
        .actor()
        .character()
        .velocity
        .y
        <= 5.0
    {
        return Err("pouncer did not leap on the real level geometry".to_owned());
    }

    let mut evader = encounter_for(Biome1EnemyKind::Evader)?;
    evader.step(target(12.0, 3.5), true, DT).unwrap();
    evader.step(target(12.0, 3.5), true, DT).unwrap();
    if evader
        .enemy(Biome1EnemyKind::Evader)
        .unwrap()
        .actor()
        .character()
        .velocity
        .x
        >= 0.0
    {
        return Err("evader did not retreat from a close player".to_owned());
    }

    let mut warden = encounter_for(Biome1EnemyKind::ZoneWarden)?;
    let mut health = Health::new(100, 0);
    for _ in 0..40 {
        warden.step(target(15.0, 1.0), true, DT).unwrap();
        warden.combat_mut().step(DT);
        for hit in warden.combat().events() {
            hit.apply(&mut health);
        }
    }
    if health.current != 90 {
        return Err("zone warden did not apply its telegraphed area attack".to_owned());
    }

    let mut guardian = encounter_for(Biome1EnemyKind::Guardian)?;
    guardian.step(target(27.0, 1.0), true, DT).unwrap();
    guardian
        .enemy_mut(Biome1EnemyKind::Guardian)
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
    let mut health = Health::new(100, 0);
    for tick in 0..24 {
        let player = if tick >= 18 {
            target(18.5, 1.0)
        } else {
            target(27.0, 1.0)
        };
        guardian.step(player, true, DT).unwrap();
        guardian.combat_mut().step(DT);
        for hit in guardian.combat().events() {
            hit.apply(&mut health);
        }
    }
    if health.current != 88 {
        return Err("guardian counterattack did not hit after its delay".to_owned());
    }
    Ok(())
}

fn verify_content_links() -> Result<(), String> {
    let localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
        .map_err(|error| error.to_string())?;
    for kind in Biome1EnemyKind::ALL {
        localizer
            .text(&format!("{}.name", kind.id()))
            .map_err(|error| error.to_string())?;
        localizer
            .text(&format!("{}.attack", kind.id()))
            .map_err(|error| error.to_string())?;
    }
    let catalog = ArtifactCatalog::load_embedded().map_err(|error| error.to_string())?;
    if catalog.power_budget(1) <= 0.0 {
        return Err("level 1 has no artifact power budget".to_owned());
    }
    for reward in &level()?.rewards {
        let artifact = catalog
            .artifacts
            .iter()
            .find(|artifact| artifact.id == *reward)
            .ok_or_else(|| format!("unknown level 1 reward {}", reward.0))?;
        if artifact.quality > 2 {
            return Err("vertical slice reward exceeds its quality budget".to_owned());
        }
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
                "Biome 1 enemies smoke passed: four data-driven exclusive spawns, tutorial timeline, distance/platform/player-damage reactions, reward/localization validation, {rendered} vector scenes"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Biome 1 enemies smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
