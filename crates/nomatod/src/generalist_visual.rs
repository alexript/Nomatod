use syringa_p::animation::AnimationEventKind;
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Fill, Paint, Scene, Transform2, VectorPath, VectorPoint};

use crate::character_animation::{
    CharacterAnimation, CharacterVisualState, OperatorAnimationProfile,
};
use crate::content::GaitStyle;

#[derive(Debug, Clone)]
pub struct RinVisual {
    animation: CharacterAnimation,
}

impl RinVisual {
    pub fn new() -> Self {
        Self {
            animation: CharacterAnimation::new(OperatorAnimationProfile::for_gait(
                GaitStyle::Balanced,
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
        for (min, max) in [
            (VectorPoint::new(-0.22, 0.25), VectorPoint::new(0.02, 0.5)),
            (VectorPoint::new(0.48, 0.25), VectorPoint::new(0.72, 0.5)),
            (VectorPoint::new(-0.22, 0.65), VectorPoint::new(0.02, 0.9)),
            (VectorPoint::new(0.48, 0.65), VectorPoint::new(0.72, 0.9)),
        ] {
            scene.draw(
                VectorPath::rectangle(min, max),
                root,
                Paint::Fill(Fill {
                    color: Color::rgba(0.455, 0.878, 0.631, 1.0),
                }),
            );
        }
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

impl Default for RinVisual {
    fn default() -> Self {
        Self::new()
    }
}
