use std::process::ExitCode;

use nomatod::bombardier::TessaProfile;
use nomatod::content::MovementProfile;
use nomatod::content::{DamageType, Id, OPERATOR_IDS, Operator, OperatorRole, VectorAppearance};
use nomatod::controls::{Action, ControlSettings};
use nomatod::enemy_visual::{EnemyDebugDraw, draw_enemy};
use nomatod::fighter::JaeProfile;
use nomatod::generalist::RinProfile;
use nomatod::health::PlayerLife;
use nomatod::level1_runtime::validate_level1_content;
use nomatod::level1_visual::draw_level1_environment;
use nomatod::mage::MiraProfile;
use nomatod::marksman::ArdenProfile;
use nomatod::roboticist::IvoProfile;
use nomatod::vertical_slice::{VerticalSliceInput, VerticalSliceRoom};
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::input::{GamepadId, Input};

const ACTIONS: [Action; 3] = [Action::Right, Action::Jump, Action::Fire];

#[derive(Clone, Copy)]
enum Source {
    Keyboard,
    Gamepad(GamepadId),
}

#[derive(Debug, PartialEq)]
struct RunResult {
    operator: String,
    ticks: u32,
    health: u32,
    attempts: u32,
    artifacts: usize,
    checkpoint: String,
    rendered: u32,
}

struct Driver {
    source: Source,
    input: Input,
    settings: ControlSettings,
}

impl Driver {
    fn new(source: Source) -> Self {
        let mut input = Input::new();
        if let Source::Gamepad(id) = source {
            input.connect_gamepad(id);
        }
        Self {
            source,
            input,
            settings: ControlSettings::default(),
        }
    }

    fn set(&mut self, action: Action, down: bool) {
        let binding = &self.settings.bindings[&action];
        match self.source {
            Source::Keyboard => self.input.set_key(binding.keyboard[0], down),
            Source::Gamepad(id) => self.input.set_gamepad_button(id, binding.gamepad[0], down),
        }
    }

    fn step(&mut self, room: &mut VerticalSliceRoom, tick: u32) -> Result<(), String> {
        for action in ACTIONS {
            self.set(action, false);
        }
        self.set(Action::Right, true);
        self.set(Action::Jump, tick % 50 < 18);
        self.set(Action::Fire, tick % 12 == 0);
        let snapshot = self.input.snapshot();
        room.step(VerticalSliceInput::from_controls(&self.settings, &snapshot))
            .map_err(|error| error.to_string())?;
        Ok(())
    }
}

type OperatorProfile = (
    &'static str,
    u8,
    OperatorRole,
    DamageType,
    fn() -> MovementProfile,
    &'static str,
);

fn operators() -> Vec<Operator> {
    let profiles: [OperatorProfile; 6] = [
        (
            "arden",
            22,
            OperatorRole::Marksman,
            DamageType::Kinetic,
            ArdenProfile::movement_profile,
            "artifact.arden_rifle",
        ),
        (
            "mira",
            20,
            OperatorRole::Mage,
            DamageType::Arcane,
            MiraProfile::movement_profile,
            "artifact.mira_staff",
        ),
        (
            "tessa",
            23,
            OperatorRole::Bombardier,
            DamageType::Explosive,
            TessaProfile::movement_profile,
            "artifact.tessa_mortar",
        ),
        (
            "jae",
            21,
            OperatorRole::Fighter,
            DamageType::Kinetic,
            JaeProfile::movement_profile,
            "artifact.jae_gauntlets",
        ),
        (
            "ivo",
            24,
            OperatorRole::Roboticist,
            DamageType::Electric,
            IvoProfile::movement_profile,
            "artifact.ivo_hive",
        ),
        (
            "rin",
            19,
            OperatorRole::General,
            DamageType::Energy,
            RinProfile::movement_profile,
            "artifact.rin_carbine",
        ),
    ];
    profiles
        .into_iter()
        .zip(OPERATOR_IDS)
        .map(
            |((name, age, role, damage, movement, starting), id)| Operator {
                id: Id(id.to_owned()),
                name: format!("operator.{name}.name"),
                description: format!("operator.{name}.description"),
                age,
                role,
                quotes: vec![format!("operator.{name}.quote.1")],
                movement: movement(),
                damage_specialization: damage,
                starting_artifacts: vec![Id(starting.to_owned())],
                appearance: VectorAppearance { shapes: Vec::new() },
            },
        )
        .collect()
}

