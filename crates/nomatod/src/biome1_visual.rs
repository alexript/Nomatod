use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};

use crate::biome1_enemies::{Biome1Enemy, Biome1EnemyKind};
use crate::enemy_ai::AiState;

const GRAPHITE: Color = Color::rgba(0.125, 0.165, 0.208, 1.0);
const STEEL: Color = Color::rgba(0.325, 0.384, 0.451, 1.0);
const MIST: Color = Color::rgba(0.839, 0.886, 0.910, 1.0);
const WARNING: Color = Color::rgba(1.0, 0.710, 0.278, 1.0);
const DANGER: Color = Color::rgba(1.0, 0.349, 0.392, 1.0);

#[derive(Debug, Clone)]
pub struct Biome1Visual {
    kind: Biome1EnemyKind,
    ticks: u64,
}

impl Biome1Visual {
    pub fn new(kind: Biome1EnemyKind) -> Self {
        Self { kind, ticks: 0 }
    }

    pub fn step(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
    }

    pub fn draw(&self, scene: &mut Scene, enemy: &Biome1Enemy) {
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
            root.scale.y *= 0.18;
            root.rotation = 0.35;
        }
        let phase = self.ticks as f32;
        match self.kind {
            Biome1EnemyKind::Pouncer => draw_pouncer(scene, enemy, root, phase),
            Biome1EnemyKind::Evader => draw_evader(scene, enemy, root, phase),
            Biome1EnemyKind::ZoneWarden => draw_zone_warden(scene, enemy, root, phase),
            Biome1EnemyKind::Guardian => draw_guardian(scene, enemy, root, phase),
        }
        if state == AiState::Telegraph {
            draw_attack_telegraph(scene, enemy, center);
        }
        if enemy.counter_ticks_remaining().is_some() {
            draw_counter_telegraph(scene, center, enemy.counter_ticks_remaining().unwrap_or(0));
        }
    }
}

fn draw_pouncer(scene: &mut Scene, enemy: &Biome1Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let airborne = !enemy.actor().character().grounded;
    let crouch = if state == AiState::Telegraph {
        0.12
    } else {
        0.0
    };
    let bob = if airborne || state == AiState::Telegraph {
        0.0
    } else {
        (phase * 0.12).sin() * 0.025
    };
    let mut body = VectorPath::new(VectorPoint::new(-0.52, -0.18 + bob));
    body.line_to(VectorPoint::new(-0.28, 0.3 + bob - crouch))
        .line_to(VectorPoint::new(0.28, 0.38 + bob - crouch))
        .line_to(VectorPoint::new(0.55, 0.02 + bob))
        .line_to(VectorPoint::new(0.2, -0.28 + bob))
        .close();
    fill(scene, body.clone(), root, GRAPHITE);
    stroke(scene, body, root, accent(state), 0.04);
    let tuck = if airborne { 0.22 } else { 0.0 };
    let stride = if airborne {
        0.0
    } else {
        (phase * 0.3).sin() * 0.12
    };
    for (side, offset) in [(-1.0, stride), (1.0, -stride)] {
        let mut leg = VectorPath::new(VectorPoint::new(side * 0.25, -0.16));
        leg.line_to(VectorPoint::new(side * (0.42 - tuck), -0.38 + tuck))
            .line_to(VectorPoint::new(side * 0.48 + offset, -0.48 + tuck));
        stroke(scene, leg, root, MIST, 0.04);
    }
    let mut horn = VectorPath::new(VectorPoint::new(0.24, 0.25 - crouch));
    horn.line_to(VectorPoint::new(0.62, 0.52 - crouch))
        .line_to(VectorPoint::new(0.42, 0.12 - crouch));
    stroke(scene, horn, root, accent(state), 0.045);
}

fn draw_evader(scene: &mut Scene, enemy: &Biome1Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let evading = enemy.actor().character().velocity.x * enemy.actor().ai().facing() < -0.2;
    let flap = if evading {
        -0.22
    } else {
        (phase * 0.32).sin() * 0.2
    };
    for side in [-1.0, 1.0] {
        let mut wing = VectorPath::new(VectorPoint::new(side * 0.08, 0.12));
        wing.line_to(VectorPoint::new(side * 0.68, 0.3 + flap))
            .line_to(VectorPoint::new(side * 0.48, -0.2 - flap * 0.4))
            .line_to(VectorPoint::new(side * 0.12, -0.08))
            .close();
        fill(scene, wing.clone(), root, GRAPHITE);
        stroke(scene, wing, root, accent(state), 0.035);
    }
    let mut core = VectorPath::new(VectorPoint::new(0.0, 0.46));
    core.line_to(VectorPoint::new(0.3, 0.0))
        .line_to(VectorPoint::new(0.0, -0.46))
        .line_to(VectorPoint::new(-0.3, 0.0))
        .close();
    fill(scene, core.clone(), root, STEEL);
    stroke(scene, core, root, MIST, 0.03);
    for side in [-1.0, 1.0] {
        fill(
            scene,
            VectorPath::circle(VectorPoint::new(side * 0.11, 0.08), 0.055),
            root,
            accent(state),
        );
    }
}

