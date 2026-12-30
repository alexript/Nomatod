use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};

use crate::biome4_enemies::{Biome4Enemy, Biome4EnemyKind};
use crate::enemy_ai::AiState;

const GRAPHITE: Color = Color::rgba(0.125, 0.165, 0.208, 1.0);
const STEEL: Color = Color::rgba(0.325, 0.384, 0.451, 1.0);
const MIST: Color = Color::rgba(0.839, 0.886, 0.910, 1.0);
const WARNING: Color = Color::rgba(1.0, 0.710, 0.278, 1.0);
const DANGER: Color = Color::rgba(1.0, 0.349, 0.392, 1.0);

#[derive(Debug, Clone)]
pub struct Biome4Visual {
    kind: Biome4EnemyKind,
    ticks: u64,
}

impl Biome4Visual {
    pub fn new(kind: Biome4EnemyKind) -> Self {
        Self { kind, ticks: 0 }
    }

    pub fn step(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
    }

    pub fn draw(&self, scene: &mut Scene, enemy: &Biome4Enemy) {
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
            Biome4EnemyKind::Rammer => draw_rammer(scene, enemy, root, self.ticks as f32),
            Biome4EnemyKind::Climber => draw_climber(scene, enemy, root, self.ticks as f32),
            Biome4EnemyKind::Catapult => draw_catapult(scene, enemy, root, self.ticks as f32),
            Biome4EnemyKind::Skater => draw_skater(scene, enemy, root, self.ticks as f32),
        }
        if state == AiState::Telegraph {
            draw_telegraph(scene, enemy, center);
        }
        match self.kind {
            Biome4EnemyKind::Catapult => draw_shells(scene, enemy),
            Biome4EnemyKind::Skater => draw_mines(scene, enemy),
            _ => {}
        }
    }
}

fn draw_rammer(scene: &mut Scene, enemy: &Biome4Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let crouch = if state == AiState::Telegraph {
        0.12
    } else {
        0.0
    };
    let mut body = VectorPath::new(VectorPoint::new(-0.62, -0.3));
    body.line_to(VectorPoint::new(0.15, -0.35 + crouch))
        .line_to(VectorPoint::new(0.72, 0.0))
        .line_to(VectorPoint::new(0.15, 0.35 - crouch))
        .line_to(VectorPoint::new(-0.62, 0.2))
        .close();
    fill(scene, body.clone(), root, GRAPHITE);
    stroke(scene, body.clone(), root, accent(state), 0.05);
    let stride = (phase * 0.35).sin() * 0.12;
    for side in [-1.0, 1.0] {
        let mut leg = VectorPath::new(VectorPoint::new(side * 0.25 - 0.1, -0.25));
        leg.line_to(VectorPoint::new(side * 0.32 + stride, -0.48));
        stroke(scene, leg, root, MIST, 0.045);
    }
    if enemy.dash_ticks_remaining() > 0 {
        for offset in [-0.4, -0.75, -1.1] {
            let ghost = Transform2 {
                translation: VectorPoint::new(offset, 0.0),
                ..root
            };
            stroke(scene, body.clone(), ghost, WARNING, 0.03);
        }
        stroke(
            scene,
            VectorPath::circle(VectorPoint::default(), 1.2),
            root,
            DANGER,
            0.035,
        );
    }
}

fn draw_climber(scene: &mut Scene, enemy: &Biome4Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let airborne = !enemy.actor().character().grounded;
    let bob = if airborne {
        0.12
    } else {
        (phase * 0.12).sin() * 0.03
    };
    let mut body = VectorPath::new(VectorPoint::new(-0.45, -0.4 + bob));
    body.line_to(VectorPoint::new(0.45, -0.4 + bob))
        .line_to(VectorPoint::new(0.3, 0.4 + bob))
        .line_to(VectorPoint::new(0.0, 0.15 + bob))
        .line_to(VectorPoint::new(-0.3, 0.4 + bob))
        .close();
    fill(scene, body.clone(), root, GRAPHITE);
    stroke(scene, body, root, accent(state), 0.05);
    for side in [-1.0, 1.0] {
        let mut spring = VectorPath::new(VectorPoint::new(side * 0.25, -0.35));
        spring
            .line_to(VectorPoint::new(side * 0.35, -0.48))
            .line_to(VectorPoint::new(side * 0.15, -0.58))
            .line_to(VectorPoint::new(side * 0.3, -0.68));
        stroke(scene, spring, root, MIST, 0.04);
    }
}

