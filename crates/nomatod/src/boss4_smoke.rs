use std::process::ExitCode;

use nomatod::biome4_enemies::Biome4EnemyCatalog;
use nomatod::biome4_runtime::Biome4Encounter;
use nomatod::combat::{CombatTarget, DamagePacket, DamageSource, DamageTarget, EntityId, Team};
use nomatod::content::{ArtifactCatalog, DamageType, InteractiveKind, Level};
use nomatod::enemy_ai::AiState;
use nomatod::level_runtime::CompiledLevel;
use nomatod::localization::Localizer;
use nomatod::movement::{MovementInput, MovementParameters, OperatorMovement};
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::physics::{Aabb, Vec2};

const DT: f32 = 1.0 / 60.0;

fn level() -> Result<Level, String> {
    serde_json::from_str(include_str!("../content/biome4_level.json"))
        .map_err(|error| error.to_string())
}

fn encounter(level: &Level) -> Result<Biome4Encounter, String> {
    Biome4Encounter::from_level(
        level,
        Biome4EnemyCatalog::load_embedded().map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())
}

fn target(x: f32) -> CombatTarget {
    CombatTarget {
        damage: DamageTarget::new(EntityId(1), Team::Player),
        body: Aabb::new(Vec2::new(x, 1.0), Vec2::new(x + 0.85, 2.9)),
    }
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

fn verify_bypass() -> Result<(), String> {
    let level = level()?;
    if !level.interactives.iter().any(|interactive| {
        matches!(
            &interactive.kind,
            InteractiveKind::BossZone { boss_id } if boss_id.0 == "enemy.boss_forge_colossus"
        )
    }) {
        return Err("level 4 has no Forge Colossus boss zone".to_owned());
    }
    let compiled = CompiledLevel::compile(&level).map_err(|error| error.to_string())?;
    let mut movement = OperatorMovement::new(compiled.player_spawn, MovementParameters::default());
    let mut encounter = encounter(&level)?;
    let mut obstacle_jump = false;
    let mut wall_jump = false;
    let mut upper_jump = false;
    let mut jump_ticks = 0_u16;
    for _ in 0..600 {
        let x = movement.character.body.min.x;
        let mut jump_pressed = false;
        if movement.character.grounded {
            if !obstacle_jump && x > 2.0 {
                obstacle_jump = true;
                jump_pressed = true;
            } else if !wall_jump && x > 8.8 {
                wall_jump = true;
                jump_pressed = true;
            } else if !upper_jump && x > 10.55 {
                upper_jump = true;
                jump_pressed = true;
            }
        }
        if jump_pressed {
            jump_ticks = 24;
        }
        movement.step(
            &compiled.platform,
            MovementInput {
                move_x: 1.0,
                jump_pressed,
                jump_held: jump_ticks > 0,
                drop_pressed: false,
            },
            DT,
        );
        jump_ticks = jump_ticks.saturating_sub(1);
        let body = movement.character.body;
        encounter
            .step_level(
                CombatTarget {
                    damage: DamageTarget::new(EntityId(1), Team::Player),
                    body,
                },
                true,
                DT,
            )
            .map_err(|error| error.to_string())?;
        if encounter.boss().is_some_and(|boss| boss.active()) {
            return Err(format!("upper bypass entered the boss zone at {body:?}"));
        }
        if encounter.evacuated() {
            break;
        }
    }
    if !encounter.evacuated() {
        return Err(format!(
            "upper bypass did not reach extraction; player ended at {:?}",
            movement.character.body
        ));
    }
    if encounter.boss().is_none_or(|boss| boss.active()) {
        return Err("upper bypass activated the optional boss".to_owned());
    }
    if !encounter.boss_rewards().is_empty() {
        return Err("bypass granted a boss reward".to_owned());
    }
    Ok(())
}

fn render(encounter: &mut Biome4Encounter, phase: u8) -> Result<usize, String> {
    if encounter.boss().is_none_or(|boss| boss.phase() != phase) {
        return Err(format!("expected boss phase {phase} before rendering"));
    }
    for viewport in [
        VectorPoint::new(1920.0, 1080.0),
        VectorPoint::new(900.0, 600.0),
    ] {
        let mut scene = Scene::new(
            Color::rgba(0.043, 0.063, 0.094, 1.0),
            Camera2 {
                center: VectorPoint::new(18.0, 3.0),
                viewport,
                world_height: 12.0,
            },
        );
        encounter.draw(&mut scene);
        let mesh = scene
            .tessellate()
            .map_err(|error| format!("boss phase {phase} tessellation: {error}"))?;
        if mesh.indices.is_empty()
            || mesh
                .vertices
                .iter()
                .any(|vertex| vertex.position.iter().any(|value| !value.is_finite()))
        {
            return Err(format!("boss phase {phase} produced invalid geometry"));
        }
    }
    Ok(2)
}

fn verify_fight_and_retry() -> Result<usize, String> {
    let mut level = level()?;
    level.spawns.clear();
    let mut encounter = encounter(&level)?;
    let near = target(17.2);
    encounter.step_level(near, true, DT).unwrap();
    if encounter.boss().is_none_or(|boss| !boss.active()) {
        return Err("entering the boss zone did not engage Forge Colossus".to_owned());
    }
    let phase_zero_telegraph = encounter
        .boss()
        .is_some_and(|boss| boss.actor().ai().state() == AiState::Telegraph);
    let boss_body = encounter.boss().unwrap().actor().body();
    encounter.combat_mut().spawn_projectile(
        boss_body,
        Vec2::ZERO,
        packet(DamageType::Kinetic, 1.0),
        2,
        0,
    );
    encounter.combat_mut().step(DT);
    if !encounter
        .combat()
        .events()
        .iter()
        .any(|hit| hit.target == EntityId(100))
    {
        return Err("boss is absent from the encounter's shared combat world".to_owned());
    }
    for _ in 0..30 {
        encounter.step_level(near, true, DT).unwrap();
    }
    if encounter.combat().melee_count() != 1 {
        return Err("phase 1 did not produce its piston melee attack".to_owned());
    }
    let mut rendered = render(&mut encounter, 0)?;

    encounter
        .boss_mut()
        .unwrap()
        .apply_damage(packet(DamageType::Kinetic, 40.0))
        .unwrap();
    if encounter.boss().unwrap().actor().ai().health().current != 290 {
        return Err("non-preferred specialization did not deal 75% damage".to_owned());
    }
    for _ in 0..3 {
        encounter.step_level(near, true, DT).unwrap();
    }
    encounter
        .boss_mut()
        .unwrap()
        .apply_damage(packet(DamageType::Arcane, 120.0))
        .unwrap();
    if encounter.boss().is_none_or(|boss| {
        boss.phase() != 1
            || boss.preferred_damage() != DamageType::Electric
            || boss.actor().ai().health().current != 110
    }) {
        return Err("Arcane specialization did not trigger Electric phase correctly".to_owned());
    }
    let mut phase_one_telegraph = false;
    let mut saw_rebound = false;
    for _ in 0..45 {
        encounter.step_level(near, true, DT).unwrap();
        phase_one_telegraph |= encounter
            .boss()
            .is_some_and(|boss| boss.actor().ai().state() == AiState::Telegraph);
        saw_rebound |= encounter.boss().is_some_and(|boss| {
            boss.shells()
                .iter()
                .any(|shell| shell.rebounds_remaining == 0)
        });
    }
    if encounter.boss().is_none_or(|boss| boss.shells().len() != 3) {
        return Err("Electric phase did not launch three rebound shells".to_owned());
    }
    for _ in 0..90 {
        encounter.step_level(near, true, DT).unwrap();
        saw_rebound |= encounter.boss().is_some_and(|boss| {
            boss.shells()
                .iter()
                .any(|shell| shell.rebounds_remaining == 0)
        });
    }
    if !saw_rebound || encounter.combat().area_count() == 0 {
        return Err("rebound shells did not rebound and detonate".to_owned());
    }
    rendered += render(&mut encounter, 1)?;

    encounter
        .boss_mut()
        .unwrap()
        .apply_damage(packet(DamageType::Electric, 60.0))
        .unwrap();
    if encounter
        .boss()
        .is_none_or(|boss| boss.phase() != 2 || boss.preferred_damage() != DamageType::Explosive)
    {
        return Err("Electric specialization did not trigger Explosive phase".to_owned());
    }
    let mut phase_two_telegraph = false;
    for _ in 0..45 {
        encounter.step_level(near, true, DT).unwrap();
        phase_two_telegraph |= encounter
            .boss()
            .is_some_and(|boss| boss.actor().ai().state() == AiState::Telegraph);
    }
    if encounter
        .boss()
        .is_none_or(|boss| boss.vulnerable_ticks() == 0)
        || encounter.combat().area_count() < 5
    {
        return Err(
            "Explosive phase did not produce its burst and vulnerability window".to_owned(),
        );
    }
    if !(phase_zero_telegraph && phase_one_telegraph && phase_two_telegraph) {
        return Err("not every boss phase exposed an attack telegraph".to_owned());
    }
    rendered += render(&mut encounter, 2)?;

    encounter
        .boss_mut()
        .unwrap()
        .apply_damage(packet(DamageType::Explosive, 100.0))
        .unwrap();
    for _ in 0..2 {
        encounter.step_level(near, true, DT).unwrap();
    }
    if encounter.boss_rewards().len() != 1
        || encounter.boss_rewards()[0].0 != "artifact.adaptive_core"
    {
        return Err("boss victory did not grant exactly one Adaptive Core".to_owned());
    }

    encounter.retry().unwrap();
    if encounter.ticks() != 0
        || encounter.combat().area_count() != 0
        || !encounter.boss_rewards().is_empty()
        || encounter.boss().is_none_or(|boss| {
            boss.active() || boss.actor().ai().health().current != 320 || boss.phase() != 0
        })
    {
        return Err("retry did not recreate the boss, combat world and rewards".to_owned());
    }
    encounter.step_level(near, true, DT).unwrap();
    encounter
        .boss_mut()
        .unwrap()
        .apply_damage(packet(DamageType::Kinetic, 20.0))
        .unwrap();
    encounter.step_level(near, false, DT).unwrap();
    encounter.retry().unwrap();
    if encounter
        .boss()
        .is_none_or(|boss| boss.active() || boss.actor().ai().health().current != 320)
        || encounter.combat().area_count() != 0
    {
        return Err("death/retry did not fully reset the optional fight".to_owned());
    }
    Ok(rendered)
}

fn verify_content() -> Result<(), String> {
    let localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
        .map_err(|error| error.to_string())?;
    for key in [
        "enemy.boss_forge_colossus.name",
        "enemy.boss_forge_colossus.attack",
    ] {
        localizer.text(key).map_err(|error| error.to_string())?;
    }
    let catalog = ArtifactCatalog::load_embedded().map_err(|error| error.to_string())?;
    if catalog.power_budget(4) <= catalog.power_budget(3) {
        return Err("artifact power does not increase through level 4".to_owned());
    }
    Ok(())
}

fn verify() -> Result<usize, String> {
    verify_content()?;
    verify_bypass()?;
    verify_fight_and_retry()
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(rendered) => {
            println!(
                "Boss 4 smoke passed: playable bypass, shared combat, specialization phases, rebound volley, reward, death/retry, {rendered} vector scenes"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Boss 4 smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
