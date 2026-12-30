use syringa_p::animation::AnimationEventKind;
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Fill, Paint, Scene, Transform2, VectorPath, VectorPoint};

use crate::character_animation::{
    CharacterAnimation, CharacterVisualState, OperatorAnimationProfile,
};
use crate::content::GaitStyle;

#[derive(Debug, Clone)]
pub struct JaeVisual {
    animation: CharacterAnimation,
    guarding: bool,
}

impl JaeVisual {
    pub fn new() -> Self {
        Self {
            animation: CharacterAnimation::new(OperatorAnimationProfile::for_gait(
                GaitStyle::Aggressive,
            )),
            guarding: false,
        }
    }

    pub fn update(&mut self, state: CharacterVisualState, guarding: bool) {
        self.guarding = guarding;
        self.animation.update(state);
    }

    pub fn step(&mut self) -> &[AnimationEventKind] {
        self.animation.step()
    }

    pub fn draw(&self, scene: &mut Scene, root: Transform2) {
        self.animation.draw(scene, root);
        for (x, y) in [(0.65, 0.35), (0.75, 0.75)] {
            scene.draw(
                VectorPath::circle(VectorPoint::new(x, y), 0.22),
                root,
                Paint::Fill(Fill {
                    color: Color::rgba(1.0, 0.349, 0.392, 1.0),
                }),
            );
        }
        if self.guarding {
            let mut guard = VectorPath::new(VectorPoint::new(0.9, 0.1));
            guard.quadratic_to(VectorPoint::new(1.25, 0.55), VectorPoint::new(0.9, 1.0));
            scene.draw(
                guard,
                root,
                Paint::Stroke(syringa_p::graphics::vector::Stroke {
                    color: Color::rgba(0.333, 0.867, 0.878, 1.0),
                    width: 0.045,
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

impl Default for JaeVisual {
    fn default() -> Self {
        Self::new()
    }
}
