use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};

use crate::biome2_enemies::{Biome2Enemy, Biome2EnemyKind};
use crate::enemy_ai::AiState;

const GRAPHITE: Color = Color::rgba(0.125, 0.165, 0.208, 1.0);
const STEEL: Color = Color::rgba(0.325, 0.384, 0.451, 1.0);
const MIST: Color = Color::rgba(0.839, 0.886, 0.910, 1.0);
const WARNING: Color = Color::rgba(1.0, 0.710, 0.278, 1.0);
const DANGER: Color = Color::rgba(1.0, 0.349, 0.392, 1.0);

#[derive(Debug, Clone)]
pub struct Biome2Visual {
    kind: Biome2EnemyKind,
    ticks: u64,
}

impl Biome2Visual {
    pub fn new(kind: Biome2EnemyKind) -> Self {
        Self { kind, ticks: 0 }
    }

    pub fn step(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
    }

    pub fn draw(&self, scene: &mut Scene, enemy: &Biome2Enemy) {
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
            root.rotation = -0.3;
        }
        match self.kind {
            Biome2EnemyKind::Charger => draw_charger(scene, enemy, root, self.ticks as f32),
            Biome2EnemyKind::Mortar => draw_mortar(scene, enemy, root, self.ticks as f32),
            Biome2EnemyKind::Drifter => draw_drifter(scene, enemy, root, self.ticks as f32),
            Biome2EnemyKind::MineLayer => draw_minelayer(scene, enemy, root, self.ticks as f32),
        }
        if state == AiState::Telegraph {
            draw_telegraph(scene, enemy, center);
        }
        if self.kind == Biome2EnemyKind::MineLayer {
            draw_mines(scene, enemy);
        }
    }
}

fn draw_charger(scene: &mut Scene, enemy: &Biome2Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let crouch = if state == AiState::Telegraph {
        0.12
    } else {
        0.0
    };
    let mut body = VectorPath::new(VectorPoint::new(-0.62, -0.3));
    body.line_to(VectorPoint::new(0.18, -0.34 + crouch))
        .line_to(VectorPoint::new(0.7, 0.0))
        .line_to(VectorPoint::new(0.18, 0.34 - crouch))
        .line_to(VectorPoint::new(-0.62, 0.2))
        .close();
    fill(scene, body.clone(), root, GRAPHITE);
    stroke(scene, body.clone(), root, accent(state), 0.045);
    let stride = if enemy.actor().character().grounded {
        (phase * 0.35).sin() * 0.14
    } else {
        0.0
    };
    for side in [-1.0, 1.0] {
        let mut leg = VectorPath::new(VectorPoint::new(side * 0.24 - 0.1, -0.22));
        leg.line_to(VectorPoint::new(side * 0.32 + stride, -0.48));
        stroke(scene, leg, root, MIST, 0.045);
    }
    for y in [-0.16, 0.16] {
        let mut horn = VectorPath::new(VectorPoint::new(0.3, y));
        horn.line_to(VectorPoint::new(0.72, y * 1.8));
        stroke(scene, horn, root, accent(state), 0.04);
    }
    if enemy.dash_ticks_remaining() > 0 {
        for offset in [-0.5, -0.85, -1.2] {
            let ghost = Transform2 {
                translation: VectorPoint::new(offset, 0.0),
                ..root
            };
            stroke(scene, body.clone(), ghost, WARNING, 0.03);
        }
    }
}

fn draw_mortar(scene: &mut Scene, enemy: &Biome2Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let bob = (phase * 0.1).sin() * 0.05;
    let base = VectorPath::rectangle(
        VectorPoint::new(-0.58, -0.25 + bob),
        VectorPoint::new(0.58, 0.25 + bob),
    );
    fill(scene, base.clone(), root, GRAPHITE);
    stroke(scene, base, root, accent(state), 0.045);
    for side in [-1.0, 1.0] {
        let mut pod = VectorPath::new(VectorPoint::new(side * 0.35, 0.1 + bob));
        pod.line_to(VectorPoint::new(side * 0.75, 0.38 + bob))
            .line_to(VectorPoint::new(side * 0.62, -0.1 + bob));
        stroke(scene, pod, root, MIST, 0.05);
    }
    let barrel_pitch = if state == AiState::Telegraph {
        0.55
    } else {
        0.3
    };
    for x in [-0.18, 0.18] {
        let mut barrel = VectorPath::new(VectorPoint::new(x, 0.12 + bob));
        barrel.line_to(VectorPoint::new(x, barrel_pitch + bob));
        stroke(scene, barrel, root, accent(state), 0.07);
    }
}