fn render(room: &mut VerticalSliceRoom, viewport: VectorPoint) -> Result<(), String> {
    let mut scene = Scene::new(
        Color::rgba(0.043, 0.063, 0.094, 1.0),
        Camera2 {
            center: VectorPoint::default(),
            viewport,
            world_height: 12.0,
        },
    );
    draw_level1_environment(&mut scene, room.level(), &room.compiled().interactions);
    if let Some(encounter) = room.biome1_mut() {
        encounter.draw(&mut scene);
    }
    draw_enemy(
        &mut scene,
        room.enemy(),
        EnemyDebugDraw {
            sensors: false,
            target_lines: false,
        },
    );
    let mesh = scene
        .tessellate()
        .map_err(|error| format!("level 1 tessellation: {error}"))?;
    if mesh.indices.is_empty()
        || mesh
            .vertices
            .iter()
            .any(|vertex| vertex.position.iter().any(|value| !value.is_finite()))
    {
        return Err("level 1 produced invalid vector geometry".to_owned());
    }
    Ok(())
}

fn run_operator(source: Source, operator: Operator) -> Result<RunResult, String> {
    let name = operator.id.0.clone();
    let mut room = VerticalSliceRoom::load_level1_with_operator(operator)
        .map_err(|error| error.to_string())?;
    let mut driver = Driver::new(source);
    let mut rendered = 0;
    for tick in 0..2_000 {
        if matches!(tick, 0 | 90 | 180 | 270) {
            for viewport in [
                VectorPoint::new(1920.0, 1080.0),
                VectorPoint::new(900.0, 600.0),
            ] {
                render(&mut room, viewport)?;
                rendered += 1;
            }
        }
        driver.step(&mut room, tick)?;
        if room.evacuated() {
            break;
        }
        if room.session().life != PlayerLife::Alive {
            return Err(format!(
                "{name} died at tick {tick}, body={:?}, health={}",
                room.player_body(),
                room.session().health.current
            ));
        }
    }
    for viewport in [
        VectorPoint::new(1920.0, 1080.0),
        VectorPoint::new(900.0, 600.0),
    ] {
        render(&mut room, viewport)?;
        rendered += 1;
    }
    if !room.evacuated()
        || room.session().attempts != 1
        || !room
            .session()
            .runtime
            .collected_artifacts
            .contains(&Id("artifact.stabilizer".to_owned()))
        || room.session().checkpoint.id.0 != "checkpoint.mid"
        || room.inventory().arsenal().len() != 2
    {
        return Err(format!(
            "{name} did not complete the basic-equipment route: evacuated={}, attempts={}, artifacts={:?}, checkpoint={}, body={:?}",
            room.evacuated(),
            room.session().attempts,
            room.session().runtime.collected_artifacts,
            room.session().checkpoint.id.0,
            room.player_body()
        ));
    }
    Ok(RunResult {
        operator: name,
        ticks: room.session().runtime.tick as u32,
        health: room.session().health.current,
        attempts: room.session().attempts,
        artifacts: room.session().runtime.collected_artifacts.len(),
        checkpoint: room.session().checkpoint.id.0.clone(),
        rendered,
    })
}

fn run_source(source: Source) -> Result<Vec<RunResult>, String> {
    let level: nomatod::content::Level =
        serde_json::from_str(include_str!("../content/vertical_slice.json"))
            .map_err(|error| error.to_string())?;
    validate_level1_content(&level).map_err(|error| error.to_string())?;
    operators()
        .into_iter()
        .map(|operator| run_operator(source, operator))
        .collect()
}

pub fn run() -> ExitCode {
    match (
        run_source(Source::Keyboard),
        run_source(Source::Gamepad(GamepadId(29))),
    ) {
        (Ok(keyboard), Ok(gamepad)) if keyboard == gamepad && keyboard.len() == 6 => {
            let ticks: u32 = keyboard.iter().map(|result| result.ticks).sum();
            println!(
                "Level 1 smoke passed: all six operators with starting equipment, keyboard/gamepad, artifact/checkpoint/extraction, no boss gate, {} ticks, {} vector scenes",
                ticks,
                keyboard.iter().map(|result| result.rendered).sum::<u32>()
            );
            ExitCode::SUCCESS
        }
        (Ok(_), Ok(_)) => {
            eprintln!("Level 1 smoke failed: keyboard and gamepad outcomes differ");
            ExitCode::FAILURE
        }
        (Err(error), _) | (_, Err(error)) => {
            eprintln!("Level 1 smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
