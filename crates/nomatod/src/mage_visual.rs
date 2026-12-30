use syringa_p::animation::AnimationEventKind;
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint};

use crate::character_animation::{
    CharacterAnimation, CharacterVisualState, OperatorAnimationProfile,
};
use crate::content::GaitStyle;

#[derive(Debug, Clone)]
pub struct MiraVisual {
    animation: CharacterAnimation,
}

impl MiraVisual {
    pub fn new() -> Self {
        Self {
            animation: CharacterAnimation::new(OperatorAnimationProfile::for_gait(
                GaitStyle::Graceful,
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
        let mut ring = VectorPath::new(VectorPoint::new(0.65, 0.65));
        for index in 1..=8 {
            let angle = index as f32 / 8.0 * std::f32::consts::PI * 1.55;
            ring.line_to(VectorPoint::new(
                0.1 + 0.65 * angle.cos(),
                0.65 + 0.65 * angle.sin(),
            ));
        }
        scene.draw(
            ring,
            root,
            Paint::Stroke(Stroke {
                color: Color::rgba(0.698, 0.553, 1.0, 1.0),
                width: 0.045,
            }),
        );
        let mut staff = VectorPath::new(VectorPoint::new(0.6, 0.25));
        staff.line_to(VectorPoint::new(0.95, 1.05));
        scene.draw(
            staff,
            root,
            Paint::Stroke(Stroke {
                color: Color::rgba(0.839, 0.886, 0.910, 1.0),
                width: 0.05,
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

impl Default for MiraVisual {
    fn default() -> Self {
        Self::new()
    }
}
