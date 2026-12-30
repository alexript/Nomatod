use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};

use crate::boss_forge_colossus::ForgeColossus;
use crate::content::DamageType;
use crate::enemy_ai::AiState;

const GRAPHITE: Color = Color::rgba(0.125, 0.165, 0.208, 1.0);
const STEEL: Color = Color::rgba(0.325, 0.384, 0.451, 1.0);
const MIST: Color = Color::rgba(0.839, 0.886, 0.910, 1.0);
const ARCANE: Color = Color::rgba(0.698, 0.553, 1.0, 1.0);
const ELECTRIC: Color = Color::rgba(0.333, 0.867, 0.878, 1.0);
const EXPLOSIVE: Color = Color::rgba(1.0, 0.478, 0.271, 1.0);
const WARNING: Color = Color::rgba(1.0, 0.710, 0.278, 1.0);

#[derive(Debug, Clone, Default)]
pub struct ForgeColossusVisual {
    ticks: u64,
}

impl ForgeColossusVisual {
    pub fn step(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
    }

    pub fn draw(&self, scene: &mut Scene, boss: &ForgeColossus) {
        let body = boss.actor().body();
        let center = VectorPoint::new(
            (body.min.x + body.max.x) * 0.5,
            (body.min.y + body.max.y) * 0.5,
        );
        let state = boss.actor().ai().state();
        let mut root = Transform2 {
            translation: center,
            scale: VectorPoint::new(
                (body.max.x - body.min.x) * boss.actor().ai().facing(),
                body.max.y - body.min.y,
            ),
            ..Transform2::IDENTITY
        };
        if state == AiState::Dead {
            root.scale.y *= 0.18;
            root.rotation = 0.2;
        }
        draw_chassis(scene, boss, root, self.ticks as f32);
        match boss.phase() {
            0 => draw_pistons(scene, root, state),
            1 => draw_rebound_volley(scene, boss, root),
            2 => draw_crucible_burst(scene, center),
            _ => {}
        }
        if state == AiState::Telegraph {
            stroke(
                scene,
                VectorPath::circle(center, 1.25),
                Transform2::IDENTITY,
                WARNING,
                0.045,
            );
        }
        if boss.vulnerable_ticks() > 0 {
            draw_vulnerability(scene, center, boss.vulnerable_ticks());
        }
    }
}

fn draw_chassis(scene: &mut Scene, boss: &ForgeColossus, root: Transform2, phase: f32) {
    let state = boss.actor().ai().state();
    let mut chassis = VectorPath::new(VectorPoint::new(-0.82, -0.58));
    chassis
        .line_to(VectorPoint::new(0.82, -0.58))
        .line_to(VectorPoint::new(0.68, 0.35))
        .line_to(VectorPoint::new(0.28, 0.62))
        .line_to(VectorPoint::new(-0.28, 0.62))
        .line_to(VectorPoint::new(-0.68, 0.35))
        .close();
    fill(scene, chassis.clone(), root, GRAPHITE);
    stroke(
        scene,
        chassis,
        root,
        specialization(boss.preferred_damage()),
        0.065,
    );
    for side in [-1.0, 1.0] {
        let shoulder = VectorPath::rectangle(
            VectorPoint::new(side * 0.58 - 0.16, 0.02),
            VectorPoint::new(side * 0.58 + 0.16, 0.36),
        );
        fill(scene, shoulder.clone(), root, STEEL);
        stroke(scene, shoulder, root, MIST, 0.035);
    }
    let furnace =
        VectorPath::rectangle(VectorPoint::new(-0.28, -0.32), VectorPoint::new(0.28, 0.24));
    stroke(scene, furnace, root, MIST, 0.045);
    let pulse = 0.13 + (phase * 0.14).sin() * 0.025;
    fill(
        scene,
        VectorPath::circle(VectorPoint::new(0.0, -0.02), pulse),
        root,
        if state == AiState::Hurt {
            MIST
        } else {
            specialization(boss.preferred_damage())
        },
    );
}

fn draw_pistons(scene: &mut Scene, root: Transform2, state: AiState) {
    let extension = if state == AiState::Telegraph {
        0.18
    } else {
        0.0
    };
    for side in [-1.0, 1.0] {
        let mut piston = VectorPath::new(VectorPoint::new(side * 0.45, -0.42));
        piston
            .line_to(VectorPoint::new(side * (0.58 + extension), -0.7))
            .line_to(VectorPoint::new(side * (0.72 + extension), -0.7));
        stroke(scene, piston, root, WARNING, 0.06);
    }
}

fn draw_rebound_volley(scene: &mut Scene, boss: &ForgeColossus, root: Transform2) {
    for offset in [-0.32, 0.0, 0.32] {
        let mut barrel = VectorPath::new(VectorPoint::new(offset, 0.42));
        barrel.line_to(VectorPoint::new(offset, 0.78));
        stroke(scene, barrel, root, ELECTRIC, 0.055);
    }
    for shell in boss.shells() {
        let center = VectorPoint::new(
            (shell.body.min.x + shell.body.max.x) * 0.5,
            (shell.body.min.y + shell.body.max.y) * 0.5,
        );
        let mut diamond = VectorPath::new(VectorPoint::new(center.x, center.y + 0.2));
        diamond
            .line_to(VectorPoint::new(center.x + 0.2, center.y))
            .line_to(VectorPoint::new(center.x, center.y - 0.2))
            .line_to(VectorPoint::new(center.x - 0.2, center.y))
            .close();
        fill(scene, diamond.clone(), Transform2::IDENTITY, GRAPHITE);
        stroke(scene, diamond, Transform2::IDENTITY, ELECTRIC, 0.035);
        let direction = if shell.velocity.x >= 0.0 { 1.0 } else { -1.0 };
        let mut trail = VectorPath::new(VectorPoint::new(center.x - direction * 0.25, center.y));
        trail.line_to(VectorPoint::new(
            center.x - direction * 0.55,
            center.y - shell.velocity.y * 0.015,
        ));
        stroke(scene, trail, Transform2::IDENTITY, WARNING, 0.035);
        if shell.rebounds_remaining == 0 {
            stroke(
                scene,
                VectorPath::circle(center, 0.3),
                Transform2::IDENTITY,
                EXPLOSIVE,
                0.025,
            );
        }
    }
}

