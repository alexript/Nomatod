use syringa_p::animation::AnimationEventKind;
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint};

use crate::character_animation::{
    CharacterAnimation, CharacterVisualState, OperatorAnimationProfile,
};
use crate::content::GaitStyle;

#[derive(Debug, Clone)]
pub struct ArdenVisual {
    animation: CharacterAnimation,
    charge: u32,
}

impl ArdenVisual {
    pub fn new() -> Self {
        Self {
            animation: CharacterAnimation::new(OperatorAnimationProfile::for_gait(
                GaitStyle::Precise,
            )),
            charge: 0,
        }
    }

    pub fn update(&mut self, state: CharacterVisualState, charge: u32) {
        self.charge = charge;
        self.animation.update(state);
    }

    pub fn step(&mut self) -> &[AnimationEventKind] {
        self.animation.step()
    }

    pub fn draw(&self, scene: &mut Scene, root: Transform2) {
        self.animation.draw(scene, root);
        let mut rifle = VectorPath::new(VectorPoint::new(0.28, 0.58));
        rifle.line_to(VectorPoint::new(1.35, 0.62));
        scene.draw(
            rifle,
            root,
            Paint::Stroke(Stroke {
                color: Color::rgba(0.839, 0.886, 0.910, 1.0),
                width: 0.055,
            }),
        );
        scene.draw(
            VectorPath::rectangle(VectorPoint::new(0.34, 0.82), VectorPoint::new(0.46, 1.12)),
            root,
            Paint::Stroke(Stroke {
                color: Color::rgba(0.882, 0.725, 0.416, 1.0),
                width: 0.035,
            }),
        );
        if self.charge > 0 {
            let radius = 0.16 + self.charge as f32 / 45.0 * 0.2;
            scene.draw(
                VectorPath::circle(VectorPoint::new(1.35, 0.62), radius),
                root,
                Paint::Stroke(Stroke {
                    color: Color::rgba(1.0, 0.710, 0.278, 1.0),
                    width: 0.025,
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

impl Default for ArdenVisual {
    fn default() -> Self {
        Self::new()
    }
}
