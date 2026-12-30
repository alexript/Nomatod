use std::process::ExitCode;

use nomatod::content::{Id, SurfaceMaterial};
use nomatod::controls::{Action, ControlSettings};
use nomatod::enemy_ai::AiState;
use nomatod::enemy_visual::{EnemyDebugDraw, draw_enemy};
use nomatod::health::PlayerLife;
use nomatod::vertical_slice::{VerticalSliceEvent, VerticalSliceInput, VerticalSliceRoom};
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Camera2, Fill, Paint, Scene, Transform2, VectorPath, VectorPoint,
};
use syringa_p::input::{GamepadId, Input};
use syringa_p::physics::Aabb;

const ACTIONS: [Action; 4] = [Action::Right, Action::Jump, Action::Fire, Action::Restart];

#[derive(Clone, Copy)]
enum Source {
    Keyboard,
    Gamepad(GamepadId),
}

struct Driver {
    input: Input,
    settings: ControlSettings,
    source: Source,
}

impl Driver {
    fn new(source: Source) -> Self {
        Self {
            input: Input::new(),
            settings: ControlSettings::default(),
            source,
        }
    }

    fn set(&mut self, action: Action, down: bool) {
        let binding = &self.settings.bindings[&action];
        match self.source {
            Source::Keyboard => self.input.set_key(binding.keyboard[0], down),
            Source::Gamepad(id) => {
                self.input.set_gamepad_button(id, binding.gamepad[0], down);
            }
        }
    }

