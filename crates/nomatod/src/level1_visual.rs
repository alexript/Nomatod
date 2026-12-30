use std::error::Error;
use std::fmt;

use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};

use crate::content::{InteractiveKind, Level, SurfaceMaterial, VectorAppearance, VectorShape};
use crate::interaction_visual::draw_interactions;
use crate::interactions::WorldInteractions;
use crate::level_runtime::CompiledLevel;

const BACKGROUND: Color = Color::rgba(0.043, 0.063, 0.094, 1.0);
const GRAPHITE: Color = Color::rgba(0.125, 0.165, 0.208, 1.0);
const STEEL: Color = Color::rgba(0.325, 0.384, 0.451, 1.0);
const MIST: Color = Color::rgba(0.839, 0.886, 0.910, 1.0);
const CYAN: Color = Color::rgba(0.333, 0.867, 0.878, 1.0);
const DANGER: Color = Color::rgba(1.0, 0.349, 0.392, 1.0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level1RouteError(pub String);

impl fmt::Display for Level1RouteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for Level1RouteError {}

pub fn validate_level1_route(level: &Level) -> Result<(), Level1RouteError> {
    if level.order != 1 {
        return Err(Level1RouteError(format!(
            "{} is not the tutorial first level",
            level.id.0
        )));
    }
    if level.extraction.bounds.min.x <= level.player_spawn.x {
        return Err(Level1RouteError(
            "level 1 extraction must follow the entrance".to_owned(),
        ));
    }
    if !level.geometry.iter().any(|polygon| {
        polygon.material == SurfaceMaterial::Solid
            && polygon.points.iter().all(|point| point.x < 6.0)
    }) {
        return Err(Level1RouteError(
            "level 1 needs solid geometry in the safe entrance zone".to_owned(),
        ));
    }
    if !level
        .geometry
        .iter()
        .any(|polygon| polygon.material == SurfaceMaterial::OneWay)
    {
        return Err(Level1RouteError(
            "level 1 needs a one-way platform tutorial".to_owned(),
        ));
    }
    if level
        .interactives
        .iter()
        .any(|interactive| matches!(interactive.kind, InteractiveKind::BossZone { .. }))
    {
        return Err(Level1RouteError(
            "level 1 must not contain a boss gate".to_owned(),
        ));
    }
    if level.spawns.iter().any(|spawn| {
        (spawn.position.x - level.player_spawn.x).abs() < 4.0
            && (spawn.position.y - level.player_spawn.y).abs() < 3.0
    }) {
        return Err(Level1RouteError(
            "level 1 has an enemy inside the safe entrance zone".to_owned(),
        ));
    }
    let compiled =
        CompiledLevel::compile(level).map_err(|error| Level1RouteError(error.to_string()))?;
    if compiled
        .platform
        .support(compiled.player_spawn, true)
        .is_none()
    {
        return Err(Level1RouteError(
            "level 1 player entrance has no supporting platform".to_owned(),
        ));
    }
    Ok(())
}

pub fn draw_level1_environment(scene: &mut Scene, level: &Level, interactions: &WorldInteractions) {
    scene.commands.clear();
    scene.clear = BACKGROUND;
    scene.camera.center = VectorPoint::new(
        (level.bounds.min.x + level.bounds.max.x) * 0.5,
        (level.bounds.min.y + level.bounds.max.y) * 0.5,
    );
    for layer in &level.visual_layers {
        draw_appearance(scene, &layer.appearance);
    }
    draw_relay_grid(scene, level);
    for polygon in &level.geometry {
        let Some(first) = polygon.points.first() else {
            continue;
        };
        let mut path = VectorPath::new(point(first.x, first.y));
        for vertex in polygon.points.iter().skip(1) {
            path.line_to(point(vertex.x, vertex.y));
        }
        path.close();
        match polygon.material {
            SurfaceMaterial::Solid => {
                scene.draw(
                    path.clone(),
                    Transform2::IDENTITY,
                    Paint::Fill(Fill { color: GRAPHITE }),
                );
                stroke(scene, path, STEEL, 0.035);
            }
            SurfaceMaterial::OneWay => stroke(scene, path, CYAN, 0.055),
            SurfaceMaterial::Hazard => stroke(scene, path, DANGER, 0.06),
        }
    }
    draw_interactions(scene, interactions);
}

fn draw_relay_grid(scene: &mut Scene, level: &Level) {
    let min_x = level.bounds.min.x;
    let max_x = level.bounds.max.x;
    let min_y = level.bounds.min.y;
    let max_y = level.bounds.max.y;
    for index in 0..6 {
        let x = min_x + (max_x - min_x) * index as f32 / 5.0;
        let mut rail = VectorPath::new(point(x, min_y + 1.2));
        rail.line_to(point(x, max_y - 0.8));
        stroke(
            scene,
            rail,
            Color::rgba(STEEL.r, STEEL.g, STEEL.b, 0.32),
            0.025,
        );
        for y in [min_y + 2.2, max_y - 1.6] {
            stroke(scene, VectorPath::circle(point(x, y), 0.12), STEEL, 0.025);
        }
    }
    for y in [min_y + 1.2, max_y - 0.8] {
        let mut bus = VectorPath::new(point(min_x, y));
        bus.line_to(point(max_x, y));
        stroke(scene, bus, Color::rgba(CYAN.r, CYAN.g, CYAN.b, 0.25), 0.03);
    }
    let entrance = point(level.player_spawn.x + 0.4, level.player_spawn.y + 1.0);
    stroke(scene, VectorPath::circle(entrance, 0.55), MIST, 0.035);
    let mut marker = VectorPath::new(VectorPoint::new(entrance.x - 0.2, entrance.y));
    marker.line_to(VectorPoint::new(entrance.x + 0.2, entrance.y));
    stroke(scene, marker, MIST, 0.035);
}

fn draw_appearance(scene: &mut Scene, appearance: &VectorAppearance) {
    for shape in &appearance.shapes {
        let (mut path, closed) = match shape {
            VectorShape::Circle { center, radius, .. } => (
                VectorPath::circle(point(center.x, center.y), *radius),
                false,
            ),
            VectorShape::Rectangle {
                center,
                half_extents,
                ..
            } => (
                VectorPath::rectangle(
                    point(center.x - half_extents.x, center.y - half_extents.y),
                    point(center.x + half_extents.x, center.y + half_extents.y),
                ),
                false,
            ),
            VectorShape::Polygon { points, .. } | VectorShape::Polyline { points, .. } => {
                let Some(first) = points.first() else {
                    continue;
                };
                let mut path = VectorPath::new(point(first.x, first.y));
                for vertex in points.iter().skip(1) {
                    path.line_to(point(vertex.x, vertex.y));
                }
                (path, matches!(shape, VectorShape::Polygon { .. }))
            }
        };
        if closed {
            path.close();
        }
        let style = match shape {
            VectorShape::Circle { style, .. }
            | VectorShape::Rectangle { style, .. }
            | VectorShape::Polygon { style, .. }
            | VectorShape::Polyline { style, .. } => style,
        };
        if let Some(color) = style.fill {
            scene.draw(
                path.clone(),
                Transform2::IDENTITY,
                Paint::Fill(Fill { color: rgba(color) }),
            );
        }
        if let Some(color) = style.stroke {
            stroke(scene, path, rgba(color), style.stroke_width);
        }
    }
}

fn point(x: f32, y: f32) -> VectorPoint {
    VectorPoint::new(x, y)
}

fn rgba(rgba: [f32; 4]) -> Color {
    Color::rgba(rgba[0], rgba[1], rgba[2], rgba[3])
}

fn stroke(scene: &mut Scene, path: VectorPath, color: Color, width: f32) {
    scene.draw(
        path,
        Transform2::IDENTITY,
        Paint::Stroke(Stroke { color, width }),
    );
}

#[cfg(test)]
mod tests {
    use syringa_p::graphics::vector::Camera2;

    use crate::content::{Id, InteractiveObject, TriggerZone};

    use super::*;

    fn level() -> Level {
        serde_json::from_str(include_str!("../content/vertical_slice.json")).unwrap()
    }

    fn scene() -> Scene {
        Scene::new(
            BACKGROUND,
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(1920.0, 1080.0),
                world_height: 12.0,
            },
        )
    }

    #[test]
    fn embedded_route_has_safe_support_tutorial_geometry_and_no_boss_gate() {
        let level = level();
        validate_level1_route(&level).unwrap();
        let mut boss = level.clone();
        boss.interactives.push(InteractiveObject {
            id: Id("boss.gate".to_owned()),
            zone: TriggerZone {
                bounds: boss.extraction.bounds,
            },
            kind: InteractiveKind::BossZone {
                boss_id: Id("boss.test".to_owned()),
            },
        });
        assert!(
            validate_level1_route(&boss)
                .unwrap_err()
                .0
                .contains("boss gate")
        );
        let mut no_one_way = level;
        no_one_way
            .geometry
            .retain(|polygon| polygon.material != SurfaceMaterial::OneWay);
        assert!(validate_level1_route(&no_one_way).is_err());
    }

    #[test]
    fn data_driven_environment_tessellates_at_two_resolutions() {
        let level = level();
        let compiled = CompiledLevel::compile(&level).unwrap();
        for viewport in [
            VectorPoint::new(1920.0, 1080.0),
            VectorPoint::new(900.0, 600.0),
        ] {
            let mut scene = scene();
            scene.camera.viewport = viewport;
            draw_level1_environment(&mut scene, &level, &compiled.interactions);
            let mesh = scene.tessellate().unwrap();
            assert!(!mesh.indices.is_empty());
            assert!(
                mesh.vertices
                    .iter()
                    .all(|vertex| { vertex.position.iter().all(|value| value.is_finite()) })
            );
            assert!(scene.commands.len() > level.geometry.len() + level.visual_layers.len());
        }
    }
}
