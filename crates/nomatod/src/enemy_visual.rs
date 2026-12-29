use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};

use crate::content::EnemyMovementKind;
use crate::enemy_actor::EnemyActor;
use crate::enemy_ai::AiState;

const GRAPHITE: Color = Color::rgba(0.125, 0.165, 0.208, 1.0);
const STEEL: Color = Color::rgba(0.325, 0.384, 0.451, 1.0);
const MIST: Color = Color::rgba(0.839, 0.886, 0.910, 1.0);
const WARNING: Color = Color::rgba(1.0, 0.710, 0.278, 1.0);
const DANGER: Color = Color::rgba(1.0, 0.349, 0.392, 1.0);
const SENSOR: Color = Color::rgba(0.392, 0.710, 1.0, 0.55);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnemyDebugDraw {
    pub sensors: bool,
    pub target_lines: bool,
}

impl Default for EnemyDebugDraw {
    fn default() -> Self {
        Self {
            sensors: true,
            target_lines: true,
        }
    }
}

pub fn draw_enemy(scene: &mut Scene, enemy: &EnemyActor, debug: EnemyDebugDraw) {
    let body = enemy.body();
    let center = VectorPoint::new(
        (body.min.x + body.max.x) * 0.5,
        (body.min.y + body.max.y) * 0.5,
    );
    let state = enemy.ai().state();
    let accent = match state {
        AiState::Telegraph => WARNING,
        AiState::Attack => DANGER,
        AiState::Hurt => MIST,
        AiState::Dead => Color::rgba(STEEL.r, STEEL.g, STEEL.b, 0.35),
        _ => STEEL,
    };
    let root = Transform2 {
        translation: center,
        scale: VectorPoint::new(
            (body.max.x - body.min.x) * enemy.ai().facing(),
            body.max.y - body.min.y,
        ),
        ..Transform2::IDENTITY
    };

    match enemy.behavior().movement.kind {
        EnemyMovementKind::Ground => draw_ground(scene, root, accent, state),
        EnemyMovementKind::Flying => draw_flying(scene, root, accent, state),
        EnemyMovementKind::Stationary => draw_stationary(scene, root, accent, state),
    }
    if state == AiState::Telegraph {
        draw_telegraph(scene, enemy, center);
    }
    if debug.sensors && state != AiState::Dead {
        draw_sensors(scene, enemy, center);
    }
    if debug.target_lines {
        if let Some(target) = enemy.ai().last_known_target() {
            line(
                scene,
                center,
                VectorPoint::new(target.x, target.y),
                if enemy.ai().target_visible() {
                    SENSOR
                } else {
                    WARNING
                },
                0.018,
            );
        }
    }
}

fn draw_ground(scene: &mut Scene, root: Transform2, accent: Color, state: AiState) {
    let mut wedge = VectorPath::new(VectorPoint::new(-0.5, -0.2));
    wedge
        .line_to(VectorPoint::new(-0.25, 0.35))
        .line_to(VectorPoint::new(0.2, 0.42))
        .line_to(VectorPoint::new(0.5, 0.05))
        .line_to(VectorPoint::new(0.25, -0.28))
        .close();
    fill(scene, wedge.clone(), root, GRAPHITE);
    stroke(scene, wedge, root, accent, 0.035);
    let leg_spread = if state == AiState::Telegraph {
        0.5
    } else {
        0.35
    };
    for (start, middle, end) in [
        (
            VectorPoint::new(-0.25, -0.15),
            VectorPoint::new(-0.45, -0.38),
            VectorPoint::new(-leg_spread, -0.5),
        ),
        (
            VectorPoint::new(0.15, -0.18),
            VectorPoint::new(0.35, -0.38),
            VectorPoint::new(leg_spread, -0.5),
        ),
        (
            VectorPoint::new(0.28, 0.0),
            VectorPoint::new(0.48, -0.25),
            VectorPoint::new(0.42, -0.5),
        ),
    ] {
        let mut leg = VectorPath::new(start);
        leg.line_to(middle).line_to(end);
        stroke(scene, leg, root, MIST, 0.025);
    }
    fill(
        scene,
        VectorPath::circle(VectorPoint::new(0.24, 0.52), 0.09),
        root,
        accent,
    );
}