    fn step(
        &mut self,
        room: &mut VerticalSliceRoom,
        stage: Stage,
        stage_tick: u32,
    ) -> Result<(), String> {
        for action in ACTIONS {
            self.set(action, false);
        }
        match stage {
            Stage::FirstBarrier | Stage::SecondBarrier | Stage::Exit => {
                self.set(Action::Right, true);
            }
            Stage::FirstJump | Stage::SecondJump => {
                self.set(Action::Right, true);
                self.set(Action::Jump, stage_tick < 18);
            }
            Stage::Combat => {
                let x = center(room.player_body()).0;
                self.set(Action::Right, x < 4.5);
                self.set(Action::Fire, stage_tick % 14 == 0);
            }
            Stage::Retry => self.set(Action::Restart, stage_tick <= 1),
            Stage::AwaitDeath | Stage::Done => {}
        }
        let snapshot = self.input.snapshot();
        let input = VerticalSliceInput::from_controls(&self.settings, &snapshot);
        room.step(input).map_err(|error| error.to_string())?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    FirstBarrier,
    FirstJump,
    AwaitDeath,
    Retry,
    SecondBarrier,
    SecondJump,
    Combat,
    Exit,
    Done,
}

#[derive(Debug, Default)]
struct Metrics {
    collision: bool,
    jumped: bool,
    player_damaged: bool,
    artifact_picked: bool,
    artifact_equipped: bool,
    enemy_defeated: bool,
    shots: u32,
    deaths: u32,
    restarts: u32,
}

#[derive(Debug, PartialEq)]
struct Signature {
    ticks: u32,
    attempts: u32,
    life: PlayerLife,
    player_body: Aabb,
    player_health: u32,
    enemy_body: Aabb,
    enemy_state: AiState,
    enemy_health: u32,
    arsenal: Vec<Id>,
    damage_multiplier: f32,
    evacuated: bool,
    shots: u32,
    deaths: u32,
    restarts: u32,
}

fn transition(stage: &mut Stage, stage_tick: &mut u32, next: Stage) {
    *stage = next;
    *stage_tick = 0;
}

fn run_scenario(source: Source, render_schedule: &[u8]) -> Result<Signature, String> {
    let mut room = VerticalSliceRoom::load_embedded().map_err(|error| error.to_string())?;
    let mut driver = Driver::new(source);
    let mut stage = Stage::FirstBarrier;
    let mut stage_tick = 0;
    let mut ticks = 0;
    let mut metrics = Metrics::default();
    let mut scene = Scene::new(
        Color::rgba(0.067, 0.110, 0.157, 1.0),
        Camera2 {
            center: VectorPoint::new(12.0, 5.0),
            viewport: VectorPoint::new(960.0, 540.0),
            world_height: 12.0,
        },
    );

    while stage != Stage::Done && ticks < 4000 {
        driver.step(&mut room, stage, stage_tick)?;
        for event in room.events() {
            match event {
                VerticalSliceEvent::ShotFired => metrics.shots += 1,
                VerticalSliceEvent::ArtifactPickedUp(_) => metrics.artifact_picked = true,
                VerticalSliceEvent::ArtifactEquipped(_) => metrics.artifact_equipped = true,
                VerticalSliceEvent::EnemyDefeated(_) => metrics.enemy_defeated = true,
                VerticalSliceEvent::PlayerDamaged(_) => metrics.player_damaged = true,
                VerticalSliceEvent::PlayerDied(_) => metrics.deaths += 1,
                VerticalSliceEvent::AttemptRestarted(_) => metrics.restarts += 1,
                _ => {}
            }
        }
        if matches!(stage, Stage::FirstJump | Stage::SecondJump) && room.player_body().min.y > 2.35
        {
            metrics.jumped = true;
        }
        match stage {
            Stage::FirstBarrier | Stage::SecondBarrier
                if stage_tick > 5 && room.player_body().max.x >= 3.19 =>
            {
                metrics.collision = true;
                let next = if stage == Stage::FirstBarrier {
                    Stage::FirstJump
                } else {
                    Stage::SecondJump
                };
                transition(&mut stage, &mut stage_tick, next);
            }
            Stage::FirstJump if stage_tick > 12 && center(room.player_body()).0 > 4.2 => {
                transition(&mut stage, &mut stage_tick, Stage::AwaitDeath);
            }
            Stage::AwaitDeath if metrics.deaths == 1 => {
                transition(&mut stage, &mut stage_tick, Stage::Retry);
            }
            Stage::Retry if metrics.restarts == 1 => {
                transition(&mut stage, &mut stage_tick, Stage::SecondBarrier);
            }
            Stage::SecondJump if stage_tick > 12 && center(room.player_body()).0 > 4.2 => {
                transition(&mut stage, &mut stage_tick, Stage::Combat);
            }
            Stage::Combat if metrics.enemy_defeated => {
                transition(&mut stage, &mut stage_tick, Stage::Exit);
            }
            Stage::Exit if room.evacuated() => stage = Stage::Done,
            _ => {}
        }
        if room.session().life != PlayerLife::Alive && stage != Stage::Retry {
            return Err(format!(
                "unexpected player death in {stage:?} at tick {ticks}"
            ));
        }
        for _ in 0..render_schedule[ticks as usize % render_schedule.len()] {
            if !render(&room, &mut scene) {
                return Err(format!("invalid vector scene at tick {ticks}"));
            }
        }
        ticks += 1;
        stage_tick += 1;
    }

    if stage != Stage::Done
        || !metrics.collision
        || !metrics.jumped
        || !metrics.player_damaged
        || !metrics.artifact_picked
        || !metrics.artifact_equipped
        || !metrics.enemy_defeated
        || metrics.shots < 2
        || metrics.deaths != 1
        || metrics.restarts != 1
        || room.session().attempts != 2
    {
        return Err(format!(
            "scenario incomplete at {stage:?}, tick {ticks}: {metrics:?}"
        ));
    }
    Ok(Signature {
        ticks,
        attempts: room.session().attempts,
        life: room.session().life,
        player_body: room.player_body(),
        player_health: room.session().health.current,
        enemy_body: room.enemy().body(),
        enemy_state: room.enemy().ai().state(),
        enemy_health: room.enemy().ai().health().current,
        arsenal: room.inventory().arsenal().iter().cloned().collect(),
        damage_multiplier: room.inventory().active_stats().damage_multiplier,
        evacuated: room.evacuated(),
        shots: metrics.shots,
        deaths: metrics.deaths,
        restarts: metrics.restarts,
    })
}

fn center(body: Aabb) -> (f32, f32) {
    (
        (body.min.x + body.max.x) * 0.5,
        (body.min.y + body.max.y) * 0.5,
    )
}

fn render(room: &VerticalSliceRoom, scene: &mut Scene) -> bool {
    scene.commands.clear();
    for polygon in &room.level().geometry {
        let Some(first) = polygon.points.first() else {
            continue;
        };
        let mut min = *first;
        let mut max = *first;
        for point in &polygon.points {
            min.x = min.x.min(point.x);
            min.y = min.y.min(point.y);
            max.x = max.x.max(point.x);
            max.y = max.y.max(point.y);
        }
        let color = match polygon.material {
            SurfaceMaterial::Solid => Color::rgba(0.192, 0.282, 0.361, 1.0),
            SurfaceMaterial::OneWay => Color::rgba(0.839, 0.886, 0.910, 1.0),
            SurfaceMaterial::Hazard => Color::rgba(1.0, 0.349, 0.392, 1.0),
        };
        scene.draw(
            VectorPath::rectangle(
                VectorPoint::new(min.x, min.y),
                VectorPoint::new(max.x, max.y),
            ),
            Transform2::IDENTITY,
            Paint::Fill(Fill { color }),
        );
    }
    let player = room.player_body();
    scene.draw(
        VectorPath::rectangle(
            VectorPoint::new(player.min.x, player.min.y),
            VectorPoint::new(player.max.x, player.max.y),
        ),
        Transform2::IDENTITY,
        Paint::Fill(Fill {
            color: Color::rgba(0.333, 0.867, 0.878, 1.0),
        }),
    );
    draw_enemy(
        scene,
        room.enemy(),
        EnemyDebugDraw {
            sensors: false,
            target_lines: false,
        },
    );
    scene
        .tessellate()
        .is_ok_and(|mesh| !mesh.vertices.is_empty() && !mesh.indices.is_empty())
}

fn verify() -> Result<u32, String> {
    let keyboard_sparse = run_scenario(Source::Keyboard, &[0, 1, 0, 2])?;
    let keyboard_dense = run_scenario(Source::Keyboard, &[3, 1, 2, 0, 1])?;
    if keyboard_sparse != keyboard_dense {
        return Err("keyboard result depends on render FPS".to_owned());
    }
    let gamepad_sparse = run_scenario(Source::Gamepad(GamepadId(41)), &[0, 1, 0, 2])?;
    let gamepad_dense = run_scenario(Source::Gamepad(GamepadId(41)), &[3, 1, 2, 0, 1])?;
    if gamepad_sparse != gamepad_dense {
        return Err("gamepad result depends on render FPS".to_owned());
    }
    if keyboard_sparse != gamepad_sparse {
        return Err("keyboard and gamepad produced different outcomes".to_owned());
    }
    Ok(keyboard_sparse.ticks)
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(ticks) => {
            println!(
                "Vertical slice smoke passed: keyboard/gamepad, collision/jump, damage/death/retry, enemy kill, artifact equip, evacuation, FPS-independent in {ticks} ticks"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Vertical slice smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
