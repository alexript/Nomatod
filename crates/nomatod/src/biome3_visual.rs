use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};

use crate::biome3_enemies::{Biome3Enemy, Biome3EnemyKind};
use crate::enemy_ai::AiState;

const GRAPHITE: Color = Color::rgba(0.125, 0.165, 0.208, 1.0);
const STEEL: Color = Color::rgba(0.325, 0.384, 0.451, 1.0);
const MIST: Color = Color::rgba(0.839, 0.886, 0.910, 1.0);
const WARNING: Color = Color::rgba(1.0, 0.710, 0.278, 1.0);
const DANGER: Color = Color::rgba(1.0, 0.349, 0.392, 1.0);

#[derive(Debug, Clone)]
pub struct Biome3Visual {
    kind: Biome3EnemyKind,
    ticks: u64,
}

impl Biome3Visual {
    pub fn new(kind: Biome3EnemyKind) -> Self {
        Self { kind, ticks: 0 }
    }

    pub fn step(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
    }

    pub fn draw(&self, scene: &mut Scene, enemy: &Biome3Enemy) {
        debug_assert_eq!(self.kind, enemy.kind());
        let body = enemy.actor().body();
        let center = VectorPoint::new(
            (body.min.x + body.max.x) * 0.5,
            (body.min.y + body.max.y) * 0.5,
        );
        let state = enemy.actor().ai().state();
        let mut root = Transform2 {
            translation: center,
            scale: VectorPoint::new(
                (body.max.x - body.min.x) * enemy.actor().ai().facing(),
                body.max.y - body.min.y,
            ),
            ..Transform2::IDENTITY
        };
        if state == AiState::Dead {
            root.scale.y *= 0.2;
            root.rotation = 0.3;
        }
        match self.kind {
            Biome3EnemyKind::Bulwark => draw_bulwark(scene, enemy, root, self.ticks as f32),
            Biome3EnemyKind::Prism => draw_prism(scene, enemy, root, self.ticks as f32),
            Biome3EnemyKind::Orbit => draw_orbit(scene, enemy, root, self.ticks as f32),
            Biome3EnemyKind::Spiker => draw_spiker(scene, enemy, root, self.ticks as f32),
        }
        if state == AiState::Telegraph {
            draw_telegraph(scene, enemy, center);
        }
        if self.kind == Biome3EnemyKind::Spiker {
            draw_pending_spikes(scene, enemy);
        }
    }
}

fn draw_bulwark(scene: &mut Scene, enemy: &Biome3Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let mut body = VectorPath::new(VectorPoint::new(-0.55, -0.45));
    body.line_to(VectorPoint::new(0.55, -0.45))
        .line_to(VectorPoint::new(0.45, 0.45))
        .line_to(VectorPoint::new(-0.45, 0.45))
        .close();
    fill(scene, body.clone(), root, GRAPHITE);
    stroke(scene, body, root, accent(state), 0.06);
    for side in [-1.0, 1.0] {
        let plate = VectorPath::rectangle(
            VectorPoint::new(side * 0.22 - 0.12, -0.3),
            VectorPoint::new(side * 0.22 + 0.12, 0.3),
        );
        stroke(scene, plate, root, MIST, 0.035);
    }
    let stride = (phase * 0.2).sin() * 0.08;
    for side in [-1.0, 1.0] {
        let mut leg = VectorPath::new(VectorPoint::new(side * 0.25, -0.4));
        leg.line_to(VectorPoint::new(side * 0.3 + stride * side, -0.52));
        stroke(scene, leg, root, MIST, 0.05);
    }
    if state == AiState::Hurt {
        let mut crack = VectorPath::new(VectorPoint::new(-0.2, 0.35));
        crack
            .line_to(VectorPoint::new(0.05, 0.05))
            .line_to(VectorPoint::new(-0.1, -0.2));
        stroke(scene, crack, root, WARNING, 0.035);
    }
}

fn draw_prism(scene: &mut Scene, enemy: &Biome3Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let pulse = 1.0 + (phase * 0.16).sin() * 0.06;
    let mut crystal = VectorPath::new(VectorPoint::new(0.0, 0.58 * pulse));
    crystal
        .line_to(VectorPoint::new(0.5 * pulse, -0.35))
        .line_to(VectorPoint::new(-0.5 * pulse, -0.35))
        .close();
    fill(scene, crystal.clone(), root, GRAPHITE);
    stroke(scene, crystal, root, accent(state), 0.045);
    for index in 0..3 {
        let angle = phase * 0.04 + index as f32 * std::f32::consts::TAU / 3.0;
        let shard = VectorPath::circle(
            VectorPoint::new(angle.cos() * 0.48, angle.sin() * 0.48),
            0.07,
        );
        stroke(scene, shard, root, MIST, 0.025);
    }
    if state == AiState::Hurt {
        for direction in [-1.0, 1.0] {
            let mut plate = VectorPath::new(VectorPoint::new(direction * 0.6, 0.35));
            plate
                .line_to(VectorPoint::new(direction * 0.8, 0.0))
                .line_to(VectorPoint::new(direction * 0.6, -0.35));
            stroke(scene, plate, root, WARNING, 0.04);
        }
    }
}

