use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};

use crate::biome5_enemies::{Biome5Enemy, Biome5EnemyKind};
use crate::enemy_ai::AiState;

const GRAPHITE: Color = Color::rgba(0.125, 0.165, 0.208, 1.0);
const STEEL: Color = Color::rgba(0.325, 0.384, 0.451, 1.0);
const MIST: Color = Color::rgba(0.839, 0.886, 0.910, 1.0);
const WARNING: Color = Color::rgba(1.0, 0.710, 0.278, 1.0);
const DANGER: Color = Color::rgba(1.0, 0.349, 0.392, 1.0);

#[derive(Debug, Clone)]
pub struct Biome5Visual {
    kind: Biome5EnemyKind,
    ticks: u64,
}

impl Biome5Visual {
    pub fn new(kind: Biome5EnemyKind) -> Self {
        Self { kind, ticks: 0 }
    }

    pub fn step(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
    }

    pub fn draw(&self, scene: &mut Scene, enemy: &Biome5Enemy) {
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
            Biome5EnemyKind::Aegis => draw_aegis(scene, enemy, root, self.ticks as f32),
            Biome5EnemyKind::Nullifier => draw_nullifier(scene, enemy, root, self.ticks as f32),
            Biome5EnemyKind::Overlord => draw_overlord(scene, enemy, root, self.ticks as f32),
            Biome5EnemyKind::Harbinger => draw_harbinger(scene, enemy, root, self.ticks as f32),
        }
        if state == AiState::Telegraph {
            draw_telegraph(scene, enemy, center);
        }
        if enemy.vulnerable_ticks() > 0 {
            draw_vulnerability_window(scene, center, enemy.vulnerable_ticks());
        }
    }
}

fn draw_aegis(scene: &mut Scene, enemy: &Biome5Enemy, root: Transform2, phase: f32) {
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
}

fn draw_nullifier(scene: &mut Scene, enemy: &Biome5Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let pulse = 1.0 + (phase * 0.18).sin() * 0.08;
    let mut core = VectorPath::new(VectorPoint::new(0.0, 0.58 * pulse));
    core.line_to(VectorPoint::new(0.42 * pulse, 0.0))
        .line_to(VectorPoint::new(0.0, -0.58 * pulse))
        .line_to(VectorPoint::new(-0.42 * pulse, 0.0))
        .close();
    fill(scene, core.clone(), root, GRAPHITE);
    stroke(scene, core.clone(), root, accent(state), 0.045);
    for index in 0..3 {
        let angle = phase * 0.04 + index as f32 * std::f32::consts::TAU / 3.0;
        let mut shard = VectorPath::new(VectorPoint::new(angle.cos() * 0.25, angle.sin() * 0.25));
        shard.line_to(VectorPoint::new(angle.cos() * 0.55, angle.sin() * 0.55));
        stroke(scene, shard, root, MIST, 0.03);
    }
    if enemy.phase_shift_ticks() > 0 {
        for direction in [-1.0, 1.0] {
            let ghost = Transform2 {
                translation: VectorPoint::new(direction * 0.55, 0.0),
                ..root
            };
            stroke(scene, core.clone(), ghost, WARNING, 0.035);
        }
    }
}

fn draw_overlord(scene: &mut Scene, enemy: &Biome5Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let mut crown = VectorPath::new(VectorPoint::new(-0.55, -0.4));
    crown
        .line_to(VectorPoint::new(0.55, -0.4))
        .line_to(VectorPoint::new(0.4, 0.25))
        .line_to(VectorPoint::new(0.0, 0.6))
        .line_to(VectorPoint::new(-0.4, 0.25))
        .close();
    fill(scene, crown.clone(), root, GRAPHITE);
    stroke(scene, crown.clone(), root, accent(state), 0.055);
    let stride = (phase * 0.3).sin() * 0.1;
    for side in [-1.0, 1.0] {
        let mut leg = VectorPath::new(VectorPoint::new(side * 0.28, -0.3));
        leg.line_to(VectorPoint::new(side * 0.32 + stride * side, -0.52));
        stroke(scene, leg, root, MIST, 0.05);
    }
    if enemy.phase() == 1 {
        let mut crack = VectorPath::new(VectorPoint::new(-0.2, 0.35));
        crack
            .line_to(VectorPoint::new(0.05, 0.05))
            .line_to(VectorPoint::new(-0.1, -0.2));
        stroke(scene, crack, root, DANGER, 0.04);
    }
    if enemy.dash_ticks_remaining() > 0 {
        for offset in [-0.4, -0.8, -1.2] {
            let ghost = Transform2 {
                translation: VectorPoint::new(offset, 0.0),
                ..root
            };
            stroke(scene, crown.clone(), ghost, WARNING, 0.03);
        }
    }
}

