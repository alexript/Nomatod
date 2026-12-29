use syringa_p::animation::{
    AnimationClip, AnimationEvent, AnimationEventKind, Animator, KeyPose, Rig,
};
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Scene, Transform2, VectorPath, VectorPoint};

use crate::content::GaitStyle;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OperatorAnimationProfile {
    pub gait: GaitStyle,
    pub idle_ticks: u32,
    pub run_ticks: u32,
    pub amplitude: f32,
    pub posture_lean: f32,
    pub recoil: f32,
    pub secondary_delay_ticks: u8,
}

impl OperatorAnimationProfile {
    pub fn for_gait(gait: GaitStyle) -> Self {
        let values = match gait {
            GaitStyle::Precise => (120, 24, 0.025, 0.0, 0.12, 0),
            GaitStyle::Graceful => (140, 28, 0.08, 0.03, 0.05, 3),
            GaitStyle::Heavy => (110, 22, 0.12, -0.02, 0.22, 2),
            GaitStyle::Aggressive => (90, 18, 0.07, 0.12, 0.08, 0),
            GaitStyle::Mechanical => (130, 26, 0.04, 0.0, 0.10, 2),
            GaitStyle::Balanced => (120, 24, 0.05, 0.03, 0.10, 1),
        };
        Self {
            gait,
            idle_ticks: values.0,
            run_ticks: values.1,
            amplitude: values.2,
            posture_lean: values.3,
            recoil: values.4,
            secondary_delay_ticks: values.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharacterAnimationState {
    Idle,
    Run,
    Jump,
    Attack,
    Hit,
    Landing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CharacterVisualState {
    pub speed: f32,
    pub grounded: bool,
    pub attacking: bool,
    pub hit: bool,
}

impl Default for CharacterVisualState {
    fn default() -> Self {
        Self {
            speed: 0.0,
            grounded: true,
            attacking: false,
            hit: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CharacterAnimation {
    profile: OperatorAnimationProfile,
    rig: Rig,
    animator: Animator,
    state: CharacterAnimationState,
    state_ticks: u32,
}

impl CharacterAnimation {
    pub fn new(profile: OperatorAnimationProfile) -> Self {
        let rig = build_rig(profile);
        let idle = make_clip(CharacterAnimationState::Idle, &rig, profile);
        Self {
            profile,
            rig,
            animator: Animator::new(idle),
            state: CharacterAnimationState::Idle,
            state_ticks: 0,
        }
    }

    pub fn update(&mut self, visual: CharacterVisualState) {
        if self.state == CharacterAnimationState::Landing && self.state_ticks < 4 {
            return;
        }
        let desired = if visual.hit {
            CharacterAnimationState::Hit
        } else if visual.attacking {
            CharacterAnimationState::Attack
        } else if !visual.grounded {
            CharacterAnimationState::Jump
        } else if self.state == CharacterAnimationState::Jump {
            CharacterAnimationState::Landing
        } else if visual.speed.abs() > 0.1 {
            CharacterAnimationState::Run
        } else {
            CharacterAnimationState::Idle
        };
        if desired != self.state {
            self.state = desired;
            self.state_ticks = 0;
            self.animator
                .play(make_clip(desired, &self.rig, self.profile), 3);
        }
    }

    pub fn step(&mut self) -> &[AnimationEventKind] {
        self.state_ticks += 1;
        self.animator.step()
    }

    pub fn draw(&self, scene: &mut Scene, root: Transform2) {
        self.rig.draw(scene, &self.animator.pose(&self.rig), root);
    }

    pub fn state(&self) -> CharacterAnimationState {
        self.state
    }

    pub fn profile(&self) -> OperatorAnimationProfile {
        self.profile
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

fn build_rig(profile: OperatorAnimationProfile) -> Rig {
    let mut rig = Rig::new();
    let torso = match profile.gait {
        GaitStyle::Precise => {
            VectorPath::rectangle(VectorPoint::new(0.0, 0.0), VectorPoint::new(0.45, 1.0))
        }
        GaitStyle::Graceful => {
            let mut path = VectorPath::new(VectorPoint::new(0.1, 0.0));
            path.line_to(VectorPoint::new(0.6, 0.1))
                .line_to(VectorPoint::new(0.4, 1.0))
                .line_to(VectorPoint::new(0.0, 0.8))
                .close();
            path
        }
        GaitStyle::Heavy => {
            VectorPath::rectangle(VectorPoint::new(-0.15, 0.0), VectorPoint::new(0.75, 0.9))
        }
        GaitStyle::Aggressive => {
            let mut path = VectorPath::new(VectorPoint::new(0.0, 0.0));
            path.line_to(VectorPoint::new(0.6, 0.1))
                .line_to(VectorPoint::new(0.8, 0.8))
                .line_to(VectorPoint::new(0.2, 1.0))
                .close();
            path
        }
        GaitStyle::Mechanical => {
            VectorPath::rectangle(VectorPoint::new(-0.1, 0.0), VectorPoint::new(0.6, 1.0))
        }
        GaitStyle::Balanced => {
            VectorPath::rectangle(VectorPoint::new(0.0, 0.0), VectorPoint::new(0.6, 1.0))
        }
    };
    let accent = match profile.gait {
        GaitStyle::Precise => Color::rgba(0.882, 0.725, 0.416, 1.0),
        GaitStyle::Graceful => Color::rgba(0.698, 0.553, 1.0, 1.0),
        GaitStyle::Heavy => Color::rgba(1.0, 0.478, 0.271, 1.0),
        GaitStyle::Aggressive => Color::rgba(1.0, 0.349, 0.392, 1.0),
        GaitStyle::Mechanical => Color::rgba(0.392, 0.710, 1.0, 1.0),
        GaitStyle::Balanced => Color::rgba(0.455, 0.878, 0.631, 1.0),
    };
    let root = rig
        .add_bone(
            None,
            torso,
            accent,
            Transform2 {
                rotation: profile.posture_lean,
                ..Transform2::IDENTITY
            },
        )
        .expect("root has no parent");
    rig.add_bone(
        Some(root),
        VectorPath::circle(VectorPoint::new(0.25, 1.15), 0.2),
        Color::rgba(0.84, 0.89, 0.91, 1.0),
        Transform2::IDENTITY,
    )
    .expect("root exists");
    rig.add_bone(
        Some(root),
        VectorPath::rectangle(VectorPoint::new(0.5, 0.45), VectorPoint::new(1.2, 0.58)),
        accent,
        Transform2::IDENTITY,
    )
    .expect("root exists");
    let secondary = match profile.gait {
        GaitStyle::Graceful => VectorPath::circle(VectorPoint::new(0.1, 0.65), 0.65),
        GaitStyle::Heavy | GaitStyle::Mechanical => {
            VectorPath::rectangle(VectorPoint::new(-0.4, 0.2), VectorPoint::new(-0.1, 0.9))
        }
        _ => VectorPath::circle(VectorPoint::new(0.25, 0.7), 0.12),
    };
    rig.add_bone(Some(root), secondary, accent, Transform2::IDENTITY)
        .expect("root exists");
    rig
}

fn make_clip(
    state: CharacterAnimationState,
    rig: &Rig,
    profile: OperatorAnimationProfile,
) -> AnimationClip {
    let base = rig.base_pose();
    let at = |tick: u32, y: f32, rotation: f32| {
        let mut transforms = base.clone();
        transforms[0].translation.y += y;
        transforms[0].rotation += rotation;
        if transforms.len() > 2 {
            transforms[2].rotation -= rotation * 2.0;
        }
        KeyPose { tick, transforms }
    };
    match state {
        CharacterAnimationState::Idle => AnimationClip::new(
            profile.idle_ticks,
            true,
            vec![
                at(0, 0.0, 0.0),
                at(profile.idle_ticks / 2, profile.amplitude * 0.25, 0.0),
                at(profile.idle_ticks, 0.0, 0.0),
            ],
            Vec::new(),
        ),
        CharacterAnimationState::Run => AnimationClip::new(
            profile.run_ticks,
            true,
            vec![
                at(0, 0.0, profile.amplitude),
                at(
                    profile.run_ticks / 2,
                    profile.amplitude * 0.5,
                    -profile.amplitude,
                ),
                at(profile.run_ticks, 0.0, profile.amplitude),
            ],
            Vec::new(),
        ),
        CharacterAnimationState::Jump => AnimationClip::new(
            12,
            false,
            vec![at(0, 0.0, -0.1), at(4, 0.2, 0.1), at(12, 0.1, 0.0)],
            vec![AnimationEvent {
                tick: 0,
                kind: AnimationEventKind::Takeoff,
            }],
        ),
        CharacterAnimationState::Attack => AnimationClip::new(
            10,
            false,
            vec![
                at(0, 0.0, 0.0),
                at(3, 0.0, profile.recoil),
                at(10, 0.0, 0.0),
            ],
            vec![AnimationEvent {
                tick: 1,
                kind: AnimationEventKind::Attack,
            }],
        ),
        CharacterAnimationState::Hit => AnimationClip::new(
            8,
            false,
            vec![at(0, 0.0, -0.15), at(8, 0.0, 0.0)],
            vec![AnimationEvent {
                tick: 0,
                kind: AnimationEventKind::Hit,
            }],
        ),
        CharacterAnimationState::Landing => AnimationClip::new(
            4,
            false,
            vec![at(0, -0.08, 0.0), at(4, 0.0, 0.0)],
            vec![AnimationEvent {
                tick: 0,
                kind: AnimationEventKind::Land,
            }],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAITS: [GaitStyle; 6] = [
        GaitStyle::Precise,
        GaitStyle::Graceful,
        GaitStyle::Heavy,
        GaitStyle::Aggressive,
        GaitStyle::Mechanical,
        GaitStyle::Balanced,
    ];

    #[test]
    fn six_profiles_have_distinct_parameters_and_valid_vector_rigs() {
        let mut signatures = Vec::new();
        for gait in GAITS {
            let animation = CharacterAnimation::new(OperatorAnimationProfile::for_gait(gait));
            let profile = animation.profile();
            signatures.push((
                profile.idle_ticks,
                profile.run_ticks,
                profile.recoil.to_bits(),
            ));
            assert!(animation.mesh_is_valid());
        }
        signatures.sort();
        signatures.dedup();
        assert_eq!(signatures.len(), 6);
    }

    #[test]
    fn game_state_drives_jump_attack_hit_and_landing_events() {
        let mut animation =
            CharacterAnimation::new(OperatorAnimationProfile::for_gait(GaitStyle::Aggressive));
        animation.update(CharacterVisualState {
            grounded: false,
            ..CharacterVisualState::default()
        });
        assert_eq!(animation.step(), [AnimationEventKind::Takeoff]);
        animation.update(CharacterVisualState {
            attacking: true,
            ..CharacterVisualState::default()
        });
        animation.step();
        assert_eq!(animation.step(), [AnimationEventKind::Attack]);
        animation.update(CharacterVisualState {
            hit: true,
            ..CharacterVisualState::default()
        });
        assert_eq!(animation.step(), [AnimationEventKind::Hit]);
        animation.update(CharacterVisualState {
            grounded: false,
            ..CharacterVisualState::default()
        });
        animation.update(CharacterVisualState::default());
        assert_eq!(animation.state(), CharacterAnimationState::Landing);
        assert_eq!(animation.step(), [AnimationEventKind::Land]);
    }

    #[test]
    fn identical_state_sequences_are_deterministic() {
        let mut first =
            CharacterAnimation::new(OperatorAnimationProfile::for_gait(GaitStyle::Graceful));
        let mut second = first.clone();
        for tick in 0..60 {
            let visual = CharacterVisualState {
                speed: if tick < 30 { 1.0 } else { 0.0 },
                grounded: true,
                attacking: tick == 40,
                hit: false,
            };
            first.update(visual);
            second.update(visual);
            assert_eq!(first.step(), second.step());
        }
    }
}
