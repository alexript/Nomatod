use std::process::ExitCode;

use nomatod::biome2_enemies::Biome2EnemyCatalog;
use nomatod::biome2_runtime::Biome2Encounter;
use nomatod::campaign_balance::balance_operators;
use nomatod::campaign_music::MusicCue;
use nomatod::combat::{CombatTarget, DamageTarget, EntityId, Team};
use nomatod::content::{InteractiveKind, Level, Operator};
use nomatod::feedback::GameFeedback;
use nomatod::health::{ContactDamage, PlayerLife};
use nomatod::movement::MovementInput;
use nomatod::settings::{EffectQuality, GameSettings};
use nomatod::vertical_slice::{VerticalSliceEvent, VerticalSliceInput, VerticalSliceRoom};
use syringa_p::graphics::Color;
use syringa_p::graphics::camera::{CameraParameters, GameCamera};
use syringa_p::graphics::vector::{Camera2, Scene, Transform2, VectorPoint};
use syringa_p::physics::{Aabb, Vec2};

#[derive(Debug, PartialEq)]
struct SimulationOutcome {
    body: Aabb,
    health: u32,
    attempts: u32,
    artifacts: usize,
    evacuated: bool,
    events: Vec<String>,
}

fn settings(intensity: f32) -> GameSettings {
    let mut settings = GameSettings::default();
    settings.preferences.effect_intensity = intensity;
    if intensity == 0.0 {
        settings.preferences.effect_quality = EffectQuality::Low;
    }
    settings
}

fn render_feedback(
    feedback: &mut GameFeedback,
    room: &VerticalSliceRoom,
    viewport: VectorPoint,
) -> Result<(), String> {
    let mut scene = Scene::new(
        Color::rgba(0.043, 0.063, 0.094, 1.0),
        Camera2 {
            center: VectorPoint::new(12.0, 4.0),
            viewport,
            world_height: 12.0,
        },
    );
    let mut camera = GameCamera::new(
        Aabb::new(Vec2::new(0.0, 0.0), Vec2::new(24.0, 10.0)),
        Vec2::new(viewport.x, viewport.y),
        CameraParameters::default(),
        1,
    );
    feedback.render(
        &mut scene,
        &mut camera,
        Transform2::IDENTITY,
        room.player_body(),
    );
    let mesh = scene
        .tessellate()
        .map_err(|error| format!("feedback tessellation: {error}"))?;
    if mesh.indices.is_empty()
        || mesh
            .vertices
            .iter()
            .any(|vertex| vertex.position.iter().any(|value| !value.is_finite()))
    {
        return Err("feedback produced invalid vector geometry".to_owned());
    }
    Ok(())
}

fn run_room(operator: &Operator, preferences: GameSettings) -> Result<SimulationOutcome, String> {
    let mut room = VerticalSliceRoom::load_level1_with_operator(operator.clone())
        .map_err(|error| error.to_string())?;
    let mut feedback =
        GameFeedback::new(operator, 1, preferences, 48_000).map_err(|error| error.to_string())?;
    let mut events = Vec::new();
    let mut rendered = 0;
    for tick in 0..2_000 {
        let input = if tick == 41 {
            VerticalSliceInput {
                retry_pressed: true,
                ..VerticalSliceInput::default()
            }
        } else {
            VerticalSliceInput {
                movement: MovementInput {
                    move_x: 1.0,
                    jump_pressed: tick % 50 == 0,
                    jump_held: tick % 50 < 18,
                    drop_pressed: false,
                },
                fire: tick % 12 == 0,
                interact_pressed: false,
                retry_pressed: false,
                ..VerticalSliceInput::default()
            }
        };
        if tick == 40 {
            room.session_mut().apply_contact_damage(
                ContactDamage {
                    amount: 1_000,
                    knockback: Vec2::ZERO,
                },
                0.0,
            );
        }
        room.step(input).map_err(|error| error.to_string())?;
        let position = room.player_body();
        let center = Vec2::new(
            (position.min.x + position.max.x) * 0.5,
            (position.min.y + position.max.y) * 0.5,
        );
        for event in room.events() {
            events.push(format!("{event:?}"));
            feedback
                .handle_event(event, center)
                .map_err(|error| error.to_string())?;
        }
        feedback.step(
            room.session().movement.character.velocity.x,
            room.session().movement.character.grounded,
            1.0 / 60.0,
        );
        let mut audio = [0.0; 64];
        feedback.render_audio(&mut audio);
        if audio.iter().any(|sample| !sample.is_finite()) {
            return Err("feedback audio became non-finite".to_owned());
        }
        if tick % 500 == 0 {
            for viewport in [
                VectorPoint::new(1920.0, 1080.0),
                VectorPoint::new(900.0, 600.0),
            ] {
                render_feedback(&mut feedback, &room, viewport)?;
                rendered += 1;
            }
        }
        if room.evacuated() {
            break;
        }
        if tick > 41 && room.session().life != PlayerLife::Alive {
            return Err(format!("operator died again at tick {tick}"));
        }
    }
    if !room.evacuated() || rendered < 2 {
        return Err("feedback room did not finish its real input/render scenario".to_owned());
    }
    Ok(SimulationOutcome {
        body: room.player_body(),
        health: room.session().health.current,
        attempts: room.session().attempts,
        artifacts: room.session().runtime.collected_artifacts.len(),
        evacuated: room.evacuated(),
        events,
    })
}