fn draw_flying(scene: &mut Scene, root: Transform2, accent: Color, state: AiState) {
    let wing_height = if state == AiState::Telegraph {
        0.08
    } else {
        0.32
    };
    for direction in [-1.0, 1.0] {
        let mut wing = VectorPath::new(VectorPoint::new(0.0, 0.1));
        wing.line_to(VectorPoint::new(direction * 0.62, wing_height))
            .line_to(VectorPoint::new(direction * 0.4, -0.12))
            .close();
        fill(scene, wing.clone(), root, GRAPHITE);
        stroke(scene, wing, root, accent, 0.035);
    }
    let mut core = VectorPath::new(VectorPoint::new(0.0, 0.48));
    core.line_to(VectorPoint::new(0.28, 0.0))
        .line_to(VectorPoint::new(0.0, -0.48))
        .line_to(VectorPoint::new(-0.28, 0.0))
        .close();
    fill(scene, core.clone(), root, STEEL);
    stroke(scene, core, root, MIST, 0.025);
    fill(
        scene,
        VectorPath::circle(VectorPoint::new(0.0, 0.08), 0.08),
        root,
        accent,
    );
}

fn draw_stationary(scene: &mut Scene, root: Transform2, accent: Color, state: AiState) {
    let mut base = VectorPath::new(VectorPoint::new(-0.45, -0.5));
    base.line_to(VectorPoint::new(0.45, -0.5))
        .line_to(VectorPoint::new(0.28, -0.05))
        .line_to(VectorPoint::new(-0.28, -0.05))
        .close();
    fill(scene, base.clone(), root, GRAPHITE);
    stroke(scene, base, root, accent, 0.035);
    fill(
        scene,
        VectorPath::rectangle(VectorPoint::new(-0.2, -0.05), VectorPoint::new(0.2, 0.35)),
        root,
        STEEL,
    );
    let barrel_y = if state == AiState::Telegraph {
        0.48
    } else {
        0.32
    };
    let mut barrel = VectorPath::new(VectorPoint::new(0.0, 0.2));
    barrel.line_to(VectorPoint::new(0.52, barrel_y));
    stroke(scene, barrel, root, MIST, 0.07);
    let mut sight = VectorPath::new(VectorPoint::new(-0.12, 0.3));
    sight
        .line_to(VectorPoint::new(0.0, 0.5))
        .line_to(VectorPoint::new(0.12, 0.3))
        .close();
    fill(scene, sight, root, accent);
}

fn draw_telegraph(scene: &mut Scene, enemy: &EnemyActor, center: VectorPoint) {
    stroke(
        scene,
        VectorPath::circle(center, enemy.behavior().attack.range),
        Transform2::IDENTITY,
        WARNING,
        0.035,
    );
    let direction = enemy.ai().facing();
    let mut marker = VectorPath::new(center);
    marker
        .line_to(VectorPoint::new(
            center.x + direction * 0.35,
            center.y + 0.45,
        ))
        .line_to(VectorPoint::new(center.x + direction * 0.55, center.y))
        .close();
    stroke(scene, marker, Transform2::IDENTITY, DANGER, 0.04);
}

fn draw_sensors(scene: &mut Scene, enemy: &EnemyActor, center: VectorPoint) {
    let parameters = enemy.ai().parameters();
    stroke(
        scene,
        VectorPath::circle(center, parameters.detection_range),
        Transform2::IDENTITY,
        SENSOR,
        0.018,
    );
    if parameters.field_of_view_degrees < 360.0 {
        let facing = if enemy.ai().facing() < 0.0 {
            std::f32::consts::PI
        } else {
            0.0
        };
        let half = parameters.field_of_view_degrees.to_radians() * 0.5;
        for angle in [facing - half, facing + half] {
            line(
                scene,
                center,
                VectorPoint::new(
                    center.x + angle.cos() * parameters.detection_range,
                    center.y + angle.sin() * parameters.detection_range,
                ),
                SENSOR,
                0.018,
            );
        }
    }
}

fn line(scene: &mut Scene, from: VectorPoint, to: VectorPoint, color: Color, width: f32) {
    let mut path = VectorPath::new(from);
    path.line_to(to);
    stroke(scene, path, Transform2::IDENTITY, color, width);
}

fn fill(scene: &mut Scene, path: VectorPath, transform: Transform2, color: Color) {
    scene.draw(path, transform, Paint::Fill(Fill { color }));
}

fn stroke(scene: &mut Scene, path: VectorPath, transform: Transform2, color: Color, width: f32) {
    scene.draw(path, transform, Paint::Stroke(Stroke { color, width }));
}