fn draw_drifter(scene: &mut Scene, enemy: &Biome2Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let pulse = 1.0 + (phase * 0.18).sin() * 0.08;
    let mut core = VectorPath::new(VectorPoint::new(0.0, 0.58 * pulse));
    core.line_to(VectorPoint::new(0.42 * pulse, 0.0))
        .line_to(VectorPoint::new(0.0, -0.58 * pulse))
        .line_to(VectorPoint::new(-0.42 * pulse, 0.0))
        .close();
    fill(scene, core.clone(), root, GRAPHITE);
    stroke(scene, core.clone(), root, accent(state), 0.04);
    for index in 0..3 {
        let angle = phase * 0.04 + index as f32 * std::f32::consts::TAU / 3.0;
        let mut shard = VectorPath::new(VectorPoint::new(angle.cos() * 0.25, angle.sin() * 0.25));
        shard.line_to(VectorPoint::new(angle.cos() * 0.55, angle.sin() * 0.55));
        stroke(scene, shard, root, MIST, 0.035);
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

fn draw_minelayer(scene: &mut Scene, enemy: &Biome2Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let mut shell = VectorPath::new(VectorPoint::new(-0.52, -0.42));
    shell
        .line_to(VectorPoint::new(0.52, -0.42))
        .line_to(VectorPoint::new(0.4, 0.22))
        .line_to(VectorPoint::new(0.0, 0.52))
        .line_to(VectorPoint::new(-0.4, 0.22))
        .close();
    fill(scene, shell.clone(), root, GRAPHITE);
    stroke(scene, shell, root, accent(state), 0.05);
    let stride = (phase * 0.25).sin() * 0.12;
    for side in [-1.0, 1.0] {
        let mut leg = VectorPath::new(VectorPoint::new(side * 0.28, -0.34));
        leg.line_to(VectorPoint::new(side * 0.32 + stride * side, -0.52));
        stroke(scene, leg, root, MIST, 0.05);
    }
    let rack_shift = if enemy.actor().character().velocity.x * enemy.actor().ai().facing() < -0.2 {
        -0.15
    } else {
        0.0
    };
    for index in 0..3 {
        let mine = VectorPath::circle(
            VectorPoint::new(-0.22 + index as f32 * 0.22, 0.25 + rack_shift),
            0.09,
        );
        stroke(scene, mine, root, accent(state), 0.03);
    }
}

fn draw_telegraph(scene: &mut Scene, enemy: &Biome2Enemy, center: VectorPoint) {
    match enemy.kind() {
        Biome2EnemyKind::Charger => {
            for offset in [0.0, 0.45, 0.9] {
                let mut arrow =
                    VectorPath::new(VectorPoint::new(center.x + offset, center.y + 0.4));
                arrow
                    .line_to(VectorPoint::new(center.x + offset + 0.35, center.y))
                    .line_to(VectorPoint::new(center.x + offset, center.y - 0.4));
                stroke(scene, arrow, Transform2::IDENTITY, WARNING, 0.045);
            }
        }
        Biome2EnemyKind::Mortar => {
            let target = enemy
                .actor()
                .ai()
                .last_known_target()
                .map(|point| VectorPoint::new(point.x, point.y))
                .unwrap_or(center);
            for offset in [-2.0, 0.0, 2.0] {
                stroke(
                    scene,
                    VectorPath::circle(VectorPoint::new(target.x + offset, target.y), 1.1),
                    Transform2::IDENTITY,
                    WARNING,
                    0.035,
                );
            }
        }
        Biome2EnemyKind::Drifter => {
            for direction in [-1.0, 1.0] {
                let mut shard =
                    VectorPath::new(VectorPoint::new(center.x + direction * 0.4, center.y + 0.6));
                shard
                    .line_to(VectorPoint::new(center.x + direction * 0.8, center.y))
                    .line_to(VectorPoint::new(center.x + direction * 0.4, center.y - 0.6));
                stroke(scene, shard, Transform2::IDENTITY, WARNING, 0.04);
            }
        }
        Biome2EnemyKind::MineLayer => {
            if let Some(target) = enemy.actor().ai().last_known_target() {
                stroke(
                    scene,
                    VectorPath::circle(VectorPoint::new(target.x, target.y), 1.6),
                    Transform2::IDENTITY,
                    WARNING,
                    0.035,
                );
            }
        }
    }
}

fn draw_mines(scene: &mut Scene, enemy: &Biome2Enemy) {
    for mine in enemy.mines() {
        let center = VectorPoint::new(mine.center.x, mine.center.y);
        stroke(
            scene,
            VectorPath::circle(center, mine.radius),
            Transform2::IDENTITY,
            DANGER,
            0.03,
        );
        for index in 0..8 {
            let angle = index as f32 * std::f32::consts::FRAC_PI_4;
            let inner = 0.18 + u16::from(index >= (45 - mine.remaining_ticks) / 6) as f32 * 0.05;
            let mut tick = VectorPath::new(VectorPoint::new(
                center.x + angle.cos() * inner,
                center.y + angle.sin() * inner,
            ));
            tick.line_to(VectorPoint::new(
                center.x + angle.cos() * 0.32,
                center.y + angle.sin() * 0.32,
            ));
            stroke(scene, tick, Transform2::IDENTITY, WARNING, 0.035);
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

    use crate::biome2_enemies::Biome2EnemyCatalog;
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

    fn target(kind: Biome2EnemyKind) -> CombatTarget {
        let (x, y) = if matches!(kind, Biome2EnemyKind::Mortar | Biome2EnemyKind::Drifter) {
            (2.0, 3.5)
        } else {
            (1.5, 1.0)
        };
        CombatTarget {
            damage: DamageTarget::new(EntityId(1), Team::Player),
            body: Aabb::new(Vec2::new(x, y), Vec2::new(x + 1.0, y + 2.0)),
        }
    }

    fn spawn(kind: Biome2EnemyKind) -> Biome2Enemy {
        let y = match kind {
            Biome2EnemyKind::Charger => 1.46,
            Biome2EnemyKind::Mortar | Biome2EnemyKind::Drifter => 4.0,
            Biome2EnemyKind::MineLayer => 1.56,
        };
        Biome2EnemyCatalog::load_embedded()
            .unwrap()
            .spawn(kind, EntityId(20), Vec2::new(0.0, y))
            .unwrap()
    }

    #[test]
    fn four_silhouettes_have_unique_valid_geometry() {
        let mut signatures = BTreeSet::new();
        for kind in Biome2EnemyKind::ALL {
            let enemy = spawn(kind);
            let mut scene = scene(VectorPoint::new(1920.0, 1080.0));
            Biome2Visual::new(kind).draw(&mut scene, &enemy);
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
        for kind in Biome2EnemyKind::ALL {
            let world = world();
            let mut combat = CombatWorld::new(world.collision().clone());
            let mut enemy = spawn(kind);
            let mut visual = Biome2Visual::new(kind);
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
    fn mine_timer_and_phase_duplicates_add_repeatable_non_color_geometry() {
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut minelayer = spawn(Biome2EnemyKind::MineLayer);
        for _ in 0..33 {
            minelayer.step(
                &world,
                &mut combat,
                target(Biome2EnemyKind::MineLayer),
                true,
                DT,
            );
        }
        assert_eq!(minelayer.mines().len(), 1);
        let visual = Biome2Visual::new(Biome2EnemyKind::MineLayer);
        let mut mine_scene = scene(VectorPoint::new(1920.0, 1080.0));
        visual.draw(&mut mine_scene, &minelayer);
        assert!(mine_scene.commands.iter().any(|command| {
            matches!(command.paint, Paint::Stroke(stroke) if stroke.color == DANGER)
        }));
        let mut repeated = scene(VectorPoint::new(1920.0, 1080.0));
        visual.draw(&mut repeated, &minelayer);
        assert_eq!(mine_scene.commands, repeated.commands);

        let mut drifter = spawn(Biome2EnemyKind::Drifter);
        drifter
            .apply_damage(crate::combat::DamagePacket::new(
                crate::combat::DamageSource {
                    entity: EntityId(1),
                    team: Team::Player,
                },
                crate::content::DamageType::Kinetic,
                5.0,
            ))
            .unwrap();
        drifter.step(
            &world,
            &mut combat,
            target(Biome2EnemyKind::Drifter),
            true,
            DT,
        );
        let mut phase = scene(VectorPoint::new(1920.0, 1080.0));
        Biome2Visual::new(Biome2EnemyKind::Drifter).draw(&mut phase, &drifter);
        assert!(phase.commands.iter().any(|command| {
            matches!(command.paint, Paint::Stroke(stroke) if stroke.color == WARNING)
        }));
    }
}
