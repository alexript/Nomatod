use crate::physics::{Aabb, Vec2};

use super::vector::{Camera2, VectorPoint};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraParameters {
    pub world_height: f32,
    pub look_ahead_seconds: f32,
    pub max_look_ahead: f32,
    pub horizontal_follow_rate: f32,
    pub vertical_follow_rate: f32,
    pub shake_intensity: f32,
    pub shake_decay_rate: f32,
}

impl Default for CameraParameters {
    fn default() -> Self {
        Self {
            world_height: 12.0,
            look_ahead_seconds: 0.22,
            max_look_ahead: 2.5,
            horizontal_follow_rate: 8.0,
            vertical_follow_rate: 6.0,
            shake_intensity: 1.0,
            shake_decay_rate: 7.0,
        }
    }
}

impl CameraParameters {
    fn sanitized(self) -> Self {
        fn finite(value: f32, fallback: f32) -> f32 {
            if value.is_finite() { value } else { fallback }
        }
        Self {
            world_height: finite(self.world_height, 12.0).clamp(1.0, 100.0),
            look_ahead_seconds: finite(self.look_ahead_seconds, 0.22).clamp(0.0, 1.0),
            max_look_ahead: finite(self.max_look_ahead, 2.5).clamp(0.0, 20.0),
            horizontal_follow_rate: finite(self.horizontal_follow_rate, 8.0).clamp(0.0, 100.0),
            vertical_follow_rate: finite(self.vertical_follow_rate, 6.0).clamp(0.0, 100.0),
            shake_intensity: finite(self.shake_intensity, 1.0).clamp(0.0, 1.0),
            shake_decay_rate: finite(self.shake_decay_rate, 7.0).clamp(0.0, 100.0),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GameCamera {
    bounds: Aabb,
    viewport: Vec2,
    parameters: CameraParameters,
    position: Vec2,
    look_ahead: Vec2,
    shake_offset: Vec2,
    shake_strength: f32,
    shake_enabled: bool,
    rng: CameraRng,
}

impl GameCamera {
    pub fn new(bounds: Aabb, viewport: Vec2, parameters: CameraParameters, seed: u64) -> Self {
        let mut camera = Self {
            bounds: normalized_bounds(bounds),
            viewport: sanitized_viewport(viewport),
            parameters: parameters.sanitized(),
            position: center(bounds),
            look_ahead: Vec2::ZERO,
            shake_offset: Vec2::ZERO,
            shake_strength: 0.0,
            shake_enabled: true,
            rng: CameraRng::new(seed),
        };
        camera.position = camera.clamp_to_level(camera.position);
        camera
    }

    pub fn update(&mut self, target: Vec2, target_velocity: Vec2, fixed_dt: f32) {
        let dt = if fixed_dt.is_finite() {
            fixed_dt.clamp(0.0, 0.25)
        } else {
            0.0
        };
        let desired_look = Vec2::new(
            finite_or_zero(target_velocity.x) * self.parameters.look_ahead_seconds,
            finite_or_zero(target_velocity.y) * self.parameters.look_ahead_seconds * 0.35,
        );
        let desired_look = clamp_length(desired_look, self.parameters.max_look_ahead);
        let look_blend = 1.0 - (-10.0 * dt).exp();
        self.look_ahead += (desired_look - self.look_ahead) * look_blend;
        let desired = Vec2::new(
            finite_or_zero(target.x) + self.look_ahead.x,
            finite_or_zero(target.y) + self.look_ahead.y,
        );
        let horizontal_blend = 1.0 - (-self.parameters.horizontal_follow_rate * dt).exp();
        let vertical_blend = 1.0 - (-self.parameters.vertical_follow_rate * dt).exp();
        self.position.x += (desired.x - self.position.x) * horizontal_blend;
        self.position.y += (desired.y - self.position.y) * vertical_blend;
        self.position = self.clamp_to_level(self.position);
        self.update_shake(dt);
    }

    pub fn snap(&mut self, target: Vec2) {
        self.position = self.clamp_to_level(target);
        self.look_ahead = Vec2::ZERO;
        self.shake_offset = Vec2::ZERO;
        self.shake_strength = 0.0;
    }

    pub fn resize(&mut self, viewport: Vec2) {
        self.viewport = sanitized_viewport(viewport);
        self.position = self.clamp_to_level(self.position);
    }

    pub fn set_bounds(&mut self, bounds: Aabb) {
        self.bounds = normalized_bounds(bounds);
        self.position = self.clamp_to_level(self.position);
    }

    pub fn set_parameters(&mut self, parameters: CameraParameters) {
        self.parameters = parameters.sanitized();
        self.position = self.clamp_to_level(self.position);
    }

    pub fn set_shake_enabled(&mut self, enabled: bool) {
        self.shake_enabled = enabled;
        if !enabled {
            self.shake_offset = Vec2::ZERO;
            self.shake_strength = 0.0;
        }
    }

    pub fn shake_enabled(&self) -> bool {
        self.shake_enabled
    }

    pub fn add_shake(&mut self, strength: f32) {
        if !self.shake_enabled || !strength.is_finite() || strength <= 0.0 {
            return;
        }
        self.shake_strength = self
            .shake_strength
            .max(strength * self.parameters.shake_intensity)
            .min(2.0);
    }

    pub fn camera2(&self) -> Camera2 {
        let position = self.render_position();
        Camera2 {
            center: VectorPoint::new(position.x, position.y),
            viewport: VectorPoint::new(self.viewport.x, self.viewport.y),
            world_height: self.parameters.world_height,
        }
    }

    pub fn position(&self) -> Vec2 {
        self.position
    }

    pub fn render_position(&self) -> Vec2 {
        self.clamp_to_level(self.position + self.shake_offset)
    }

    pub fn look_ahead(&self) -> Vec2 {
        self.look_ahead
    }

    pub fn shake_offset(&self) -> Vec2 {
        self.shake_offset
    }

    pub fn shake_strength(&self) -> f32 {
        self.shake_strength
    }

    pub fn parameters(&self) -> CameraParameters {
        self.parameters
    }

    pub fn view_size(&self) -> Vec2 {
        Vec2::new(
            self.parameters.world_height * self.viewport.x / self.viewport.y,
            self.parameters.world_height,
        )
    }

    fn update_shake(&mut self, dt: f32) {
        if !self.shake_enabled || self.shake_strength <= 0.0 {
            self.shake_offset = Vec2::ZERO;
            self.shake_strength = 0.0;
            return;
        }
        self.shake_offset = Vec2::new(
            self.rng.next_signed() * self.shake_strength,
            self.rng.next_signed() * self.shake_strength,
        );
        self.shake_strength *= (-self.parameters.shake_decay_rate * dt).exp();
        if self.shake_strength < 0.0001 {
            self.shake_strength = 0.0;
        }
    }

    fn clamp_to_level(&self, position: Vec2) -> Vec2 {
        let view = self.view_size();
        Vec2::new(
            clamp_axis(
                position.x,
                self.bounds.min.x,
                self.bounds.max.x,
                view.x * 0.5,
            ),
            clamp_axis(
                position.y,
                self.bounds.min.y,
                self.bounds.max.y,
                view.y * 0.5,
            ),
        )
    }
}

fn normalized_bounds(bounds: Aabb) -> Aabb {
    Aabb::new(
        Vec2::new(
            bounds.min.x.min(bounds.max.x),
            bounds.min.y.min(bounds.max.y),
        ),
        Vec2::new(
            bounds.max.x.max(bounds.min.x),
            bounds.max.y.max(bounds.min.y),
        ),
    )
}

fn center(bounds: Aabb) -> Vec2 {
    Vec2::new(
        (bounds.min.x + bounds.max.x) * 0.5,
        (bounds.min.y + bounds.max.y) * 0.5,
    )
}

fn sanitized_viewport(viewport: Vec2) -> Vec2 {
    Vec2::new(
        if viewport.x.is_finite() && viewport.x > 0.0 {
            viewport.x
        } else {
            1.0
        },
        if viewport.y.is_finite() && viewport.y > 0.0 {
            viewport.y
        } else {
            1.0
        },
    )
}

fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn clamp_length(vector: Vec2, maximum: f32) -> Vec2 {
    let length_squared = vector.x * vector.x + vector.y * vector.y;
    if length_squared > maximum * maximum && length_squared > 0.0 {
        vector * (maximum / length_squared.sqrt())
    } else {
        vector
    }
}

fn clamp_axis(position: f32, minimum: f32, maximum: f32, half_view: f32) -> f32 {
    if maximum - minimum <= half_view * 2.0 {
        (minimum + maximum) * 0.5
    } else {
        position.clamp(minimum + half_view, maximum - half_view)
    }
}

#[derive(Debug, Clone)]
struct CameraRng {
    state: u64,
}

impl CameraRng {
    fn new(seed: u64) -> Self {
        Self { state: seed.max(1) }
    }

    fn next_signed(&mut self) -> f32 {
        let mut value = self.state;
        value ^= value >> 12;
        value ^= value << 25;
        value ^= value >> 27;
        self.state = value;
        let sample =
            (value.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32 / (1_u32 << 24) as f32;
        sample * 2.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn camera() -> GameCamera {
        GameCamera::new(
            Aabb::new(Vec2::new(0.0, 0.0), Vec2::new(40.0, 20.0)),
            Vec2::new(1600.0, 900.0),
            CameraParameters::default(),
            42,
        )
    }

    fn assert_view_inside(camera: &GameCamera) {
        let position = camera.render_position();
        let half = camera.view_size() * 0.5;
        assert!(position.x - half.x >= 0.0);
        assert!(position.x + half.x <= 40.0);
        assert!(position.y - half.y >= 0.0);
        assert!(position.y + half.y <= 20.0);
    }

    #[test]
    fn target_and_shake_never_reveal_space_outside_level() {
        let mut camera = camera();
        for target in [Vec2::new(-100.0, -100.0), Vec2::new(100.0, 100.0)] {
            camera.snap(target);
            camera.add_shake(2.0);
            for _ in 0..30 {
                camera.update(target, Vec2::ZERO, DT);
                assert_view_inside(&camera);
            }
        }
    }

    #[test]
    fn map_smaller_than_viewport_is_centered() {
        let mut camera = GameCamera::new(
            Aabb::new(Vec2::new(-2.0, -1.0), Vec2::new(2.0, 1.0)),
            Vec2::new(1600.0, 900.0),
            CameraParameters::default(),
            1,
        );
        camera.update(Vec2::new(100.0, 100.0), Vec2::ZERO, DT);
        assert_eq!(camera.render_position(), Vec2::ZERO);
        camera.resize(Vec2::new(500.0, 1000.0));
        assert_eq!(camera.render_position(), Vec2::ZERO);
    }

    #[test]
    fn resize_reclamps_using_world_height_and_aspect_ratio() {
        let mut camera = camera();
        camera.snap(Vec2::new(0.0, 10.0));
        assert_eq!(camera.position().x, camera.view_size().x * 0.5);
        camera.resize(Vec2::new(500.0, 1000.0));
        camera.snap(Vec2::new(0.0, 10.0));
        assert_eq!(camera.position().x, camera.view_size().x * 0.5);
        assert!(camera.view_size().x < 12.0);
        assert_view_inside(&camera);
    }

    #[test]
    fn look_ahead_follows_velocity_and_is_bounded() {
        let mut camera = camera();
        for _ in 0..60 {
            camera.update(Vec2::new(20.0, 10.0), Vec2::new(100.0, 0.0), DT);
        }
        assert!(camera.look_ahead().x > 0.0);
        assert!((camera.look_ahead().x - camera.parameters().max_look_ahead).abs() < 0.001);
        for _ in 0..60 {
            camera.update(Vec2::new(20.0, 10.0), Vec2::new(-8.0, 0.0), DT);
        }
        assert!(camera.look_ahead().x < 0.0);
    }

    #[test]
    fn identical_fixed_tick_sequences_are_repeatable() {
        let mut first = camera();
        let mut second = first.clone();
        for tick in 0..120 {
            if tick % 20 == 0 {
                first.add_shake(0.8);
                second.add_shake(0.8);
            }
            let target = Vec2::new(tick as f32 * 0.2, 8.0);
            let velocity = Vec2::new(if tick < 60 { 8.0 } else { -8.0 }, 0.0);
            first.update(target, velocity, DT);
            second.update(target, velocity, DT);
            assert_eq!(first.camera2(), second.camera2());
            assert_eq!(first.shake_strength(), second.shake_strength());
        }
    }

    #[test]
    fn shake_can_be_reduced_disabled_and_decays() {
        let mut reduced = camera();
        let mut full = reduced.clone();
        reduced.set_parameters(CameraParameters {
            shake_intensity: 0.25,
            ..CameraParameters::default()
        });
        reduced.add_shake(1.0);
        full.add_shake(1.0);
        assert_eq!(reduced.shake_strength(), 0.25);
        assert_eq!(full.shake_strength(), 1.0);
        full.update(Vec2::new(20.0, 10.0), Vec2::ZERO, DT);
        assert!(full.shake_offset() != Vec2::ZERO);
        let strength = full.shake_strength();
        full.update(Vec2::new(20.0, 10.0), Vec2::ZERO, DT);
        assert!(full.shake_strength() < strength);
        full.set_shake_enabled(false);
        assert_eq!(full.shake_offset(), Vec2::ZERO);
        assert_eq!(full.shake_strength(), 0.0);
        full.add_shake(2.0);
        assert_eq!(full.shake_strength(), 0.0);
    }
}