fn draw_catapult(scene: &mut Scene, enemy: &Biome4Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let base = VectorPath::rectangle(VectorPoint::new(-0.55, -0.5), VectorPoint::new(0.55, 0.15));
    fill(scene, base.clone(), root, GRAPHITE);
    stroke(scene, base, root, accent(state), 0.05);
    let angle = if state == AiState::Telegraph {
        -0.65
    } else {
        (phase * 0.08).sin() * 0.15
    };
    let mut arm = VectorPath::new(VectorPoint::new(-0.3, -0.05));
    arm.line_to(VectorPoint::new(0.45, angle));
    stroke(scene, arm, root, MIST, 0.075);
    for x in [-0.32, 0.32] {
        let wheel = VectorPath::circle(VectorPoint::new(x, -0.42), 0.16);
        stroke(scene, wheel, root, accent(state), 0.04);
    }
}

fn draw_skater(scene: &mut Scene, enemy: &Biome4Enemy, root: Transform2, phase: f32) {
    let state = enemy.actor().ai().state();
    let stretch = if enemy.actor().character().grounded {
        1.0
    } else {
        1.25
    };
    let mut body = VectorPath::new(VectorPoint::new(-0.55, 0.0));
    body.line_to(VectorPoint::new(0.0, 0.5 * stretch))
        .line_to(VectorPoint::new(0.55, 0.0))
        .line_to(VectorPoint::new(0.0, -0.5 * stretch))
        .close();
    fill(scene, body.clone(), root, GRAPHITE);
    stroke(scene, body, root, accent(state), 0.045);
    for side in [-1.0, 1.0] {
        let mut skid = VectorPath::new(VectorPoint::new(side * 0.3, -0.45));
        skid.line_to(VectorPoint::new(
            side * 0.45 + (phase * 0.2).sin() * 0.08,
            -0.55,
        ));
        stroke(scene, skid, root, MIST, 0.04);
    }
}

fn draw_telegraph(scene: &mut Scene, enemy: &Biome4Enemy, center: VectorPoint) {
    match enemy.kind() {
        Biome4EnemyKind::Rammer => {
            for offset in [0.0, 0.45, 0.9] {
                let mut arrow =
                    VectorPath::new(VectorPoint::new(center.x + offset, center.y + 0.4));
                arrow
                    .line_to(VectorPoint::new(center.x + offset + 0.35, center.y))
                    .line_to(VectorPoint::new(center.x + offset, center.y - 0.4));
                stroke(scene, arrow, Transform2::IDENTITY, WARNING, 0.045);
            }
            stroke(
                scene,
                VectorPath::circle(center, 2.0),
                Transform2::IDENTITY,
                DANGER,
                0.025,
            );
        }
        Biome4EnemyKind::Climber => {
            let mut arrow = VectorPath::new(VectorPoint::new(center.x - 0.3, center.y + 0.8));
            arrow
                .line_to(VectorPoint::new(center.x, center.y + 0.3))
                .line_to(VectorPoint::new(center.x + 0.3, center.y + 0.8))
                .line_to(VectorPoint::new(center.x, center.y - 0.8));
            stroke(scene, arrow, Transform2::IDENTITY, WARNING, 0.05);
        }
        Biome4EnemyKind::Catapult => {
            for index in 0..8 {
                let x = index as f32 * 0.35;
                let y = 0.6 + index as f32 * 0.15 - index as f32 * index as f32 * 0.025;
                stroke(
                    scene,
                    VectorPath::circle(VectorPoint::new(center.x + x, center.y + y), 0.055),
                    Transform2::IDENTITY,
                    WARNING,
                    0.025,
                );
            }
        }
        Biome4EnemyKind::Skater => {
            for offset in [-0.35, 0.0, 0.35] {
                let mut chevron =
                    VectorPath::new(VectorPoint::new(center.x - 0.2, center.y + offset));
                chevron
                    .line_to(VectorPoint::new(center.x, center.y + offset - 0.3))
                    .line_to(VectorPoint::new(center.x + 0.2, center.y + offset));
                stroke(scene, chevron, Transform2::IDENTITY, WARNING, 0.04);
            }
        }
    }
}

