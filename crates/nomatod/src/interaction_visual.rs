use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};

use crate::content::InteractiveKind;
use crate::interactions::{InteractiveState, RuntimeInteractiveKind, WorldInteractions};

const CYAN: Color = Color::rgba(0.333, 0.867, 0.878, 1.0);
const AMBER: Color = Color::rgba(1.0, 0.710, 0.278, 1.0);
const DANGER: Color = Color::rgba(1.0, 0.349, 0.392, 1.0);
const ENERGY: Color = Color::rgba(0.455, 0.878, 0.631, 1.0);
const STEEL: Color = Color::rgba(0.325, 0.384, 0.451, 1.0);

pub fn draw_interactions(scene: &mut Scene, interactions: &WorldInteractions) {
    for object in interactions.objects() {
        draw_object(scene, object);
    }
}

fn draw_object(scene: &mut Scene, object: &InteractiveState) {
    if object.collected {
        return;
    }
    let bounds = object.zone.bounds;
    let min = VectorPoint::new(bounds.min.x, bounds.min.y);
    let max = VectorPoint::new(bounds.max.x, bounds.max.y);
    let center = VectorPoint::new((min.x + max.x) * 0.5, (min.y + max.y) * 0.5);
    let color = match &object.kind {
        RuntimeInteractiveKind::Content(InteractiveKind::Trigger { .. }) => AMBER,
        RuntimeInteractiveKind::Content(InteractiveKind::Pickup { .. }) => CYAN,
        RuntimeInteractiveKind::Content(InteractiveKind::Door { .. }) => STEEL,
        RuntimeInteractiveKind::Content(InteractiveKind::Checkpoint { .. }) => ENERGY,
        RuntimeInteractiveKind::Content(InteractiveKind::BossZone { .. }) => DANGER,
        RuntimeInteractiveKind::Extraction => ENERGY,
    };
    stroke(
        scene,
        VectorPath::rectangle(min, max),
        color,
        if object.inside { 0.06 } else { 0.025 },
    );
    match &object.kind {
        RuntimeInteractiveKind::Content(InteractiveKind::Trigger { .. }) => {
            diamond(scene, center, 0.25, AMBER);
        }
        RuntimeInteractiveKind::Content(InteractiveKind::Pickup { .. }) => {
            stroke(scene, VectorPath::circle(center, 0.25), CYAN, 0.05);
        }
        RuntimeInteractiveKind::Content(InteractiveKind::Door { .. }) => {
            if object.open {
                for x in [min.x, max.x - 0.08] {
                    scene.draw(
                        VectorPath::rectangle(
                            VectorPoint::new(x, min.y),
                            VectorPoint::new(x + 0.08, max.y),
                        ),
                        Transform2::IDENTITY,
                        Paint::Fill(Fill { color: STEEL }),
                    );
                }
            } else {
                scene.draw(
                    VectorPath::rectangle(min, max),
                    Transform2::IDENTITY,
                    Paint::Fill(Fill {
                        color: Color::rgba(STEEL.r, STEEL.g, STEEL.b, 0.65),
                    }),
                );
            }
        }
        RuntimeInteractiveKind::Content(InteractiveKind::Checkpoint { .. }) => {
            diamond(scene, center, 0.3, ENERGY);
            stroke(scene, VectorPath::circle(center, 0.42), ENERGY, 0.025);
        }
        RuntimeInteractiveKind::Content(InteractiveKind::BossZone { .. }) => {
            let mut triangle = VectorPath::new(VectorPoint::new(center.x, center.y + 0.35));
            triangle
                .line_to(VectorPoint::new(center.x - 0.35, center.y - 0.3))
                .line_to(VectorPoint::new(center.x + 0.35, center.y - 0.3))
                .close();
            stroke(scene, triangle, DANGER, 0.05);
        }
        RuntimeInteractiveKind::Extraction => {
            let mut arc = VectorPath::new(VectorPoint::new(center.x - 0.4, center.y));
            arc.quadratic_to(
                VectorPoint::new(center.x, center.y + 0.65),
                VectorPoint::new(center.x + 0.4, center.y),
            );
            stroke(scene, arc, ENERGY, 0.06);
        }
    }
}

fn diamond(scene: &mut Scene, center: VectorPoint, radius: f32, color: Color) {
    let mut path = VectorPath::new(VectorPoint::new(center.x, center.y + radius));
    path.line_to(VectorPoint::new(center.x - radius, center.y))
        .line_to(VectorPoint::new(center.x, center.y - radius))
        .line_to(VectorPoint::new(center.x + radius, center.y))
        .close();
    stroke(scene, path, color, 0.045);
}

fn stroke(scene: &mut Scene, path: VectorPath, color: Color, width: f32) {
    scene.draw(
        path,
        Transform2::IDENTITY,
        Paint::Stroke(Stroke { color, width }),
    );
}