fn draw_harbinger(scene: &mut Scene, enemy: &Biome5Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let core = VectorPath::circle(VectorPoint::default(), 0.45);
    fill(scene, core.clone(), root, GRAPHITE);
    stroke(scene, core, root, accent(state), 0.045);
    for index in 0..4 {
        let angle = phase * 0.06 + index as f32 * std::f32::consts::FRAC_PI_2;
        let node = VectorPath::circle(
            VectorPoint::new(angle.cos() * 0.62, angle.sin() * 0.62),
            0.075,
        );
        fill(scene, node, root, accent(state));
    }
    for radius in [0.24, 0.62] {
        stroke(
            scene,
            VectorPath::circle(VectorPoint::default(), radius),
            root,
            MIST,
            0.025,
        );
    }
}

fn draw_telegraph(scene: &mut Scene, enemy: &Biome5Enemy, center: VectorPoint) {
    match enemy.kind() {
        Biome5EnemyKind::Aegis | Biome5EnemyKind::Nullifier => {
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
        Biome5EnemyKind::Overlord | Biome5EnemyKind::Harbinger => {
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
    }
}

fn draw_vulnerability_window(scene: &mut Scene, center: VectorPoint, remaining: u16) {
    for index in 0..6 {
        let angle = index as f32 * std::f32::consts::TAU / 6.0 + remaining as f32 * 0.02;
        let mut segment = VectorPath::new(VectorPoint::new(
            center.x + angle.cos() * 0.9,
            center.y + angle.sin() * 0.9,
        ));
        segment.line_to(VectorPoint::new(
            center.x + angle.cos() * 1.2,
            center.y + angle.sin() * 1.2,
        ));
        stroke(scene, segment, Transform2::IDENTITY, WARNING, 0.05);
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

    use crate::biome5_enemies::Biome5EnemyCatalog;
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

    fn target(kind: Biome5EnemyKind) -> CombatTarget {
        let (x, y) = if matches!(
            kind,
            Biome5EnemyKind::Nullifier | Biome5EnemyKind::Harbinger
        ) {
            (2.0, 3.5)
        } else {
            (1.5, 1.0)
        };
        CombatTarget {
            damage: DamageTarget::new(EntityId(1), Team::Player),
            body: Aabb::new(Vec2::new(x, y), Vec2::new(x + 1.0, y + 2.0)),
        }
    }

    fn spawn(kind: Biome5EnemyKind) -> Biome5Enemy {
        let y = match kind {
            Biome5EnemyKind::Aegis | Biome5EnemyKind::Overlord => 1.56,
            Biome5EnemyKind::Nullifier | Biome5EnemyKind::Harbinger => 4.0,
        };
        Biome5EnemyCatalog::load_embedded()
            .unwrap()
            .spawn(kind, EntityId(50), Vec2::new(0.0, y))
            .unwrap()
    }

    #[test]
    fn four_silhouettes_have_unique_valid_geometry() {
        let mut signatures = BTreeSet::new();
        for kind in Biome5EnemyKind::ALL {
            let enemy = spawn(kind);
            let mut scene = scene(VectorPoint::new(1920.0, 1080.0));
            Biome5Visual::new(kind).draw(&mut scene, &enemy);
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
        for kind in Biome5EnemyKind::ALL {
            let world = world();
            let mut combat = CombatWorld::new(world.collision().clone());
            let mut enemy = spawn(kind);
            let mut visual = Biome5Visual::new(kind);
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
    fn vulnerability_window_is_extra_repeatable_geometry() {
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = spawn(Biome5EnemyKind::Harbinger);
        for _ in 0..36 {
            enemy.step(
                &world,
                &mut combat,
                target(Biome5EnemyKind::Harbinger),
                true,
                DT,
            );
        }
        assert!(enemy.vulnerable_ticks() > 0);
        let visual = Biome5Visual::new(Biome5EnemyKind::Harbinger);
        let mut first = scene(VectorPoint::new(1920.0, 1080.0));
        visual.draw(&mut first, &enemy);
        let mut second = scene(VectorPoint::new(1920.0, 1080.0));
        visual.draw(&mut second, &enemy);
        assert_eq!(first.commands, second.commands);
        assert!(first.commands.iter().any(|command| {
            matches!(command.paint, Paint::Stroke(stroke) if stroke.color == WARNING)
        }));
    }
}