fn draw_shells(scene: &mut Scene, enemy: &Biome4Enemy) {
    for shell in enemy.shells() {
        let center = VectorPoint::new(
            (shell.body.min.x + shell.body.max.x) * 0.5,
            (shell.body.min.y + shell.body.max.y) * 0.5,
        );
        stroke(
            scene,
            VectorPath::circle(center, 0.18),
            Transform2::IDENTITY,
            DANGER,
            0.045,
        );
        let mut trail = VectorPath::new(center);
        trail.line_to(VectorPoint::new(
            center.x - shell.velocity.x * 0.08,
            center.y - shell.velocity.y * 0.08,
        ));
        stroke(scene, trail, Transform2::IDENTITY, WARNING, 0.03);
    }
}

fn draw_mines(scene: &mut Scene, enemy: &Biome4Enemy) {
    for mine in enemy.mines() {
        let center = VectorPoint::new(mine.center.x, mine.center.y);
        stroke(
            scene,
            VectorPath::circle(center, mine.radius),
            Transform2::IDENTITY,
            DANGER,
            0.03,
        );
        for index in 0..(mine.remaining_ticks / 5 + 1) {
            let y = center.y - 0.45 - index as f32 * 0.09;
            let mut tick = VectorPath::new(VectorPoint::new(center.x - 0.15, y));
            tick.line_to(VectorPoint::new(center.x + 0.15, y));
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

    use crate::biome4_enemies::Biome4EnemyCatalog;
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

    fn target(kind: Biome4EnemyKind) -> CombatTarget {
        let y = if kind == Biome4EnemyKind::Climber {
            1.2
        } else {
            1.0
        };
        CombatTarget {
            damage: DamageTarget::new(EntityId(1), Team::Player),
            body: Aabb::new(Vec2::new(0.0, y), Vec2::new(1.0, y + 2.0)),
        }
    }

    fn spawn(kind: Biome4EnemyKind) -> Biome4Enemy {
        let y = match kind {
            Biome4EnemyKind::Rammer => 1.46,
            Biome4EnemyKind::Climber => 1.56,
            Biome4EnemyKind::Catapult => 1.56,
            Biome4EnemyKind::Skater => 1.56,
        };
        Biome4EnemyCatalog::load_embedded()
            .unwrap()
            .spawn(kind, EntityId(40), Vec2::new(0.0, y))
            .unwrap()
    }

    #[test]
    fn four_silhouettes_have_unique_valid_geometry() {
        let mut signatures = BTreeSet::new();
        for kind in Biome4EnemyKind::ALL {
            let enemy = spawn(kind);
            let mut scene = scene(VectorPoint::new(1920.0, 1080.0));
            Biome4Visual::new(kind).draw(&mut scene, &enemy);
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
        for kind in Biome4EnemyKind::ALL {
            let world = world();
            let mut combat = CombatWorld::new(world.collision().clone());
            let mut enemy = spawn(kind);
            let mut visual = Biome4Visual::new(kind);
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
    fn shells_and_mines_are_repeatable_non_color_geometry() {
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut catapult = spawn(Biome4EnemyKind::Catapult);
        for _ in 0..37 {
            catapult.step(
                &world,
                &mut combat,
                target(Biome4EnemyKind::Catapult),
                true,
                DT,
            );
        }
        assert_eq!(catapult.shells().len(), 1);
        let visual = Biome4Visual::new(Biome4EnemyKind::Catapult);
        let mut first = scene(VectorPoint::new(1920.0, 1080.0));
        visual.draw(&mut first, &catapult);
        let mut second = scene(VectorPoint::new(1920.0, 1080.0));
        visual.draw(&mut second, &catapult);
        assert_eq!(first.commands, second.commands);

        let mut skater = spawn(Biome4EnemyKind::Skater);
        for _ in 0..29 {
            skater.step(
                &world,
                &mut combat,
                target(Biome4EnemyKind::Skater),
                true,
                DT,
            );
        }
        assert_eq!(skater.mines().len(), 1);
        let mut scene = scene(VectorPoint::new(1920.0, 1080.0));
        Biome4Visual::new(Biome4EnemyKind::Skater).draw(&mut scene, &skater);
        assert!(scene.commands.iter().any(|command| {
            matches!(command.paint, Paint::Stroke(stroke) if stroke.color == DANGER)
        }));
    }
}
