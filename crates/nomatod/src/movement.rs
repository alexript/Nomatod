use syringa_p::physics::{Aabb, Vec2};
use syringa_p::platform::{CharacterStep, KinematicCharacter, PlatformWorld};

use crate::content::MovementProfile;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovementParameters {
    pub run_speed: f32,
    pub ground_acceleration: f32,
    pub air_acceleration: f32,
    pub deceleration: f32,
    pub gravity: f32,
    pub fall_gravity: f32,
    pub max_fall_speed: f32,
    pub jump_speed: f32,
    pub jump_cut_multiplier: f32,
    pub coyote_ticks: u16,
    pub jump_buffer_ticks: u16,
}

impl Default for MovementParameters {
    fn default() -> Self {
        Self {
            run_speed: 8.0,
            ground_acceleration: 60.0,
            air_acceleration: 35.0,
            deceleration: 80.0,
            gravity: 45.0,
            fall_gravity: 60.0,
            max_fall_speed: 25.0,
            jump_speed: 15.0,
            jump_cut_multiplier: 0.45,
            coyote_ticks: 6,
            jump_buffer_ticks: 6,
        }
    }
}

impl MovementParameters {
    pub fn from_profile(profile: &MovementProfile) -> Self {
        Self {
            run_speed: profile.run_speed,
            ground_acceleration: profile.ground_acceleration,
            air_acceleration: profile.ground_acceleration * profile.air_control,
            jump_speed: profile.jump_speed,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MovementInput {
    pub move_x: f32,
    pub jump_pressed: bool,
    pub jump_held: bool,
    pub drop_pressed: bool,
}

#[derive(Debug, Clone)]
pub struct OperatorMovement {
    pub character: KinematicCharacter,
    pub parameters: MovementParameters,
    coyote_remaining: u16,
    jump_buffer_remaining: u16,
    jump_active: bool,
}

impl OperatorMovement {
    pub fn new(body: Aabb, parameters: MovementParameters) -> Self {
        Self {
            character: KinematicCharacter::new(body),
            parameters,
            coyote_remaining: 0,
            jump_buffer_remaining: 0,
            jump_active: false,
        }
    }

    pub fn step(
        &mut self,
        world: &PlatformWorld,
        input: MovementInput,
        fixed_dt: f32,
    ) -> CharacterStep {
        if self.character.grounded {
            self.coyote_remaining = self.parameters.coyote_ticks;
        } else {
            self.coyote_remaining = self.coyote_remaining.saturating_sub(1);
        }
        if input.jump_pressed {
            self.jump_buffer_remaining = self.parameters.jump_buffer_ticks;
        } else {
            self.jump_buffer_remaining = self.jump_buffer_remaining.saturating_sub(1);
        }
        if input.drop_pressed && self.character.grounded {
            self.character.drop_through(2);
        }

        let move_x = if input.move_x.is_finite() {
            input.move_x.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let target_speed = move_x * self.parameters.run_speed;
        let acceleration = if move_x == 0.0 && self.character.grounded {
            self.parameters.deceleration
        } else if self.character.grounded {
            self.parameters.ground_acceleration
        } else {
            self.parameters.air_acceleration
        };
        let horizontal = approach(
            self.character.velocity.x,
            target_speed,
            acceleration * fixed_dt,
        );

        let mut vertical = self.character.velocity.y;
        if self.jump_buffer_remaining > 0 && self.coyote_remaining > 0 {
            vertical = self.parameters.jump_speed;
            self.jump_buffer_remaining = 0;
            self.coyote_remaining = 0;
            self.jump_active = true;
            self.character.grounded = false;
            self.character.riding = None;
        }
        if !input.jump_held && self.jump_active && vertical > 0.0 {
            vertical *= self.parameters.jump_cut_multiplier;
            self.jump_active = false;
        }
        let gravity = if vertical < 0.0 {
            self.parameters.fall_gravity
        } else {
            self.parameters.gravity
        };
        vertical = (vertical - gravity * fixed_dt).max(-self.parameters.max_fall_speed);

        let step = self
            .character
            .step(world, Vec2::new(horizontal, vertical), fixed_dt);
        if step.grounded && self.character.velocity.y <= 0.0 {
            self.jump_active = false;
            self.coyote_remaining = self.parameters.coyote_ticks;
        }
        step
    }
}

fn approach(current: f32, target: f32, maximum_delta: f32) -> f32 {
    if current < target {
        (current + maximum_delta).min(target)
    } else {
        (current - maximum_delta).max(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn world_with_floor() -> PlatformWorld {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-100.0, 0.0), Vec2::new(100.0, 1.0)));
        world
    }

    fn movement() -> OperatorMovement {
        OperatorMovement::new(
            Aabb::new(Vec2::new(0.0, 1.0), Vec2::new(1.0, 2.0)),
            MovementParameters::default(),
        )
    }

    fn grounded_movement(world: &PlatformWorld) -> OperatorMovement {
        let mut movement = movement();
        movement.step(world, MovementInput::default(), DT);
        movement
    }

    #[test]
    fn run_accelerates_and_decelerates_to_stable_limits() {
        let world = world_with_floor();
        let mut movement = grounded_movement(&world);
        for _ in 0..30 {
            movement.step(
                &world,
                MovementInput {
                    move_x: 1.0,
                    ..MovementInput::default()
                },
                DT,
            );
        }
        assert_eq!(movement.character.velocity.x, 8.0);
        for _ in 0..30 {
            movement.step(&world, MovementInput::default(), DT);
        }
        assert_eq!(movement.character.velocity.x, 0.0);
    }

    #[test]
    fn releasing_jump_produces_a_lower_jump() {
        let world = world_with_floor();
        let mut held = grounded_movement(&world);
        let mut released = grounded_movement(&world);
        let mut held_peak: f32 = 1.0;
        let mut released_peak: f32 = 1.0;
        for tick in 0..50 {
            let jump_pressed = tick == 0;
            held.step(
                &world,
                MovementInput {
                    jump_pressed,
                    jump_held: true,
                    ..MovementInput::default()
                },
                DT,
            );
            released.step(
                &world,
                MovementInput {
                    jump_pressed,
                    jump_held: false,
                    ..MovementInput::default()
                },
                DT,
            );
            held_peak = held_peak.max(held.character.body.min.y);
            released_peak = released_peak.max(released.character.body.min.y);
        }
        assert!(released_peak < held_peak);
        assert!(held_peak > 2.0);
    }

    #[test]
    fn coyote_time_allows_a_jump_just_after_leaving_support() {
        let world = PlatformWorld::new();
        let mut movement = movement();
        movement.character.grounded = true;
        movement.step(&world, MovementInput::default(), DT);
        assert!(!movement.character.grounded);
        movement.step(
            &world,
            MovementInput {
                jump_pressed: true,
                jump_held: true,
                ..MovementInput::default()
            },
            DT,
        );
        assert!(movement.character.velocity.y > 10.0);
    }

    #[test]
    fn buffered_jump_starts_immediately_after_landing() {
        let world = world_with_floor();
        let mut movement = OperatorMovement::new(
            Aabb::new(Vec2::new(0.0, 1.05), Vec2::new(1.0, 2.05)),
            MovementParameters::default(),
        );
        movement.character.velocity.y = -5.0;
        let landing = movement.step(
            &world,
            MovementInput {
                jump_pressed: true,
                jump_held: true,
                ..MovementInput::default()
            },
            0.1,
        );
        assert!(landing.grounded);
        movement.step(
            &world,
            MovementInput {
                jump_held: true,
                ..MovementInput::default()
            },
            DT,
        );
        assert!(movement.character.velocity.y > 10.0);
        assert!(!movement.character.grounded);
    }

    #[test]
    fn identical_fixed_tick_inputs_are_repeatable() {
        let world = world_with_floor();
        let mut first = grounded_movement(&world);
        let mut second = grounded_movement(&world);
        for tick in 0..120 {
            let input = MovementInput {
                move_x: if tick < 60 { 1.0 } else { -0.5 },
                jump_pressed: tick == 10,
                jump_held: (10..25).contains(&tick),
                drop_pressed: false,
            };
            first.step(&world, input, DT);
            second.step(&world, input, DT);
            assert_eq!(first.character.body, second.character.body);
            assert_eq!(first.character.velocity, second.character.velocity);
        }
    }

    #[test]
    fn operator_profile_changes_run_and_jump_parameters() {
        let profile = MovementProfile {
            run_speed: 11.0,
            ground_acceleration: 90.0,
            air_control: 0.5,
            jump_speed: 18.0,
            gait: crate::content::GaitStyle::Aggressive,
        };
        let parameters = MovementParameters::from_profile(&profile);
        assert_eq!(parameters.run_speed, 11.0);
        assert_eq!(parameters.ground_acceleration, 90.0);
        assert_eq!(parameters.air_acceleration, 45.0);
        assert_eq!(parameters.jump_speed, 18.0);
    }
}
