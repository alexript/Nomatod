use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};

use crate::boss_relay_warden::OptionalBoss;
use crate::enemy_ai::AiState;

const GRAPHITE: Color = Color::rgba(0.125, 0.165, 0.208, 1.0);
const STEEL: Color = Color::rgba(0.325, 0.384, 0.451, 1.0);
const MIST: Color = Color::rgba(0.839, 0.886, 0.910, 1.0);
const WARNING: Color = Color::rgba(1.0, 0.710, 0.278, 1.0);
const DANGER: Color = Color::rgba(1.0, 0.349, 0.392, 1.0);

#[derive(Debug, Clone, Default)]
pub struct RelayWardenVisual {
    ticks: u64,
}

impl RelayWardenVisual {
    pub fn step(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
    }

    pub fn draw(&self, scene: &mut Scene, boss: &OptionalBoss) {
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
            root.rotation = 0.25;
        }
        draw_crown(scene, boss, root, self.ticks as f32);
        match boss.phase() {
            0 => draw_dash(scene, boss, root),
            1 => draw_radial(scene, center),
            2 => draw_quick_burst(scene, center),
            _ => {}
        }
        if state == AiState::Telegraph {
            stroke(
                scene,
                VectorPath::circle(center, 1.05),
                Transform2::IDENTITY,
                WARNING,
                0.04,
            );
        }
        if boss.vulnerable_ticks() > 0 {
            draw_vulnerability(scene, center, boss.vulnerable_ticks());
        }
    }
}

fn draw_crown(scene: &mut Scene, boss: &OptionalBoss, root: Transform2, phase: f32) {
    let state = boss.actor().ai().state();
    let mut body = VectorPath::new(VectorPoint::new(-0.72, -0.52));
    body.line_to(VectorPoint::new(0.72, -0.52))
        .line_to(VectorPoint::new(0.55, 0.28))
        .line_to(VectorPoint::new(0.0, 0.68))
        .line_to(VectorPoint::new(-0.55, 0.28))
        .close();
    fill(scene, body.clone(), root, GRAPHITE);
    stroke(scene, body, root, accent(state), 0.065);
    for side in [-1.0, 1.0] {
        let mut pylon = VectorPath::new(VectorPoint::new(side * 0.5, -0.35));
        pylon
            .line_to(VectorPoint::new(side * 0.72, 0.05))
            .line_to(VectorPoint::new(side * 0.5, 0.35));
        stroke(scene, pylon, root, MIST, 0.045);
    }
    let pulse = 0.12 + (phase * 0.15).sin() * 0.025;
    fill(
        scene,
        VectorPath::circle(VectorPoint::new(0.0, 0.05), pulse),
        root,
        accent(state),
    );
}

fn draw_dash(scene: &mut Scene, boss: &OptionalBoss, root: Transform2) {
    if boss.dash_ticks_remaining() == 0 {
        return;
    }
    for offset in [-0.4, -0.8, -1.2] {
        let ghost = Transform2 {
            translation: VectorPoint::new(offset, 0.0),
            ..root
        };
        let mut bolt = VectorPath::new(VectorPoint::new(-0.3, -0.25));
        bolt.line_to(VectorPoint::new(0.4, 0.0))
            .line_to(VectorPoint::new(-0.3, 0.25));
        stroke(scene, bolt, ghost, WARNING, 0.045);
    }
}

fn draw_radial(scene: &mut Scene, center: VectorPoint) {
    for offset in [(-1.5, 0.0), (1.5, 0.0), (0.0, -1.5), (0.0, 1.5)] {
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

fn draw_quick_burst(scene: &mut Scene, center: VectorPoint) {
    for offset in [-2.0, 0.0, 2.0] {
        stroke(
            scene,
            VectorPath::circle(VectorPoint::new(center.x + offset, center.y), 1.1),
            Transform2::IDENTITY,
            DANGER,
            0.035,
        );
    }
}

fn draw_vulnerability(scene: &mut Scene, center: VectorPoint, remaining: u16) {
    for index in 0..6 {
        let angle = index as f32 * std::f32::consts::TAU / 6.0 + remaining as f32 * 0.02;
        let mut segment = VectorPath::new(VectorPoint::new(
            center.x + angle.cos() * 1.1,
            center.y + angle.sin() * 1.1,
        ));
        segment.line_to(VectorPoint::new(
            center.x + angle.cos() * 1.35,
            center.y + angle.sin() * 1.35,
        ));
        stroke(scene, segment, Transform2::IDENTITY, WARNING, 0.045);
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
    use syringa_p::graphics::vector::Camera2;
    use syringa_p::physics::{Aabb, Vec2};
    use syringa_p::platform::PlatformWorld;

    use crate::combat::{
        CombatTarget, CombatWorld, DamagePacket, DamageSource, DamageTarget, EntityId, Team,
    };
    use crate::content::DamageType;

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

    fn target() -> CombatTarget {
        CombatTarget {
            damage: DamageTarget::new(EntityId(1), Team::Player),
            body: Aabb::new(Vec2::new(1.5, 1.0), Vec2::new(2.5, 3.0)),
        }
    }

    fn packet(amount: f32) -> DamagePacket {
        DamagePacket::new(
            DamageSource {
                entity: EntityId(1),
                team: Team::Player,
            },
            DamageType::Kinetic,
            amount,
        )
    }

    #[test]
    fn all_phases_tessellate_at_two_resolutions() {
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut boss = OptionalBoss::load_embedded(EntityId(60), Vec2::new(0.0, 1.61)).unwrap();
        boss.engage();
        let mut visual = RelayWardenVisual::default();
        for (phase, damage) in [(0, 0.0), (1, 80.0), (2, 60.0)] {
            if damage > 0.0 {
                boss.apply_damage(packet(damage)).unwrap();
            }
            assert_eq!(boss.phase(), phase);
            for _ in 0..40 {
                boss.step(&world, &mut combat, target(), true, DT);
                visual.step();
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
                        .all(|vertex| { vertex.position.iter().all(|value| value.is_finite()) })
                );
            }
        }
        assert!(boss.vulnerable_ticks() > 0);
    }

    #[test]
    fn phases_have_different_geometry_and_repeatable_vulnerability() {
        let mut boss = OptionalBoss::load_embedded(EntityId(61), Vec2::ZERO).unwrap();
        boss.engage();
        let visual = RelayWardenVisual::default();
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut counts = Vec::new();
        for damage in [0.0, 80.0, 60.0] {
            if damage > 0.0 {
                boss.apply_damage(packet(damage)).unwrap();
            }
            for _ in 0..40 {
                boss.step(&world, &mut combat, target(), true, DT);
            }
            let mut scene = scene(VectorPoint::new(1920.0, 1080.0));
            visual.draw(&mut scene, &boss);
            counts.push(scene.commands.len());
        }
        counts.sort_unstable();
        counts.dedup();
        assert_eq!(counts.len(), 3, "{counts:?}");

        for _ in 0..40 {
            boss.step(&world, &mut combat, target(), true, DT);
        }
        let mut first = scene(VectorPoint::new(1920.0, 1080.0));
        visual.draw(&mut first, &boss);
        let mut second = scene(VectorPoint::new(1920.0, 1080.0));
        visual.draw(&mut second, &boss);
        assert_eq!(first.commands, second.commands);
    }
}