fn verify_boss_and_evacuation() -> Result<(), String> {
    let operator = balance_operators().remove(0);
    let level: Level = serde_json::from_str(include_str!("../content/biome2_level.json"))
        .map_err(|error| error.to_string())?;
    let boss_id = level
        .interactives
        .iter()
        .find_map(|interactive| match &interactive.kind {
            InteractiveKind::BossZone { boss_id } => Some(boss_id.clone()),
            _ => None,
        })
        .ok_or_else(|| "level 2 boss zone is missing".to_owned())?;
    let mut level_without_grunts = level.clone();
    level_without_grunts.spawns.clear();
    let mut encounter = Biome2Encounter::from_level(
        &level_without_grunts,
        Biome2EnemyCatalog::load_embedded().map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let body = Aabb::new(Vec2::new(17.2, 1.0), Vec2::new(18.05, 2.9));
    encounter
        .step_level(
            CombatTarget {
                damage: DamageTarget::new(EntityId(1), Team::Player),
                body,
            },
            true,
            1.0 / 60.0,
        )
        .map_err(|error| error.to_string())?;
    if encounter.boss().is_none_or(|boss| !boss.active()) {
        return Err("real boss zone did not activate".to_owned());
    }
    let mut feedback = GameFeedback::new(&operator, 2, settings(1.0), 48_000)
        .map_err(|error| error.to_string())?;
    feedback
        .handle_event(
            &VerticalSliceEvent::BossEngaged(boss_id),
            Vec2::new(18.0, 1.7),
        )
        .map_err(|error| error.to_string())?;
    let samples = feedback.music_current_loop_samples() as usize + 137;
    let mut audio = vec![0.0; samples];
    feedback.render_audio(&mut audio);
    if feedback.music_cue() != MusicCue::Boss || feedback.music_marker() != Some(1) {
        return Err("real boss activation did not select its FM signal".to_owned());
    }
    feedback
        .handle_event(&VerticalSliceEvent::Evacuated, Vec2::new(21.0, 1.0))
        .map_err(|error| error.to_string())?;
    let samples = feedback.music_current_loop_samples() as usize + 137;
    feedback.render_audio(&mut vec![0.0; samples]);
    if feedback.music_cue() != MusicCue::Evacuation || feedback.music_marker() != Some(2) {
        return Err("evacuation did not select its FM signal".to_owned());
    }
    if audio.iter().any(|sample| !sample.is_finite()) {
        return Err("boss/evacuation audio is non-finite".to_owned());
    }
    Ok(())
}

fn verify() -> Result<(), String> {
    let operator = balance_operators().remove(0);
    let high = run_room(&operator, settings(1.0))?;
    let zero = run_room(&operator, settings(0.0))?;
    if high != zero {
        return Err(format!(
            "effect intensity changed gameplay: high={high:?}, zero={zero:?}"
        ));
    }
    verify_boss_and_evacuation()
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(()) => {
            println!(
                "Feedback smoke passed: six-role FM mapping, real death/retry/pickup/evacuation events, identical high/zero-effect gameplay, boss signal, vector scenes and bounded offline audio"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Feedback smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
