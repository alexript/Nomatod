use std::f32::consts::TAU;

use super::Color;
use super::vector::{Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiRect {
    pub min: VectorPoint,
    pub max: VectorPoint,
}

impl UiRect {
    pub const fn new(min: VectorPoint, max: VectorPoint) -> Self {
        Self { min, max }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiIcon {
    Confirm,
    Cancel,
    Warning,
    Friendly,
    GamepadSouth,
    KeyboardEnter,
}

pub fn panel(scene: &mut Scene, rect: UiRect, focused: bool) {
    let chamfer = 0.08;
    let mut path = VectorPath::new(VectorPoint::new(rect.min.x + chamfer, rect.min.y));
    path.line_to(VectorPoint::new(rect.max.x - chamfer, rect.min.y))
        .line_to(VectorPoint::new(rect.max.x, rect.min.y + chamfer))
        .line_to(VectorPoint::new(rect.max.x, rect.max.y - chamfer))
        .line_to(VectorPoint::new(rect.max.x - chamfer, rect.max.y))
        .line_to(VectorPoint::new(rect.min.x + chamfer, rect.max.y))
        .line_to(VectorPoint::new(rect.min.x, rect.max.y - chamfer))
        .line_to(VectorPoint::new(rect.min.x, rect.min.y + chamfer))
        .close();
    scene.draw(
        path,
        Transform2::IDENTITY,
        Paint::Fill(Fill {
            color: Color::rgba(0.043, 0.063, 0.094, 0.92),
        }),
    );
    if focused {
        focus_corners(scene, rect);
        let mut chevron = VectorPath::new(VectorPoint::new(rect.min.x + 0.18, rect.min.y + 0.2));
        chevron
            .line_to(VectorPoint::new(
                rect.min.x + 0.30,
                (rect.min.y + rect.max.y) * 0.5,
            ))
            .line_to(VectorPoint::new(rect.min.x + 0.18, rect.max.y - 0.2));
        stroke(scene, &chevron, cyan(), 0.035);
    }
}

pub fn icon(scene: &mut Scene, icon: UiIcon, center: VectorPoint, size: f32) {
    match icon {
        UiIcon::Confirm | UiIcon::Friendly | UiIcon::GamepadSouth => {
            let circle = VectorPath::circle(center, size * 0.5);
            stroke(scene, &circle, cyan(), size * 0.08);
            if icon == UiIcon::GamepadSouth {
                let dot = VectorPath::circle(center, size * 0.12);
                fill(scene, &dot, cyan());
            }
        }
        UiIcon::Cancel | UiIcon::KeyboardEnter => {
            let mut path = VectorPath::new(VectorPoint::new(
                center.x + size * 0.25,
                center.y - size * 0.3,
            ));
            path.line_to(VectorPoint::new(
                center.x - size * 0.2,
                center.y - size * 0.3,
            ))
            .line_to(VectorPoint::new(
                center.x - size * 0.2,
                center.y + size * 0.3,
            ))
            .line_to(VectorPoint::new(
                center.x + size * 0.25,
                center.y + size * 0.3,
            ));
            stroke(scene, &path, mist(), size * 0.08);
        }
        UiIcon::Warning => {
            let mut path = VectorPath::new(VectorPoint::new(center.x, center.y + size * 0.5));
            path.line_to(VectorPoint::new(
                center.x - size * 0.5,
                center.y - size * 0.4,
            ))
            .line_to(VectorPoint::new(
                center.x + size * 0.5,
                center.y - size * 0.4,
            ))
            .close();
            stroke(scene, &path, amber(), size * 0.08);
        }
    }
}

pub fn health(scene: &mut Scene, rect: UiRect, current: f32, maximum: f32) {
    const SEGMENTS: usize = 10;
    fill(
        scene,
        &VectorPath::rectangle(rect.min, rect.max),
        panel_color(),
    );
    let ratio = if maximum > 0.0 {
        (current / maximum).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let gap = 0.025;
    let width = (rect.max.x - rect.min.x - gap * (SEGMENTS - 1) as f32) / SEGMENTS as f32;
    for index in 0..SEGMENTS {
        let threshold = (index + 1) as f32 / SEGMENTS as f32;
        if ratio + 0.0001 < threshold {
            continue;
        }
        let min_x = rect.min.x + index as f32 * (width + gap);
        let segment = VectorPath::rectangle(
            VectorPoint::new(min_x, rect.min.y),
            VectorPoint::new(min_x + width, rect.max.y),
        );
        fill(scene, &segment, Color::rgba(0.455, 0.878, 0.631, 1.0));
    }
}

pub fn energy(scene: &mut Scene, rect: UiRect, ratio: f32) {
    fill(
        scene,
        &VectorPath::rectangle(rect.min, rect.max),
        panel_color(),
    );
    let ratio = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let filled = VectorPath::rectangle(
        rect.min,
        VectorPoint::new(rect.min.x + (rect.max.x - rect.min.x) * ratio, rect.max.y),
    );
    fill(scene, &filled, cyan());
    for index in 1..10 {
        let x = rect.min.x + (rect.max.x - rect.min.x) * index as f32 / 10.0;
        let mut tick = VectorPath::new(VectorPoint::new(x, rect.min.y));
        tick.line_to(VectorPoint::new(x, rect.max.y));
        stroke(scene, &tick, panel_color(), 0.015);
    }
}

pub fn cooldown(scene: &mut Scene, center: VectorPoint, radius: f32, ratio: f32) {
    let background = VectorPath::circle(center, radius);
    stroke(scene, &background, panel_color(), 0.05);
    let ratio = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if ratio == 0.0 {
        return;
    }
    let segments = ((ratio * 32.0).ceil() as usize).max(1);
    let mut arc = VectorPath::new(VectorPoint::new(center.x, center.y + radius));
    for index in 1..=segments {
        let angle = index as f32 / 32.0 * TAU;
        arc.line_to(VectorPoint::new(
            center.x + angle.sin() * radius,
            center.y + angle.cos() * radius,
        ));
    }
    stroke(scene, &arc, amber(), 0.06);
}

fn focus_corners(scene: &mut Scene, rect: UiRect) {
    let length = 0.22;
    let corners = [
        (rect.min, VectorPoint::new(1.0, 1.0)),
        (
            VectorPoint::new(rect.max.x, rect.min.y),
            VectorPoint::new(-1.0, 1.0),
        ),
        (rect.max, VectorPoint::new(-1.0, -1.0)),
        (
            VectorPoint::new(rect.min.x, rect.max.y),
            VectorPoint::new(1.0, -1.0),
        ),
    ];
    for (corner, direction) in corners {
        let mut path = VectorPath::new(VectorPoint::new(corner.x + direction.x * length, corner.y));
        path.line_to(corner)
            .line_to(VectorPoint::new(corner.x, corner.y + direction.y * length));
        stroke(scene, &path, cyan(), 0.035);
    }
}

fn fill(scene: &mut Scene, path: &VectorPath, color: Color) {
    scene.draw(
        path.clone(),
        Transform2::IDENTITY,
        Paint::Fill(Fill { color }),
    );
}

fn stroke(scene: &mut Scene, path: &VectorPath, color: Color, width: f32) {
    scene.draw(
        path.clone(),
        Transform2::IDENTITY,
        Paint::Stroke(Stroke { color, width }),
    );
}

fn cyan() -> Color {
    Color::rgba(0.333, 0.867, 0.878, 1.0)
}

fn amber() -> Color {
    Color::rgba(1.0, 0.710, 0.278, 1.0)
}

fn mist() -> Color {
    Color::rgba(0.839, 0.886, 0.910, 1.0)
}

fn panel_color() -> Color {
    Color::rgba(0.125, 0.165, 0.208, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::vector::{Camera2, Scene};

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
    fn focused_panel_has_additional_vector_focus_geometry() {
        let rect = UiRect::new(VectorPoint::new(-1.0, -1.0), VectorPoint::new(1.0, 1.0));
        let mut plain = scene();
        let mut focused = scene();
        panel(&mut plain, rect, false);
        panel(&mut focused, rect, true);
        assert!(focused.commands.len() > plain.commands.len());
        assert!(focused.tessellate().is_ok());
    }

    #[test]
    fn health_energy_and_cooldown_are_finite_vector_geometry() {
        let mut scene = scene();
        let rect = UiRect::new(VectorPoint::new(-2.0, 0.0), VectorPoint::new(2.0, 0.4));
        health(&mut scene, rect, 65.0, 100.0);
        energy(&mut scene, rect, 0.7);
        cooldown(&mut scene, VectorPoint::new(0.0, 2.0), 0.5, 0.6);
        assert!(
            scene
                .tessellate()
                .unwrap()
                .vertices
                .iter()
                .all(|vertex| vertex.position.iter().all(|value| value.is_finite()))
        );
    }

    #[test]
    fn all_icons_tessellate_without_images() {
        let mut scene = scene();
        for (index, icon) in [
            UiIcon::Confirm,
            UiIcon::Cancel,
            UiIcon::Warning,
            UiIcon::Friendly,
            UiIcon::GamepadSouth,
            UiIcon::KeyboardEnter,
        ]
        .into_iter()
        .enumerate()
        {
            self::icon(&mut scene, icon, VectorPoint::new(index as f32, 0.0), 0.5);
        }
        assert!(!scene.tessellate().unwrap().indices.is_empty());
    }
}
