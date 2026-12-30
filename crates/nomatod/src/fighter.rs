use syringa_p::physics::{Aabb, Vec2};

use crate::combat::{CombatWorld, DamagePacket, DamageSource};
use crate::content::{DamageType, GaitStyle, MovementProfile};
use crate::movement::MovementParameters;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JaeProfile;

impl JaeProfile {
    pub const MAXIMUM_HEALTH: u32 = 115;
    pub const GAUNTLET_COMPATIBILITY: f32 = 1.25;

    pub fn movement_profile() -> MovementProfile {
        MovementProfile {
            run_speed: 9.5,
            ground_acceleration: 70.0,
            air_control: 0.60,
            jump_speed: 13.0,
            gait: GaitStyle::Aggressive,
        }
    }

    pub fn movement_parameters() -> MovementParameters {
        MovementParameters::from_profile(&Self::movement_profile())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FighterInput {
    pub attack_pressed: bool,
    pub guard_pressed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FighterEvent {
    Started(u8),
    Active(u8),
    GuardStarted,
    GuardEnded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Startup(u32),
    Active(u32),
    Recovery(u32),
}

#[derive(Debug, Clone)]
pub struct FighterCombat {
    attack: Option<(u8, Phase)>,
    combo_stage: u8,
    buffered: bool,
    guard_ticks: u32,
    guard_cooldown: u32,
}

impl FighterCombat {
    pub const GUARD_DURATION: u32 = 45;
    pub const GUARD_COOLDOWN: u32 = 90;
    pub const GUARD_DAMAGE_MULTIPLIER: f32 = 0.35;

    pub fn new() -> Self {
        Self {
            attack: None,
            combo_stage: 0,
            buffered: false,
            guard_ticks: 0,
            guard_cooldown: 0,
        }
    }

    pub fn tick(
        &mut self,
        combat: &mut CombatWorld,
        body: Aabb,
        facing: f32,
        input: FighterInput,
        source: DamageSource,
    ) -> Vec<FighterEvent> {
        let mut events = Vec::new();
        self.guard_cooldown = self.guard_cooldown.saturating_sub(1);
        if input.guard_pressed && self.guard_ticks == 0 && self.guard_cooldown == 0 {
            self.guard_ticks = Self::GUARD_DURATION;
            events.push(FighterEvent::GuardStarted);
        }
        if self.guard_ticks > 0 {
            self.guard_ticks -= 1;
            if self.guard_ticks == 0 {
                self.guard_cooldown = Self::GUARD_COOLDOWN;
                events.push(FighterEvent::GuardEnded);
            }
        }
        if input.attack_pressed {
            if self.attack.is_none() {
                self.start_attack(self.combo_stage, &mut events);
            } else if self
                .attack
                .is_some_and(|(_, phase)| matches!(phase, Phase::Recovery(_)))
            {
                self.buffered = true;
            }
        }
        let Some((stage, phase)) = self.attack else {
            return events;
        };
        match phase {
            Phase::Startup(remaining) => {
                if remaining <= 1 {
                    self.spawn_active(combat, body, facing, stage, source);
                    self.attack = Some((stage, Phase::Active(active_ticks(stage))));
                    events.push(FighterEvent::Active(stage));
                } else {
                    self.attack = Some((stage, Phase::Startup(remaining - 1)));
                }
            }
            Phase::Active(remaining) => {
                self.attack = if remaining <= 1 {
                    Some((stage, Phase::Recovery(recovery_ticks(stage))))
                } else {
                    Some((stage, Phase::Active(remaining - 1)))
                };
            }
            Phase::Recovery(remaining) => {
                if remaining > 1 {
                    self.attack = Some((stage, Phase::Recovery(remaining - 1)));
                } else {
                    self.attack = None;
                    if self.buffered && stage < 2 {
                        self.buffered = false;
                        self.combo_stage = stage + 1;
                        self.start_attack(self.combo_stage, &mut events);
                    } else {
                        self.buffered = false;
                        self.combo_stage = 0;
                    }
                }
            }
        }
        events
    }

    pub fn damage_multiplier(&self) -> f32 {
        if self.guard_ticks > 0 {
            Self::GUARD_DAMAGE_MULTIPLIER
        } else {
            1.0
        }
    }

    pub fn is_guarding(&self) -> bool {
        self.guard_ticks > 0
    }

    pub fn guard_cooldown(&self) -> u32 {
        self.guard_cooldown
    }

    pub fn combo_stage(&self) -> u8 {
        self.combo_stage
    }

    pub fn is_active(&self) -> bool {
        self.attack
            .is_some_and(|(_, phase)| matches!(phase, Phase::Active(_)))
    }

    fn start_attack(&mut self, stage: u8, events: &mut Vec<FighterEvent>) {
        self.attack = Some((stage, Phase::Startup(startup_ticks(stage))));
        events.push(FighterEvent::Started(stage));
    }

    fn spawn_active(
        &self,
        combat: &mut CombatWorld,
        body: Aabb,
        facing: f32,
        stage: u8,
        source: DamageSource,
    ) {
        let width = 1.3 + f32::from(stage) * 0.25;
        let direction = if facing < 0.0 { -1.0 } else { 1.0 };
        let center_x = if direction > 0.0 {
            body.max.x + width * 0.5
        } else {
            body.min.x - width * 0.5
        };
        let center = Vec2::new(center_x, (body.min.y + body.max.y) * 0.5);
        let height = body.max.y - body.min.y;
        let mut damage = DamagePacket::new(
            source,
            DamageType::Kinetic,
            [12.0, 16.0, 24.0][usize::from(stage)],
        );
        damage.specialization_multiplier = JaeProfile::GAUNTLET_COMPATIBILITY;
        combat.spawn_melee(
            Aabb::from_center(center, Vec2::new(width * 0.5, height * 0.5)),
            damage,
            active_ticks(stage),
        );
    }
}

impl Default for FighterCombat {
    fn default() -> Self {
        Self::new()
    }
}

fn startup_ticks(stage: u8) -> u32 {
    [3, 4, 5][usize::from(stage)]
}

fn active_ticks(stage: u8) -> u32 {
    [3, 3, 4][usize::from(stage)]
}

fn recovery_ticks(stage: u8) -> u32 {
    [8, 9, 14][usize::from(stage)]
}

#[cfg(test)]
mod tests {
    use crate::combat::{CombatTarget, DamageTarget, EntityId, Team};
    use syringa_p::physics::CollisionWorld;

    use super::*;

    fn source() -> DamageSource {
        DamageSource {
            entity: EntityId(1),
            team: Team::Player,
        }
    }

    fn body() -> Aabb {
        Aabb::new(Vec2::ZERO, Vec2::new(0.85, 1.9))
    }

    #[test]
    fn profile_matches_jae_design() {
        let profile = JaeProfile::movement_profile();
        assert_eq!(JaeProfile::MAXIMUM_HEALTH, 115);
        assert_eq!(profile.run_speed, 9.5);
        assert_eq!(profile.ground_acceleration, 70.0);
        assert_eq!(profile.air_control, 0.6);
        assert_eq!(profile.jump_speed, 13.0);
        assert_eq!(profile.gait, GaitStyle::Aggressive);
    }

    #[test]
    fn startup_precedes_active_hurtbox_and_close_target_is_hit() {
        let mut fighter = FighterCombat::new();
        let mut combat = CombatWorld::new(CollisionWorld::new());
        combat.insert_target(CombatTarget {
            damage: DamageTarget::new(EntityId(2), Team::Enemy),
            body: Aabb::new(Vec2::new(1.0, 0.0), Vec2::new(1.8, 1.9)),
        });
        fighter.tick(
            &mut combat,
            body(),
            1.0,
            FighterInput {
                attack_pressed: true,
                guard_pressed: false,
            },
            source(),
        );
        combat.step(1.0 / 60.0);
        assert!(combat.events().is_empty());
        for _ in 0..3 {
            fighter.tick(&mut combat, body(), 1.0, FighterInput::default(), source());
        }
        combat.step(1.0 / 60.0);
        assert_eq!(combat.events().len(), 1);
        assert_eq!(combat.events()[0].kind, DamageType::Kinetic);
    }

    #[test]
    fn buffered_combo_reaches_third_escalating_hit() {
        let mut fighter = FighterCombat::new();
        let mut combat = CombatWorld::new(CollisionWorld::new());
        let mut stages = Vec::new();
        fighter.tick(
            &mut combat,
            body(),
            1.0,
            FighterInput {
                attack_pressed: true,
                ..Default::default()
            },
            source(),
        );
        for tick in 0..80 {
            let input = FighterInput {
                attack_pressed: matches!(tick, 8 | 20),
                ..Default::default()
            };
            for event in fighter.tick(&mut combat, body(), 1.0, input, source()) {
                if let FighterEvent::Active(stage) = event {
                    stages.push(stage);
                }
            }
            combat.step(1.0 / 60.0);
        }
        assert_eq!(stages, [0, 1, 2]);
    }

    #[test]
    fn guard_is_timed_damage_reduction_not_invulnerability() {
        let mut fighter = FighterCombat::new();
        let mut combat = CombatWorld::new(CollisionWorld::new());
        fighter.tick(
            &mut combat,
            body(),
            1.0,
            FighterInput {
                guard_pressed: true,
                ..Default::default()
            },
            source(),
        );
        assert!(fighter.is_guarding());
        assert_eq!(fighter.damage_multiplier(), 0.35);
        assert!(fighter.damage_multiplier() > 0.0);
        for _ in 0..45 {
            fighter.tick(&mut combat, body(), 1.0, FighterInput::default(), source());
        }
        assert!(!fighter.is_guarding());
        assert_eq!(fighter.damage_multiplier(), 1.0);
        assert!(fighter.guard_cooldown() > 0);
    }
}