fn draw_orbit(scene: &mut Scene, enemy: &Biome3Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let core = VectorPath::circle(VectorPoint::new(0.0, 0.0), 0.42);
    fill(scene, core.clone(), root, GRAPHITE);
    stroke(scene, core, root, accent(state), 0.045);
    for radius in [0.22, 0.58] {
        stroke(
            scene,
            VectorPath::circle(VectorPoint::default(), radius),
            root,
            MIST,
            0.025,
        );
    }
    for index in 0..4 {
        let angle = phase * 0.06 + index as f32 * std::f32::consts::FRAC_PI_2;
        let node = VectorPath::circle(
            VectorPoint::new(angle.cos() * 0.58, angle.sin() * 0.58),
            0.075,
        );
        fill(scene, node, root, accent(state));
    }
}

fn draw_spiker(scene: &mut Scene, enemy: &Biome3Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let mut base = VectorPath::new(VectorPoint::new(-0.5, -0.45));
    base.line_to(VectorPoint::new(0.5, -0.45))
        .line_to(VectorPoint::new(0.32, 0.05))
        .line_to(VectorPoint::new(-0.32, 0.05))
        .close();
    fill(scene, base.clone(), root, GRAPHITE);
    stroke(scene, base, root, accent(state), 0.05);
    for index in 0..5 {
        let x = -0.36 + index as f32 * 0.18;
        let height = 0.28 + (phase * 0.15 + index as f32).sin() * 0.08;
        let mut spike = VectorPath::new(VectorPoint::new(x - 0.08, 0.0));
        spike
            .line_to(VectorPoint::new(x, height + 0.28))
            .line_to(VectorPoint::new(x + 0.08, 0.0));
        stroke(scene, spike, root, accent(state), 0.035);
    }
}

fn draw_telegraph(scene: &mut Scene, enemy: &Biome3Enemy, center: VectorPoint) {
    match enemy.kind() {
        Biome3EnemyKind::Bulwark | Biome3EnemyKind::Prism => {
            for direction in [-1.0, 1.0] {
                let mut shield = VectorPath::new(VectorPoint::new(
                    center.x + direction * 0.65,
                    center.y + 0.55,
                ));
                shield
                    .line_to(VectorPoint::new(center.x + direction * 0.85, center.y))
                    .line_to(VectorPoint::new(
                        center.x + direction * 0.65,
                        center.y - 0.55,
                    ));
                stroke(scene, shield, Transform2::IDENTITY, WARNING, 0.045);
            }
        }
        Biome3EnemyKind::Orbit => {
            for offset in [(-1.4, 0.0), (1.4, 0.0), (0.0, -1.4), (0.0, 1.4)] {
                stroke(
                    scene,
                    VectorPath::circle(
                        VectorPoint::new(center.x + offset.0, center.y + offset.1),
                        1.0,
                    ),
                    Transform2::IDENTITY,
                    WARNING,
                    0.035,
                );
            }
        }
        Biome3EnemyKind::Spiker => {
            if let Some(target) = enemy.actor().ai().last_known_target() {
                for offset in [-3.0, -1.0, 1.0, 3.0] {
                    let center = VectorPoint::new(target.x + offset, target.y);
                    stroke(
                        scene,
                        VectorPath::circle(center, 0.8),
                        Transform2::IDENTITY,
                        WARNING,
                        0.03,
                    );
                }
            }
        }
    }
}

fn draw_pending_spikes(scene: &mut Scene, enemy: &Biome3Enemy) {
    for spike in enemy.spikes() {
        let center = VectorPoint::new(spike.center.x, spike.center.y);
        let mut path = VectorPath::new(VectorPoint::new(center.x - 0.18, center.y - 0.35));
        path.line_to(VectorPoint::new(center.x, center.y + 0.35))
            .line_to(VectorPoint::new(center.x + 0.18, center.y - 0.35));
        stroke(scene, path, Transform2::IDENTITY, DANGER, 0.04);
        for segment in 0..(spike.remaining_ticks / 6 + 1) {
            let y = center.y - 0.5 - segment as f32 * 0.1;
            let mut tick = VectorPath::new(VectorPoint::new(center.x - 0.12, y));
            tick.line_to(VectorPoint::new(center.x + 0.12, y));
            stroke(scene, tick, Transform2::IDENTITY, WARNING, 0.025);
        }
    }
}

fn accent(state: AiState) -> Color {
    match state {
        AiState::Telegraph => WARNING,
        AiState::Attack => DANGER,
        AiState::Hurt => MIST,
        _ => STEEL,
    }
}

