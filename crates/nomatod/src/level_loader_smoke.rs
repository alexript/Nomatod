use std::process::ExitCode;

use nomatod::content::*;
use nomatod::level_runtime::CompiledLevel;
use nomatod::movement::{MovementInput, MovementParameters, OperatorMovement};

fn appearance() -> VectorAppearance {
    VectorAppearance {
        shapes: vec![VectorShape::Circle {
            center: Vec2 { x: 0.0, y: 0.0 },
            radius: 1.0,
            style: ShapeStyle {
                fill: Some([0.3, 0.6, 0.8, 1.0]),
                stroke: None,
                stroke_width: 0.0,
            },
        }],
    }
}

fn operators() -> Vec<Operator> {
    let roles = [
        OperatorRole::Marksman,
        OperatorRole::Mage,
        OperatorRole::Bombardier,
        OperatorRole::Fighter,
        OperatorRole::Roboticist,
        OperatorRole::General,
    ];
    roles
        .into_iter()
        .enumerate()
        .map(|(index, role)| Operator {
            id: Id(format!("operator.op{index}")),
            name: format!("operator.{index}.name"),
            description: format!("operator.{index}.description"),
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
            appearance: appearance(),
        })
        .collect()
}

fn level(order: u32) -> Level {
    Level {
        id: Id(format!("level.map{order}")),
        order,
        title: format!("level.{order}.title"),
        briefing: Briefing {
            summary: format!("level.{order}.summary"),
            intel: Vec::new(),
        },
        music_id: Id("music.test".to_owned()),
        bounds: Rect {
            min: Vec2 { x: 0.0, y: 0.0 },
            max: Vec2 { x: 20.0, y: 12.0 },
        },
        player_spawn: Vec2 { x: 1.0, y: 1.0 },
        visual_layers: vec![LevelVisualLayer {
            layer: VisualLayer::Background,
            appearance: appearance(),
        }],
        geometry: vec![CollisionPolygon {
            points: vec![
                Vec2 { x: 0.0, y: 0.0 },
                Vec2 { x: 20.0, y: 0.0 },
                Vec2 { x: 20.0, y: 1.0 },
                Vec2 { x: 0.0, y: 1.0 },
            ],
            material: SurfaceMaterial::Solid,
        }],
        spawns: vec![EnemySpawn {
            enemy_id: Id(format!("enemy.type{order}")),
            position: Vec2 { x: 10.0, y: 1.0 },
            count: 1,
            first_tick: 0,
            interval_ticks: 0,
            trigger: SpawnTrigger::LevelStart,
        }],
        extraction: TriggerZone {
            bounds: Rect {
                min: Vec2 { x: 18.0, y: 1.0 },
                max: Vec2 { x: 19.0, y: 3.0 },
            },
        },
        interactives: Vec::new(),
        rewards: Vec::new(),
    }
}

fn campaign() -> ContentBundle {
    let enemies: Vec<Enemy> = (1..=30)
        .map(|order| Enemy {
            id: Id(format!("enemy.type{order}")),
            name: format!("enemy.{order}.name"),
            boss: false,
            health: 10.0,
            movement: EnemyMovement {
                kind: EnemyMovementKind::Ground,
                speed: 1.0,
                acceleration: 1.0,
                jump_speed: None,
            },
            behavior: Default::default(),
            attacks: Vec::new(),
            appearance: appearance(),
            drops: Vec::new(),
        })
        .collect();
    let operators = operators();
    let levels: Vec<_> = (1..=30).map(level).collect();
    let mut entries = std::collections::BTreeMap::new();
    for operator in &operators {
        entries.insert(operator.name.clone(), operator.name.clone());
        entries.insert(operator.description.clone(), operator.description.clone());
    }
    for enemy in &enemies {
        entries.insert(enemy.name.clone(), enemy.name.clone());
    }
    for level in &levels {
        entries.insert(level.title.clone(), level.title.clone());
        entries.insert(
            level.briefing.summary.clone(),
            level.briefing.summary.clone(),
        );
    }
    ContentBundle {
        schema_version: 1,
        operators,
        weapons: Vec::new(),
        artifacts: Vec::new(),
        compatibility: Vec::new(),
        enemies,
        levels,
        localizations: vec![Localization {
            language: "en".to_owned(),
            plural_rule: PluralRule::English,
            entries,
        }],
        music: vec![MusicScore {
            id: Id("music.test".to_owned()),
            tempo_bpm: 120.0,
            loop_ticks: None,
            patches: vec![FmPatch {
                id: Id("patch.test".to_owned()),
                operators: (0..4)
                    .map(|_| FmOperator {
                        envelope: Envelope {
                            attack_seconds: 0.01,
                            decay_seconds: 0.1,
                            sustain_level: 0.5,
                            release_seconds: 0.1,
                        },
                        frequency_ratio: 1.0,
                        detune_cents: 0.0,
                        level: 0.5,
                    })
                    .collect(),
                modulation: Vec::new(),
            }],
            instructions: vec![MusicInstruction {
                tick: 0,
                command: MusicCommand::End,
            }],
        }],
    }
}