fn draw_zone_warden(scene: &mut Scene, enemy: &Biome1Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let mut base = VectorPath::new(VectorPoint::new(-0.48, -0.48));
    base.line_to(VectorPoint::new(0.48, -0.48))
        .line_to(VectorPoint::new(0.32, -0.12))
        .line_to(VectorPoint::new(0.18, 0.38))
        .line_to(VectorPoint::new(-0.18, 0.38))
        .line_to(VectorPoint::new(-0.32, -0.12))
        .close();
    fill(scene, base.clone(), root, GRAPHITE);
    stroke(scene, base, root, accent(state), 0.04);
    for index in 0..4 {
        let angle = phase * 0.025 + index as f32 * std::f32::consts::FRAC_PI_2;
        let transform = Transform2 {
            translation: VectorPoint::new(angle.cos() * 0.42, angle.sin() * 0.2 + 0.15),
            rotation: angle,
            ..root
        };
        let plate =
            VectorPath::rectangle(VectorPoint::new(-0.07, -0.12), VectorPoint::new(0.07, 0.12));
        stroke(scene, plate, transform, MIST, 0.025);
    }
    let mut crown = VectorPath::new(VectorPoint::new(-0.2, 0.4));
    crown
        .line_to(VectorPoint::new(0.0, 0.62))
        .line_to(VectorPoint::new(0.2, 0.4));
    stroke(scene, crown, root, accent(state), 0.045);
}

fn draw_guardian(scene: &mut Scene, enemy: &Biome1Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let mut shell = VectorPath::new(VectorPoint::new(-0.55, -0.38));
    shell
        .line_to(VectorPoint::new(0.42, -0.38))
        .line_to(VectorPoint::new(0.58, 0.22))
        .line_to(VectorPoint::new(0.0, 0.58))
        .line_to(VectorPoint::new(-0.58, 0.22))
        .close();
    fill(scene, shell.clone(), root, GRAPHITE);
    stroke(scene, shell, root, accent(state), 0.05);
    let shield_raise = if enemy.counter_ticks_remaining().is_some() {
        0.18
    } else {
        0.0
    };
    let mut shield = VectorPath::new(VectorPoint::new(0.3, -0.28 + shield_raise));
    shield
        .line_to(VectorPoint::new(0.68, -0.1 + shield_raise))
        .line_to(VectorPoint::new(0.58, 0.38 + shield_raise))
        .line_to(VectorPoint::new(0.28, 0.2 + shield_raise))
        .close();
    fill(scene, shield.clone(), root, STEEL);
    stroke(scene, shield, root, MIST, 0.045);
    let stride = if enemy.actor().character().grounded {
        (phase * 0.22).sin() * 0.12
    } else {
        0.0
    };
    for side in [-1.0, 1.0] {
        let mut leg = VectorPath::new(VectorPoint::new(side * 0.28, -0.3));
        leg.line_to(VectorPoint::new(side * 0.3 + stride * side, -0.5));
        stroke(scene, leg, root, MIST, 0.055);
    }
    if state == AiState::Hurt {
        let mut crack = VectorPath::new(VectorPoint::new(-0.15, 0.4));
        crack
            .line_to(VectorPoint::new(0.02, 0.12))
            .line_to(VectorPoint::new(-0.12, -0.08))
            .line_to(VectorPoint::new(0.1, -0.28));
        stroke(scene, crack, root, MIST, 0.035);
    }
}

fn draw_attack_telegraph(scene: &mut Scene, enemy: &Biome1Enemy, center: VectorPoint) {
    let range = enemy.actor().behavior().attack.range;
    match enemy.kind() {
        Biome1EnemyKind::Pouncer => {
            for side in [-1.0, 1.0] {
                let mut chevron =
                    VectorPath::new(VectorPoint::new(center.x + side * 0.5, center.y + 0.8));
                chevron
                    .line_to(VectorPoint::new(center.x + side * 0.8, center.y + 0.45))
                    .line_to(VectorPoint::new(center.x + side * 0.5, center.y + 0.1));
                stroke(scene, chevron, Transform2::IDENTITY, WARNING, 0.045);
            }
        }
        Biome1EnemyKind::Evader => {
            if let Some(target) = enemy.actor().ai().last_known_target() {
                for offset in [-0.18, 0.0, 0.18] {
                    let mut ray = VectorPath::new(center);
                    ray.line_to(VectorPoint::new(target.x + offset, target.y));
                    stroke(scene, ray, Transform2::IDENTITY, WARNING, 0.022);
                }
            }
        }
        Biome1EnemyKind::ZoneWarden => {
            let target = enemy
                .actor()
                .ai()
                .last_known_target()
                .map(|point| VectorPoint::new(point.x, point.y))
                .unwrap_or(center);
            stroke(
                scene,
                VectorPath::circle(target, range),
                Transform2::IDENTITY,
                WARNING,
                0.035,
            );
            stroke(
                scene,
                VectorPath::circle(target, range * 0.72),
                Transform2::IDENTITY,
                DANGER,
                0.022,
            );
        }
        Biome1EnemyKind::Guardian => {
            let mut arc = VectorPath::new(VectorPoint::new(center.x + 0.4, center.y + 0.6));
            arc.line_to(VectorPoint::new(center.x + 0.85, center.y))
                .line_to(VectorPoint::new(center.x + 0.4, center.y - 0.6));
            stroke(scene, arc, Transform2::IDENTITY, WARNING, 0.055);
        }
    }
}

