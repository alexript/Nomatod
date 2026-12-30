use syringa_p::animation::AnimationEventKind;
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};

use crate::character_animation::{
    CharacterAnimation, CharacterVisualState, OperatorAnimationProfile,
};
use crate::content::GaitStyle;

#[derive(Debug, Clone)]
pub struct TessaVisual {
    animation: CharacterAnimation,
}

impl TessaVisual {
    pub fn new() -> Self {
        Self {
            animation: CharacterAnimation::new(OperatorAnimationProfile::for_gait(
                GaitStyle::Heavy,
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
        for y in [0.25, 0.65] {
            scene.draw(
                VectorPath::circle(VectorPoint::new(-0.28, y), 0.18),
                root,
                Paint::Fill(Fill {
                    color: Color::rgba(1.0, 0.478, 0.271, 1.0),
                }),
            );
        }
        let mut barrel = VectorPath::new(VectorPoint::new(0.45, 0.45));
        barrel.line_to(VectorPoint::new(1.0, 0.68));
        scene.draw(
            barrel,
            root,
            Paint::Stroke(Stroke {
                color: Color::rgba(0.839, 0.886, 0.910, 1.0),
                width: 0.12,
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

impl Default for TessaVisual {
    fn default() -> Self {
        Self::new()
    }
}
