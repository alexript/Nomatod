use syringa_p::physics::{Aabb, Vec2};

use crate::combat::{
    CombatWorld, DamagePacket, DamageSource, WeaponConfig, WeaponInput, WeaponRuntime,
};
use crate::content::{DamageType, FireMode, GaitStyle, MovementProfile};
use crate::movement::MovementParameters;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArdenProfile;

impl ArdenProfile {
    pub const MAXIMUM_HEALTH: u32 = 90;
    pub const PRECISION_RIFLE_COMPATIBILITY: f32 = 1.20;

    pub fn movement_profile() -> MovementProfile {
        MovementProfile {
            run_speed: 8.8,
            ground_acceleration: 58.0,
            air_control: 0.65,
            jump_speed: 12.5,
            gait: GaitStyle::Precise,
        }
    }

    pub fn movement_parameters() -> MovementParameters {
        MovementParameters::from_profile(&Self::movement_profile())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MarksmanInput {
    pub fire: bool,
    pub special: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarksmanShotKind {
    Precision,
    ChargedPiercing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarksmanShot {
    pub kind: MarksmanShotKind,
    pub damage: DamagePacket,
    pub speed: f32,
    pub radius: f32,
    pub lifetime_ticks: u32,
    pub piercing: u16,
    pub weak_point_multiplier: f32,
}

impl MarksmanShot {
    pub fn spawn(
        &self,
        combat: &mut CombatWorld,
        origin: Vec2,
        direction: Vec2,
        weak_point: bool,
    ) -> u64 {
        let mut damage = self.damage;
        if weak_point {
            damage.specialization_multiplier *= self.weak_point_multiplier;
        }
        combat.spawn_projectile(
            Aabb::from_center(origin, Vec2::new(self.radius, self.radius)),
            normalized(direction) * self.speed,
            damage,
            self.lifetime_ticks,
            self.piercing,
        )
    }
}

#[derive(Debug, Clone)]
pub struct MarksmanCombat {
    rifle: WeaponRuntime,
    focus: f32,
    special_charge: u32,
    special_cooldown: u32,
    special_was_down: bool,
}

impl MarksmanCombat {
    pub const MAX_FOCUS: f32 = 100.0;
    pub const SPECIAL_COST: f32 = 25.0;
    pub const SPECIAL_MINIMUM_CHARGE: u32 = 15;
    pub const SPECIAL_MAXIMUM_CHARGE: u32 = 45;
    pub const SPECIAL_COOLDOWN: u32 = 90;

    pub fn new() -> Self {
        Self {
            rifle: WeaponRuntime::new(WeaponConfig {
                mode: FireMode::SemiAutomatic,
                cooldown_ticks: 10,
                energy_per_shot: 0.0,
                maximum_energy: 100.0,
                energy_recovery_per_tick: 0.0,
                ..WeaponConfig::default()
            }),
            focus: Self::MAX_FOCUS,
            special_charge: 0,
            special_cooldown: 0,
            special_was_down: false,
        }
    }

    pub fn tick(&mut self, input: MarksmanInput, source: DamageSource) -> Vec<MarksmanShot> {
        self.special_cooldown = self.special_cooldown.saturating_sub(1);
        self.focus = (self.focus + 0.08).min(Self::MAX_FOCUS);
        let mut shots = Vec::new();
        if !self
            .rifle
            .tick(WeaponInput {
                trigger_down: input.fire,
            })
            .is_empty()
        {
            let mut damage = DamagePacket::new(source, DamageType::Kinetic, 22.0);
            damage.specialization_multiplier = ArdenProfile::PRECISION_RIFLE_COMPATIBILITY;
            shots.push(MarksmanShot {
                kind: MarksmanShotKind::Precision,
                damage,
                speed: 36.0,
                radius: 0.07,
                lifetime_ticks: 120,
                piercing: 0,
                weak_point_multiplier: 2.0,
            });
        }
        let released = !input.special && self.special_was_down;
        if input.special {
            self.special_charge = (self.special_charge + 1).min(Self::SPECIAL_MAXIMUM_CHARGE);
        }
        if released {
            if self.special_charge >= Self::SPECIAL_MINIMUM_CHARGE
                && self.special_cooldown == 0
                && self.focus >= Self::SPECIAL_COST
            {
                let charge = self.special_charge as f32 / Self::SPECIAL_MAXIMUM_CHARGE as f32;
                let mut damage = DamagePacket::new(source, DamageType::Kinetic, 35.0);
                damage.specialization_multiplier = 1.2 + charge * 1.8;
                shots.push(MarksmanShot {
                    kind: MarksmanShotKind::ChargedPiercing,
                    damage,
                    speed: 48.0,
                    radius: 0.10,
                    lifetime_ticks: 120,
                    piercing: 2,
                    weak_point_multiplier: 2.0,
                });
                self.focus -= Self::SPECIAL_COST;
                self.special_cooldown = Self::SPECIAL_COOLDOWN;
            }
            self.special_charge = 0;
        }
        self.special_was_down = input.special;
        shots
    }

    pub fn focus(&self) -> f32 {
        self.focus
    }

    pub fn special_charge(&self) -> u32 {
        self.special_charge
    }

    pub fn special_cooldown(&self) -> u32 {
        self.special_cooldown
    }
}

impl Default for MarksmanCombat {
    fn default() -> Self {
        Self::new()
    }
}

fn normalized(vector: Vec2) -> Vec2 {
    let length = (vector.x * vector.x + vector.y * vector.y).sqrt();
    if length > f32::EPSILON && length.is_finite() {
        vector * length.recip()
    } else {
        Vec2::new(1.0, 0.0)
    }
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

    #[test]
    fn profile_matches_arden_design() {
        let profile = ArdenProfile::movement_profile();
        assert_eq!(ArdenProfile::MAXIMUM_HEALTH, 90);
        assert_eq!(profile.run_speed, 8.8);
        assert_eq!(profile.ground_acceleration, 58.0);
        assert_eq!(profile.air_control, 0.65);
        assert_eq!(profile.jump_speed, 12.5);
        assert_eq!(profile.gait, GaitStyle::Precise);
    }

    #[test]
    fn special_requires_charge_resource_and_cooldown() {
        let mut combat = MarksmanCombat::new();
        combat.tick(
            MarksmanInput {
                special: true,
                ..Default::default()
            },
            source(),
        );
        assert!(combat.tick(MarksmanInput::default(), source()).is_empty());
        for _ in 0..20 {
            combat.tick(
                MarksmanInput {
                    special: true,
                    ..Default::default()
                },
                source(),
            );
        }
        let shots = combat.tick(MarksmanInput::default(), source());
        assert_eq!(shots.len(), 1);
        assert_eq!(shots[0].kind, MarksmanShotKind::ChargedPiercing);
        assert!(combat.focus() < MarksmanCombat::MAX_FOCUS);
        assert_eq!(combat.special_cooldown(), MarksmanCombat::SPECIAL_COOLDOWN);
        for _ in 0..20 {
            combat.tick(
                MarksmanInput {
                    special: true,
                    ..Default::default()
                },
                source(),
            );
        }
        assert!(combat.tick(MarksmanInput::default(), source()).is_empty());
    }

    #[test]
    fn rifle_hits_distant_weak_point_through_shared_combat_world() {
        let mut marksman = MarksmanCombat::new();
        let shots = marksman.tick(
            MarksmanInput {
                fire: true,
                special: false,
            },
            source(),
        );
        let mut combat = CombatWorld::new(CollisionWorld::new());
        combat.insert_target(CombatTarget {
            damage: DamageTarget::new(EntityId(2), Team::Enemy),
            body: Aabb::new(Vec2::new(30.0, 0.0), Vec2::new(31.0, 2.0)),
        });
        shots[0].spawn(&mut combat, Vec2::ZERO, Vec2::new(1.0, 0.0), true);
        for _ in 0..60 {
            combat.step(1.0 / 60.0);
            if !combat.events().is_empty() {
                break;
            }
        }
        assert_eq!(combat.events().len(), 1);
        assert!(combat.events()[0].final_amount >= 52);
        assert_eq!(combat.events()[0].kind, DamageType::Kinetic);
    }
}