fn draw_counter_telegraph(scene: &mut Scene, center: VectorPoint, remaining: u16) {
    let radius = 0.85 + (24 - remaining.min(24)) as f32 * 0.025;
    for index in 0..8 {
        let angle = index as f32 * std::f32::consts::FRAC_PI_4;
        let from = VectorPoint::new(
            center.x + angle.cos() * radius,
            center.y + angle.sin() * radius,
        );
        let to = VectorPoint::new(
            center.x + angle.cos() * (radius + 0.22),
            center.y + angle.sin() * (radius + 0.22),
        );
        let mut segment = VectorPath::new(from);
        segment.line_to(to);
        stroke(scene, segment, Transform2::IDENTITY, DANGER, 0.045);
    }
}

fn accent(state: AiState) -> Color {
    match state {
        AiState::Telegraph => WARNING,
        AiState::Attack => DANGER,
        AiState::Hurt => MIST,
        AiState::Dead => STEEL,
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

    use crate::biome1_enemies::Biome1EnemyCatalog;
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

    fn target(kind: Biome1EnemyKind) -> CombatTarget {
        let (x, y) = if kind == Biome1EnemyKind::Evader {
            (2.0, 3.5)
        } else {
            (1.0, 1.0)
        };
        CombatTarget {
            damage: DamageTarget::new(EntityId(1), Team::Player),
            body: Aabb::new(Vec2::new(x, y), Vec2::new(x + 1.0, y + 2.0)),
        }
    }

    fn spawn(kind: Biome1EnemyKind) -> Biome1Enemy {
        let y = match kind {
            Biome1EnemyKind::Pouncer => 1.46,
            Biome1EnemyKind::Evader => 4.0,
            Biome1EnemyKind::ZoneWarden => 1.66,
            Biome1EnemyKind::Guardian => 1.56,
        };
        Biome1EnemyCatalog::load_embedded()
            .unwrap()
            .spawn(kind, EntityId(10), Vec2::new(0.0, y))
            .unwrap()
    }

    #[test]
    fn four_idle_silhouettes_have_distinct_geometry_and_valid_meshes() {
        let mut signatures = BTreeSet::new();
        for kind in Biome1EnemyKind::ALL {
            let enemy = spawn(kind);
            let mut scene = scene(VectorPoint::new(1920.0, 1080.0));
            Biome1Visual::new(kind).draw(&mut scene, &enemy);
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
            assert!(
                signatures.insert(signature),
                "duplicate silhouette for {kind:?}"
            );
        }
        assert_eq!(signatures.len(), 4);
    }

    #[test]
    fn movement_attacks_and_counter_telegraphs_tessellate_at_two_resolutions() {
        for kind in Biome1EnemyKind::ALL {
            let world = world();
            let mut combat = CombatWorld::new(world.collision().clone());
            let mut enemy = spawn(kind);
            let mut visual = Biome1Visual::new(kind);
            enemy.step(&world, &mut combat, target(kind), true, DT);
            visual.step();
            for state in [AiState::Telegraph, AiState::Attack] {
                if state == AiState::Attack {
                    let ticks = enemy.actor().ai().parameters().telegraph_ticks;
                    for _ in 0..ticks {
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
    fn guardian_counter_has_extra_non_color_geometry_and_repeatable_animation() {
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = spawn(Biome1EnemyKind::Guardian);
        enemy.step(
            &world,
            &mut combat,
            target(Biome1EnemyKind::Guardian),
            true,
            DT,
        );
        let visual = Biome1Visual::new(Biome1EnemyKind::Guardian);
        let mut idle = scene(VectorPoint::new(1920.0, 1080.0));
        visual.draw(&mut idle, &enemy);
        enemy
            .apply_damage(crate::combat::DamagePacket::new(
                crate::combat::DamageSource {
                    entity: EntityId(1),
                    team: Team::Player,
                },
                crate::content::DamageType::Kinetic,
                5.0,
            ))
            .unwrap();
        let mut counter = scene(VectorPoint::new(1920.0, 1080.0));
        visual.draw(&mut counter, &enemy);
        assert!(counter.commands.len() >= idle.commands.len() + 8);
        assert!(counter.commands.iter().any(|command| {
            matches!(command.paint, Paint::Stroke(stroke) if stroke.color == DANGER)
        }));

        let first = visual.clone();
        let second = visual;
        let mut repeated = scene(VectorPoint::new(1920.0, 1080.0));
        first.draw(&mut repeated, &enemy);
        let mut other = scene(VectorPoint::new(1920.0, 1080.0));
        second.draw(&mut other, &enemy);
        assert_eq!(repeated.commands, other.commands);
    }
}
