use crate::physics::{Aabb, Vec2};

use super::Color;
use super::vector::{Fill, Paint, Scene, Transform2, VectorPath, VectorPoint};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowSettings {
    pub enabled: bool,
    pub light_direction: Vec2,
    pub opacity: f32,
    pub projection: bool,
}

impl Default for ShadowSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            light_direction: Vec2::new(0.4, -1.0),
            opacity: 0.35,
            projection: true,
        }
    }
}

impl ShadowSettings {
    fn sanitized(self) -> Self {
        let mut settings = self;
        settings.opacity = if settings.opacity.is_finite() {
            settings.opacity.clamp(0.0, 0.65)
        } else {
            0.0
        };
        if !settings.light_direction.x.is_finite()
            || !settings.light_direction.y.is_finite()
            || settings.light_direction.y >= -0.05
        {
            settings.light_direction = Vec2::new(0.4, -1.0);
        }
        settings
    }
}

pub fn draw_dynamic_shadow(
    scene: &mut Scene,
    body: Aabb,
    ground_y: f32,
    settings: ShadowSettings,
    intensity: f32,
) {
    let settings = settings.sanitized();
    let intensity = if intensity.is_finite() {
        intensity.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if !settings.enabled || settings.opacity == 0.0 || intensity == 0.0 || !ground_y.is_finite() {
        return;
    }
    let height = (body.min.y - ground_y).max(0.0);
    let fade = 1.0 / (1.0 + height * 0.2);
    let color = Color::rgba(0.015, 0.02, 0.03, settings.opacity * intensity * fade);
    let center_x = (body.min.x + body.max.x) * 0.5;
    let width = (body.max.x - body.min.x).max(0.05);
    let offset = settings.light_direction.x / -settings.light_direction.y * height * 0.25;
    scene.draw(
        VectorPath::circle(VectorPoint::default(), 0.5),
        Transform2 {
            translation: VectorPoint::new(center_x + offset, ground_y + 0.015),
            scale: VectorPoint::new(width * (1.0 + height * 0.08), 0.18 + height * 0.02),
            ..Transform2::IDENTITY
        },
        Paint::Fill(Fill { color }),
    );
    if settings.projection {
        let bottom_left = VectorPoint::new(body.min.x, ground_y + 0.01);
        let bottom_right = VectorPoint::new(body.max.x, ground_y + 0.01);
        let top_left = project(
            VectorPoint::new(body.min.x, body.max.y),
            ground_y + 0.01,
            settings.light_direction,
        );
        let top_right = project(
            VectorPoint::new(body.max.x, body.max.y),
            ground_y + 0.01,
            settings.light_direction,
        );
        let mut projection = VectorPath::new(bottom_left);
        projection
            .line_to(bottom_right)
            .line_to(top_right)
            .line_to(top_left)
            .close();
        scene.draw(
            projection,
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(color.r, color.g, color.b, color.a * 0.45),
            }),
        );
    }
}

fn project(point: VectorPoint, ground_y: f32, direction: Vec2) -> VectorPoint {
    let travel = (ground_y - point.y) / direction.y;
    VectorPoint::new(point.x + direction.x * travel, ground_y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::vector::Camera2;

    fn scene() -> Scene {
        Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(800.0, 600.0),
                world_height: 12.0,
            },
        )
    }

    #[test]
    fn shadows_are_generated_from_current_body_and_light() {
        let body = Aabb::new(Vec2::new(0.0, 2.0), Vec2::new(1.0, 3.5));
        let mut first = scene();
        draw_dynamic_shadow(&mut first, body, 1.0, ShadowSettings::default(), 1.0);
        let mut moved = scene();
        draw_dynamic_shadow(
            &mut moved,
            body.translated(Vec2::new(3.0, 1.0)),
            1.0,
            ShadowSettings {
                light_direction: Vec2::new(-0.8, -1.0),
                ..ShadowSettings::default()
            },
            1.0,
        );
        assert_eq!(first.commands.len(), 2);
        assert_eq!(moved.commands.len(), 2);
        assert_ne!(first.commands[0].transform, moved.commands[0].transform);
        assert_ne!(first.commands[1].path, moved.commands[1].path);
        assert!(first.tessellate().is_ok());
        assert!(moved.tessellate().is_ok());
    }

    #[test]
    fn disabled_and_zero_intensity_shadows_emit_no_geometry() {
        let body = Aabb::new(Vec2::ZERO, Vec2::new(1.0, 2.0));
        let mut scene = scene();
        draw_dynamic_shadow(
            &mut scene,
            body,
            0.0,
            ShadowSettings {
                enabled: false,
                ..ShadowSettings::default()
            },
            1.0,
        );
        draw_dynamic_shadow(&mut scene, body, 0.0, ShadowSettings::default(), 0.0);
        assert!(scene.commands.is_empty());
    }

    #[test]
    fn invalid_light_and_opacity_cannot_create_non_finite_geometry() {
        let mut scene = scene();
        draw_dynamic_shadow(
            &mut scene,
            Aabb::new(Vec2::ZERO, Vec2::new(1.0, 2.0)),
            0.0,
            ShadowSettings {
                light_direction: Vec2::new(f32::NAN, 0.0),
                opacity: 0.5,
                ..ShadowSettings::default()
            },
            1.0,
        );
        assert_eq!(scene.commands.len(), 2);
        let mesh = scene.tessellate().unwrap();
        assert!(
            mesh.vertices
                .iter()
                .all(|vertex| vertex.position.iter().all(|value| value.is_finite()))
        );
    }
}
