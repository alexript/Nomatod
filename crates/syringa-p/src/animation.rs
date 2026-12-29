use std::error::Error;
use std::fmt;

use crate::graphics::Color;
use crate::graphics::vector::{Fill, Paint, Scene, Transform2, VectorPath, VectorPoint};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BoneId(pub usize);

#[derive(Debug, Clone)]
pub struct Bone {
    pub parent: Option<BoneId>,
    pub path: VectorPath,
    pub color: Color,
    pub base: Transform2,
}

#[derive(Debug, Clone, Default)]
pub struct Rig {
    bones: Vec<Bone>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RigError(pub String);

impl fmt::Display for RigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "invalid rig: {}", self.0)
    }
}

impl Error for RigError {}

impl Rig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_bone(
        &mut self,
        parent: Option<BoneId>,
        path: VectorPath,
        color: Color,
        base: Transform2,
    ) -> Result<BoneId, RigError> {
        if parent.is_some_and(|parent| parent.0 >= self.bones.len()) {
            return Err(RigError("parent must be added before its child".to_owned()));
        }
        let id = BoneId(self.bones.len());
        self.bones.push(Bone {
            parent,
            path,
            color,
            base,
        });
        Ok(id)
    }

    pub fn base_pose(&self) -> Vec<Transform2> {
        self.bones.iter().map(|bone| bone.base).collect()
    }

    pub fn world_transforms(&self, pose: &[Transform2], root: Transform2) -> Vec<Transform2> {
        let mut world = Vec::with_capacity(self.bones.len());
        for (index, bone) in self.bones.iter().enumerate() {
            let local = pose.get(index).copied().unwrap_or(bone.base);
            let parent = bone.parent.map_or(root, |parent| world[parent.0]);
            world.push(compose(parent, local));
        }
        world
    }

    pub fn draw(&self, scene: &mut Scene, pose: &[Transform2], root: Transform2) {
        let world = self.world_transforms(pose, root);
        for (bone, transform) in self.bones.iter().zip(world) {
            scene.draw(
                bone.path.clone(),
                transform,
                Paint::Fill(Fill { color: bone.color }),
            );
        }
    }
}