fn fill(scene: &mut Scene, path: VectorPath, transform: Transform2, color: Color) {
    scene.draw(path, transform, Paint::Fill(Fill { color }));
}

fn stroke(scene: &mut Scene, path: VectorPath, transform: Transform2, color: Color, width: f32) {
    scene.draw(path, transform, Paint::Stroke(Stroke { color, width }));
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use syringa_p::graphics::vector::Camera2;
    use syringa_p::physics::{Aabb, Vec2};
    use syringa_p::platform::PlatformWorld;

    use crate::biome3_enemies::Biome3EnemyCatalog;
    use crate::combat::{CombatTarget, CombatWorld, DamageTarget, EntityId, Team};

    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn scene(viewport: VectorPoint) -> Scene {
        Scene::new(
            Color::rgba(0.043, 0.063, 0.094, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport,
                world_height: 12.0,
            },
        )
    }

    fn world() -> PlatformWorld {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-20.0, 0.0), Vec2::new(20.0, 1.0)));
        world
    }

    fn target(kind: Biome3EnemyKind) -> CombatTarget {
        let (x, y) = if matches!(kind, Biome3EnemyKind::Prism | Biome3EnemyKind::Orbit) {
            (2.0, 3.5)
        } else {
            (1.5, 1.0)
        };
        CombatTarget {
            damage: DamageTarget::new(EntityId(1), Team::Player),
            body: Aabb::new(Vec2::new(x, y), Vec2::new(x + 1.0, y + 2.0)),
        }
    }

    fn spawn(kind: Biome3EnemyKind) -> Biome3Enemy {
        let y = match kind {
            Biome3EnemyKind::Bulwark => 1.56,
            Biome3EnemyKind::Prism | Biome3EnemyKind::Orbit => 4.0,
            Biome3EnemyKind::Spiker => 1.66,
        };
        Biome3EnemyCatalog::load_embedded()
            .unwrap()
            .spawn(kind, EntityId(30), Vec2::new(0.0, y))
            .unwrap()
    }

    #[test]
    fn four_silhouettes_have_unique_valid_geometry() {
        let mut signatures = BTreeSet::new();
        for kind in Biome3EnemyKind::ALL {
            let enemy = spawn(kind);
            let mut scene = scene(VectorPoint::new(1920.0, 1080.0));
            Biome3Visual::new(kind).draw(&mut scene, &enemy);
            let mesh = scene.tessellate().unwrap();
            assert!(!mesh.indices.is_empty());
            let signature: BTreeSet<_> = mesh
                .vertices
                .iter()
                .map(|vertex| {
                    (
                        (vertex.position[0] * 10_000.0).round() as i32,
                        (vertex.position[1] * 10_000.0).round() as i32,
                    )
                })
                .collect();
            assert!(signatures.insert(signature));
        }
        assert_eq!(signatures.len(), 4);
    }

    #[test]
    fn attacks_tessellate_at_two_resolutions() {
        for kind in Biome3EnemyKind::ALL {
            let world = world();
            let mut combat = CombatWorld::new(world.collision().clone());
            let mut enemy = spawn(kind);
            let mut visual = Biome3Visual::new(kind);
            enemy.step(&world, &mut combat, target(kind), true, DT);
            visual.step();
            for state in [AiState::Telegraph, AiState::Attack] {
                if state == AiState::Attack {
                    for _ in 0..enemy.actor().ai().parameters().telegraph_ticks {
                        enemy.step(&world, &mut combat, target(kind), true, DT);
                        visual.step();
                    }
                }
                assert_eq!(enemy.actor().ai().state(), state);
                for viewport in [
                    VectorPoint::new(1920.0, 1080.0),
                    VectorPoint::new(900.0, 600.0),
                ] {
                    let mut scene = scene(viewport);
                    visual.draw(&mut scene, &enemy);
                    let mesh = scene.tessellate().unwrap();
                    assert!(!mesh.indices.is_empty());
                    assert!(
                        mesh.vertices.iter().all(|vertex| {
                            vertex.position.iter().all(|value| value.is_finite())
                        })
                    );
                }
            }
        }
    }

    #[test]
    fn pending_spikes_and_animations_are_repeatable() {
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = spawn(Biome3EnemyKind::Spiker);
        for _ in 0..33 {
            enemy.step(
                &world,
                &mut combat,
                target(Biome3EnemyKind::Spiker),
                true,
                DT,
            );
        }
        assert_eq!(enemy.spikes().len(), 3);
        let visual = Biome3Visual::new(Biome3EnemyKind::Spiker);
        let mut first = scene(VectorPoint::new(1920.0, 1080.0));
        visual.draw(&mut first, &enemy);
        let mut second = scene(VectorPoint::new(1920.0, 1080.0));
        visual.draw(&mut second, &enemy);
        assert_eq!(first.commands, second.commands);
        assert!(first.commands.iter().any(|command| {
            matches!(command.paint, Paint::Stroke(stroke) if stroke.color == DANGER)
        }));
    }
}