fn expect_error(bundle: &ContentBundle, expected: &str) -> Result<(), String> {
    let error = bundle
        .validate()
        .err()
        .ok_or_else(|| format!("expected validation error containing `{expected}`"))?;
    if error.to_string().contains(expected) {
        Ok(())
    } else {
        Err(format!("expected `{expected}`, got `{error}`"))
    }
}

fn verify() -> Result<(), String> {
    let bundle = campaign();
    bundle.validate().map_err(|error| error.to_string())?;
    let pack = ResourcePack::from_entries([(
        "content.json".to_owned(),
        serde_json::to_vec(&bundle).map_err(|error| error.to_string())?,
    )])
    .map_err(|error| error.to_string())?;
    let registry =
        ResourceRegistry::from_pack(pack, "content.json").map_err(|error| error.to_string())?;
    let level30 = registry
        .level(&Id("level.map30".to_owned()))
        .map_err(|error| error.to_string())?;
    let mut compiled = CompiledLevel::compile(level30).map_err(|error| error.to_string())?;
    let mut movement = OperatorMovement::new(compiled.player_spawn, MovementParameters::default());
    let mut evacuated = false;
    for _ in 0..240 {
        movement.step(
            &compiled.platform,
            MovementInput {
                move_x: 1.0,
                ..MovementInput::default()
            },
            1.0 / 60.0,
        );
        evacuated = compiled
            .interactions
            .step(&mut compiled.platform, movement.character.body, true, false)
            .iter()
            .any(|event| matches!(event, nomatod::interactions::InteractionEvent::Evacuated(_)));
        if evacuated {
            break;
        }
    }
    if !evacuated {
        return Err("data-only level 30 was not traversable to extraction".to_owned());
    }

    let mut invalid = bundle.clone();
    invalid.levels[29].player_spawn.x = 100.0;
    expect_error(&invalid, "levels[29].player_spawn")?;
    let mut invalid = bundle.clone();
    invalid.levels[29].extraction.bounds.min.x = 30.0;
    invalid.levels[29].extraction.bounds.max.x = 31.0;
    expect_error(&invalid, "levels[29].extraction.bounds")?;
    let mut invalid = bundle;
    invalid.levels[29].spawns[0].enemy_id = Id("enemy.missing".to_owned());
    expect_error(&invalid, "unknown enemy")?;

    let mut legacy = serde_json::to_value(level(6)).map_err(|error| error.to_string())?;
    let object = legacy.as_object_mut().unwrap();
    object.remove("player_spawn");
    object.remove("visual_layers");
    let legacy: Level = serde_json::from_value(legacy).map_err(|error| error.to_string())?;
    if legacy.player_spawn != (Vec2 { x: 0.0, y: 0.0 }) || !legacy.visual_layers.is_empty() {
        return Err("legacy level defaults were not restored".to_owned());
    }
    Ok(())
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(()) => {
            println!(
                "Level loader smoke passed: 30 data-only levels, registry validation, level 30 movement/extraction, bounds/ref diagnostics, legacy JSON"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Level loader smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
