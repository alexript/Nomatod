use syringa_p::animation::AnimationEventKind;
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};
use syringa_p::physics::Vec2;

use crate::character_animation::{
    CharacterAnimation, CharacterVisualState, OperatorAnimationProfile,
};
use crate::content::GaitStyle;

#[derive(Debug, Clone)]
pub struct IvoVisual {
    animation: CharacterAnimation,
}

impl IvoVisual {
    pub fn new() -> Self {
        Self {
            animation: CharacterAnimation::new(OperatorAnimationProfile::for_gait(
                GaitStyle::Mechanical,
            )),
        }
    }

    pub fn update(&mut self, state: CharacterVisualState) {
        self.animation.update(state);
    }

    pub fn step(&mut self) -> &[AnimationEventKind] {
        self.animation.step()
    }

    pub fn draw(&self, scene: &mut Scene, root: Transform2) {
        self.animation.draw(scene, root);
        scene.draw(
            VectorPath::rectangle(VectorPoint::new(-0.38, 0.12), VectorPoint::new(-0.08, 0.9)),
            root,
            Paint::Fill(Fill {
                color: Color::rgba(0.392, 0.710, 1.0, 1.0),
            }),
        );
        for (start, end) in [
            (VectorPoint::new(0.0, 0.9), VectorPoint::new(-0.1, 1.35)),
            (VectorPoint::new(0.3, 0.9), VectorPoint::new(0.42, 1.2)),
        ] {
            let mut antenna = VectorPath::new(start);
            antenna.line_to(end);
            scene.draw(
                antenna,
                root,
                Paint::Stroke(Stroke {
                    color: Color::rgba(0.839, 0.886, 0.910, 1.0),
                    width: 0.025,
                }),
            );
        }
    }

    pub fn draw_drone(scene: &mut Scene, position: Vec2) {
        let mut path = VectorPath::new(VectorPoint::new(position.x, position.y + 0.3));
        path.line_to(VectorPoint::new(position.x - 0.45, position.y))
            .line_to(VectorPoint::new(position.x, position.y - 0.3))
            .line_to(VectorPoint::new(position.x + 0.45, position.y))
            .close();
        scene.draw(
            path,
            Transform2::IDENTITY,
            Paint::Stroke(Stroke {
                color: Color::rgba(0.392, 0.710, 1.0, 1.0),
                width: 0.045,
            }),
        );
    }

    pub fn profile(&self) -> OperatorAnimationProfile {
        self.animation.profile()
    }

    pub fn mesh_is_valid(&self) -> bool {
        let mut scene = Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            syringa_p::graphics::vector::Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(800.0, 600.0),
                world_height: 12.0,
            },
        );
        self.draw(&mut scene, Transform2::IDENTITY);
        scene
            .tessellate()
            .is_ok_and(|mesh| !mesh.indices.is_empty())
    }
}

impl Default for IvoVisual {
    fn default() -> Self {
        Self::new()
    }
}