fn draw_crucible_burst(scene: &mut Scene, center: VectorPoint) {
    for offset in [(-2.0, 0.0), (-1.0, 1.5), (0.0, 2.0), (1.0, 1.5), (2.0, 0.0)] {
        stroke(
            scene,
            VectorPath::circle(
                VectorPoint::new(center.x + offset.0, center.y + offset.1),
                1.0,
            ),
            Transform2::IDENTITY,
            EXPLOSIVE,
            0.04,
        );
    }
}

fn draw_vulnerability(scene: &mut Scene, center: VectorPoint, remaining: u16) {
    for index in 0..8 {
        let angle = index as f32 * std::f32::consts::TAU / 8.0 - remaining as f32 * 0.025;
        let mut spoke = VectorPath::new(VectorPoint::new(
            center.x + angle.cos() * 1.35,
            center.y + angle.sin() * 1.35,
        ));
        spoke.line_to(VectorPoint::new(
            center.x + angle.cos() * 1.6,
            center.y + angle.sin() * 1.6,
        ));
        stroke(scene, spoke, Transform2::IDENTITY, WARNING, 0.04);
    }
}

fn specialization(kind: DamageType) -> Color {
    match kind {
        DamageType::Arcane => ARCANE,
        DamageType::Electric => ELECTRIC,
        DamageType::Explosive => EXPLOSIVE,
        _ => MIST,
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
    use syringa_p::graphics::vector::Camera2;
    use syringa_p::physics::{Aabb, Vec2};
    use syringa_p::platform::PlatformWorld;

    use crate::combat::{
        CombatTarget, CombatWorld, DamagePacket, DamageSource, DamageTarget, EntityId, Team,
    };

    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn world() -> PlatformWorld {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-20.0, 0.0), Vec2::new(20.0, 1.0)));
        world
    }

    fn target() -> CombatTarget {
        CombatTarget {
            damage: DamageTarget::new(EntityId(1), Team::Player),
            body: Aabb::new(Vec2::new(1.5, 1.0), Vec2::new(2.5, 3.0)),
        }
    }

    fn packet(kind: DamageType, amount: f32) -> DamagePacket {
        DamagePacket::new(
            DamageSource {
                entity: EntityId(1),
                team: Team::Player,
            },
            kind,
            amount,
        )
    }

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

    #[test]
    fn phases_and_rebound_shells_tessellate_at_two_resolutions() {
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut boss = ForgeColossus::load_embedded(EntityId(400), Vec2::new(0.0, 1.71)).unwrap();
        boss.engage();
        let mut visual = ForgeColossusVisual::default();
        let mut command_counts = Vec::new();
        for phase in 0..=2 {
            if phase == 1 {
                boss.apply_damage(packet(DamageType::Arcane, 120.0))
                    .unwrap();
            } else if phase == 2 {
                for _ in 0..3 {
                    boss.step(&world, &mut combat, target(), true, DT);
                }
                boss.apply_damage(packet(DamageType::Electric, 60.0))
                    .unwrap();
            }
            assert_eq!(boss.phase(), phase);
            for _ in 0..45 {
                boss.step(&world, &mut combat, target(), true, DT);
                visual.step();
            }
            if phase == 1 {
                assert_eq!(boss.shells().len(), 3);
            }
            for viewport in [
                VectorPoint::new(1920.0, 1080.0),
                VectorPoint::new(900.0, 600.0),
            ] {
                let mut scene = scene(viewport);
                visual.draw(&mut scene, &boss);
                let mesh = scene.tessellate().unwrap();
                assert!(!mesh.indices.is_empty());
                assert!(
                    mesh.vertices
                        .iter()
                        .all(|vertex| vertex.position.iter().all(|value| value.is_finite()))
                );
                if viewport.x == 1920.0 {
                    command_counts.push(scene.commands.len());
                }
            }
        }
        command_counts.sort_unstable();
        command_counts.dedup();
        assert_eq!(command_counts.len(), 3, "{command_counts:?}");
        assert!(boss.vulnerable_ticks() > 0);
    }

    #[test]
    fn identical_boss_and_animation_state_produce_identical_geometry() {
        let boss = ForgeColossus::load_embedded(EntityId(400), Vec2::ZERO).unwrap();
        let visual = ForgeColossusVisual::default();
        let mut first = scene(VectorPoint::new(1920.0, 1080.0));
        visual.draw(&mut first, &boss);
        let mut second = scene(VectorPoint::new(1920.0, 1080.0));
        visual.draw(&mut second, &boss);
        assert_eq!(first.commands, second.commands);
    }
}