#[derive(Debug, Clone)]
pub struct KeyPose {
    pub tick: u32,
    pub transforms: Vec<Transform2>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationEventKind {
    Takeoff,
    Land,
    Attack,
    Hit,
    Custom(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnimationEvent {
    pub tick: u32,
    pub kind: AnimationEventKind,
}

#[derive(Debug, Clone)]
pub struct AnimationClip {
    pub duration_ticks: u32,
    pub looping: bool,
    pub keys: Vec<KeyPose>,
    pub events: Vec<AnimationEvent>,
}

impl AnimationClip {
    pub fn new(
        duration_ticks: u32,
        looping: bool,
        mut keys: Vec<KeyPose>,
        mut events: Vec<AnimationEvent>,
    ) -> Self {
        keys.sort_by_key(|key| key.tick);
        events.sort_by_key(|event| event.tick);
        Self {
            duration_ticks: duration_ticks.max(1),
            looping,
            keys,
            events,
        }
    }

    pub fn sample(&self, rig: &Rig, tick: u32) -> Vec<Transform2> {
        let base = rig.base_pose();
        if self.keys.is_empty() {
            return base;
        }
        let tick = tick.min(self.duration_ticks);
        let after_index = self.keys.partition_point(|key| key.tick <= tick);
        if after_index == 0 {
            return interpolate_pose(&base, &self.keys[0].transforms, 1.0);
        }
        if after_index >= self.keys.len() {
            return interpolate_pose(&base, &self.keys[self.keys.len() - 1].transforms, 1.0);
        }
        let before = &self.keys[after_index - 1];
        let after = &self.keys[after_index];
        let span = (after.tick - before.tick).max(1);
        let fraction = (tick - before.tick) as f32 / span as f32;
        let before_pose = interpolate_pose(&base, &before.transforms, 1.0);
        let after_pose = interpolate_pose(&base, &after.transforms, 1.0);
        interpolate_pose(&before_pose, &after_pose, fraction)
    }
}

#[derive(Debug, Clone)]
struct Playback {
    clip: AnimationClip,
    tick: u32,
    event_index: usize,
}

impl Playback {
    fn new(clip: AnimationClip) -> Self {
        Self {
            clip,
            tick: 0,
            event_index: 0,
        }
    }

    fn advance(&mut self, events: &mut Vec<AnimationEventKind>) {
        while self
            .clip
            .events
            .get(self.event_index)
            .is_some_and(|event| event.tick <= self.tick)
        {
            events.push(self.clip.events[self.event_index].kind);
            self.event_index += 1;
        }
        if self.tick + 1 >= self.clip.duration_ticks {
            if self.clip.looping {
                self.tick = 0;
                self.event_index = 0;
            } else {
                self.tick = self.clip.duration_ticks;
            }
        } else {
            self.tick += 1;
        }
    }
}

#[derive(Debug, Clone)]
pub struct Animator {
    current: Playback,
    previous: Option<Playback>,
    fade_remaining: u32,
    fade_total: u32,
    events: Vec<AnimationEventKind>,
}

impl Animator {
    pub fn new(clip: AnimationClip) -> Self {
        Self {
            current: Playback::new(clip),
            previous: None,
            fade_remaining: 0,
            fade_total: 0,
            events: Vec::new(),
        }
    }

    pub fn play(&mut self, clip: AnimationClip, fade_ticks: u32) {
        self.previous = Some(self.current.clone());
        self.current = Playback::new(clip);
        self.fade_remaining = fade_ticks;
        self.fade_total = fade_ticks;
        if fade_ticks == 0 {
            self.previous = None;
        }
    }

    pub fn step(&mut self) -> &[AnimationEventKind] {
        self.events.clear();
        self.current.advance(&mut self.events);
        if let Some(previous) = &mut self.previous {
            previous.advance(&mut Vec::new());
        }
        self.fade_remaining = self.fade_remaining.saturating_sub(1);
        if self.fade_remaining == 0 {
            self.previous = None;
        }
        &self.events
    }

    pub fn pose(&self, rig: &Rig) -> Vec<Transform2> {
        let current = self.current.clip.sample(rig, self.current.tick);
        if let Some(previous) = &self.previous {
            let previous = previous.clip.sample(rig, previous.tick);
            let fraction = if self.fade_total == 0 {
                1.0
            } else {
                1.0 - self.fade_remaining as f32 / self.fade_total as f32
            };
            interpolate_pose(&previous, &current, fraction)
        } else {
            current
        }
    }
}

fn interpolate_pose(from: &[Transform2], to: &[Transform2], fraction: f32) -> Vec<Transform2> {
    let fraction = fraction.clamp(0.0, 1.0);
    from.iter()
        .enumerate()
        .map(|(index, from)| {
            let to = to.get(index).copied().unwrap_or(*from);
            Transform2 {
                translation: VectorPoint::new(
                    lerp(from.translation.x, to.translation.x, fraction),
                    lerp(from.translation.y, to.translation.y, fraction),
                ),
                rotation: lerp(from.rotation, to.rotation, fraction),
                scale: VectorPoint::new(
                    lerp(from.scale.x, to.scale.x, fraction),
                    lerp(from.scale.y, to.scale.y, fraction),
                ),
            }
        })
        .collect()
}

fn compose(parent: Transform2, child: Transform2) -> Transform2 {
    Transform2 {
        translation: parent.apply(child.translation),
        rotation: parent.rotation + child.rotation,
        scale: VectorPoint::new(
            parent.scale.x * child.scale.x,
            parent.scale.y * child.scale.y,
        ),
    }
}

fn lerp(from: f32, to: f32, fraction: f32) -> f32 {
    from + (to - from) * fraction
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::vector::{Camera2, VectorPoint};

    fn rig() -> Rig {
        let mut rig = Rig::new();
        let path = VectorPath::rectangle(VectorPoint::new(0.0, 0.0), VectorPoint::new(1.0, 1.0));
        rig.add_bone(
            None,
            path.clone(),
            Color::rgba(1.0, 1.0, 1.0, 1.0),
            Transform2::IDENTITY,
        )
        .unwrap();
        rig.add_bone(
            Some(BoneId(0)),
            path,
            Color::rgba(1.0, 1.0, 1.0, 1.0),
            Transform2::IDENTITY,
        )
        .unwrap();
        rig
    }

    fn pose(x: f32) -> Vec<Transform2> {
        vec![
            Transform2 {
                translation: VectorPoint::new(x, 0.0),
                ..Transform2::IDENTITY
            },
            Transform2::IDENTITY,
        ]
    }

    #[test]
    fn parent_transforms_propagate_to_vector_children() {
        let rig = rig();
        let world = rig.world_transforms(&pose(2.0), Transform2::IDENTITY);
        assert_eq!(world[1].translation.x, 2.0);
        let mut scene = Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(800.0, 600.0),
                world_height: 12.0,
            },
        );
        rig.draw(&mut scene, &pose(2.0), Transform2::IDENTITY);
        assert!(scene.tessellate().is_ok());
    }

    #[test]
    fn clip_interpolates_between_key_poses() {
        let clip = AnimationClip::new(
            10,
            false,
            vec![
                KeyPose {
                    tick: 0,
                    transforms: pose(0.0),
                },
                KeyPose {
                    tick: 10,
                    transforms: pose(2.0),
                },
            ],
            Vec::new(),
        );
        assert_eq!(clip.sample(&rig(), 5)[0].translation.x, 1.0);
    }

    #[test]
    fn events_fire_once_per_loop_and_not_on_a_held_final_frame() {
        let events = vec![AnimationEvent {
            tick: 0,
            kind: AnimationEventKind::Attack,
        }];
        let mut looping = Animator::new(AnimationClip::new(2, true, Vec::new(), events.clone()));
        assert_eq!(looping.step(), [AnimationEventKind::Attack]);
        assert!(looping.step().is_empty());
        assert_eq!(looping.step(), [AnimationEventKind::Attack]);
        let mut held = Animator::new(AnimationClip::new(1, false, Vec::new(), events));
        assert_eq!(held.step(), [AnimationEventKind::Attack]);
        assert!(held.step().is_empty());
        assert!(held.step().is_empty());
    }

    #[test]
    fn crossfade_blends_previous_and_current_poses() {
        let first = AnimationClip::new(
            10,
            false,
            vec![KeyPose {
                tick: 0,
                transforms: pose(0.0),
            }],
            Vec::new(),
        );
        let second = AnimationClip::new(
            10,
            false,
            vec![KeyPose {
                tick: 0,
                transforms: pose(2.0),
            }],
            Vec::new(),
        );
        let mut animator = Animator::new(first);
        animator.play(second, 2);
        animator.step();
        assert_eq!(animator.pose(&rig())[0].translation.x, 1.0);
        animator.step();
        assert_eq!(animator.pose(&rig())[0].translation.x, 2.0);
    }
}