#[cfg(test)]
mod tests {
    use crate::combat::{CombatTarget, CombatWorld, DamageTarget, EntityId, Team};
    use crate::content::{Attack, Damage, DamageType, EnemyMovement};
    use crate::enemy_actor::EnemyBehavior;
    use crate::enemy_ai::AiParameters;
    use syringa_p::graphics::vector::Camera2;
    use syringa_p::physics::{Aabb, Vec2};
    use syringa_p::platform::PlatformWorld;

    use super::*;

    fn actor(kind: EnemyMovementKind) -> EnemyActor {
        EnemyActor::new(
            EntityId(10),
            Aabb::new(Vec2::new(-0.5, -0.75), Vec2::new(0.5, 0.75)),
            30,
            AiParameters {
                field_of_view_degrees: 120.0,
                telegraph_ticks: 10,
                ..AiParameters::default()
            },
            EnemyBehavior {
                movement: EnemyMovement {
                    kind,
                    speed: 3.0,
                    acceleration: 20.0,
                    jump_speed: Some(10.0),
                },
                attack: Attack {
                    name: "enemy.visual.attack".to_owned(),
                    damage: Damage {
                        amount: 5.0,
                        kind: DamageType::Kinetic,
                    },
                    cooldown_ticks: 20,
                    range: 2.0,
                    projectile: None,
                },
                patrol_radius: 2.0,
                gravity: 35.0,
                max_fall_speed: 20.0,
            },
        )
    }

    fn scene() -> Scene {
        Scene::new(
            Color::rgba(0.043, 0.063, 0.094, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(1920.0, 1080.0),
                world_height: 12.0,
            },
        )
    }

    #[test]
    fn three_archetypes_have_distinct_valid_vector_silhouettes() {
        let mut command_counts = Vec::new();
        for kind in [
            EnemyMovementKind::Ground,
            EnemyMovementKind::Flying,
            EnemyMovementKind::Stationary,
        ] {
            let enemy = actor(kind);
            let mut scene = scene();
            draw_enemy(&mut scene, &enemy, EnemyDebugDraw::default());
            assert!(
                scene
                    .tessellate()
                    .is_ok_and(|mesh| !mesh.indices.is_empty())
            );
            command_counts.push(scene.commands.len());
        }
        command_counts.sort_unstable();
        command_counts.dedup();
        assert_eq!(command_counts.len(), 3);
    }

    #[test]
    fn telegraph_geometry_is_present_without_debug_or_color_dependency() {
        let mut enemy = actor(EnemyMovementKind::Ground);
        let world = PlatformWorld::new();
        let mut combat = CombatWorld::new(world.collision().clone());
        let target = CombatTarget {
            damage: DamageTarget::new(EntityId(1), Team::Player),
            body: Aabb::new(Vec2::new(0.5, -0.75), Vec2::new(1.5, 0.75)),
        };
        enemy.step(&world, &mut combat, target, true, 1.0 / 60.0);
        assert_eq!(enemy.ai().state(), AiState::Telegraph);
        let mut with_debug = scene();
        draw_enemy(&mut with_debug, &enemy, EnemyDebugDraw::default());
        let mut without_debug = scene();
        draw_enemy(
            &mut without_debug,
            &enemy,
            EnemyDebugDraw {
                sensors: false,
                target_lines: false,
            },
        );
        assert!(without_debug.commands.len() < with_debug.commands.len());
        assert!(without_debug.commands.iter().any(|command| {
            matches!(command.paint, Paint::Stroke(stroke) if stroke.color == WARNING)
        }));
        assert!(without_debug.commands.iter().any(|command| {
            matches!(command.paint, Paint::Stroke(stroke) if stroke.color == DANGER)
        }));
        assert!(without_debug.tessellate().is_ok());
    }

    #[test]
    fn debug_sensors_follow_fov_and_stop_after_death() {
        let mut enemy = actor(EnemyMovementKind::Stationary);
        let mut before_death = scene();
        draw_enemy(&mut before_death, &enemy, EnemyDebugDraw::default());
        assert!(before_death.commands.len() >= 7);
        let packet = crate::combat::DamagePacket::new(
            crate::combat::DamageSource {
                entity: EntityId(1),
                team: crate::combat::Team::Player,
            },
            DamageType::Energy,
            100.0,
        );
        enemy.apply_damage(packet).unwrap();
        let mut dead = scene();
        draw_enemy(&mut dead, &enemy, EnemyDebugDraw::default());
        assert!(dead.commands.len() < before_death.commands.len());
    }
}
