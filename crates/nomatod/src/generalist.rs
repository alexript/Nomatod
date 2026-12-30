use syringa_p::physics::{Aabb, Vec2};

use crate::combat::{
    CombatWorld, DamagePacket, DamageSource, WeaponConfig, WeaponInput, WeaponRuntime,
};
use crate::content::{DamageType, FireMode, GaitStyle, MovementProfile};
use crate::movement::MovementParameters;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RinProfile;

impl RinProfile {
    pub const MAXIMUM_HEALTH: u32 = 100;
    pub const SERVICE_CARBINE_COMPATIBILITY: f32 = 1.10;
    pub const PULSE_RADIUS: f32 = 1.8;

    pub fn movement_profile() -> MovementProfile {
        MovementProfile {
            run_speed: 8.0,
            ground_acceleration: 52.0,
            air_control: 0.65,
            jump_speed: 12.5,
            gait: GaitStyle::Balanced,
        }
    }

    pub fn movement_parameters() -> MovementParameters {
        MovementParameters::from_profile(&Self::movement_profile())
    }

    pub fn compatibility(service_carbine: bool, base_efficiency: f32) -> f32 {
        if service_carbine {
            Self::SERVICE_CARBINE_COMPATIBILITY
        } else if base_efficiency.is_finite() {
            base_efficiency.clamp(0.85, 1.0)
        } else {
            0.85
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GeneralistInput {
    pub fire: bool,
    pub special_pressed: bool,
}

#[derive(Debug, Clone)]
pub struct GeneralistCombat {
    carbine: WeaponRuntime,
    special_cooldown: u32,
}

impl GeneralistCombat {
    pub const SPECIAL_COOLDOWN: u32 = 45;
    pub const SPECIAL_ENERGY_COST: f32 = 20.0;

    pub fn new() -> Self {
        Self {
            carbine: WeaponRuntime::new(WeaponConfig {
                mode: FireMode::Burst,
                cooldown_ticks: 9,
                energy_per_shot: 4.0,
                maximum_energy: 100.0,
                energy_recovery_per_tick: 0.15,
                burst_count: 3,
                burst_interval_ticks: 3,
                ..WeaponConfig::default()
            }),
            special_cooldown: 0,
        }
    }

    pub fn tick(
        &mut self,
        combat: &mut CombatWorld,
        caster: Vec2,
        target: Vec2,
        input: GeneralistInput,
        source: DamageSource,
    ) {
        self.special_cooldown = self.special_cooldown.saturating_sub(1);
        for _ in self.carbine.tick(WeaponInput {
            trigger_down: input.fire,
        }) {
            let mut damage = DamagePacket::new(source, DamageType::Energy, 10.0);
            damage.specialization_multiplier = RinProfile::SERVICE_CARBINE_COMPATIBILITY;
            combat.spawn_projectile(
                Aabb::from_center(caster, Vec2::new(0.09, 0.09)),
                normalized(target - caster) * 20.0,
                damage,
                75,
                0,
            );
        }
        if input.special_pressed
            && self.special_cooldown == 0
            && self.carbine.energy() >= Self::SPECIAL_ENERGY_COST
        {
            let fraction = (self.carbine.energy() - Self::SPECIAL_ENERGY_COST) / 100.0;
            self.carbine.set_energy_fraction(fraction);
            let mut damage = DamagePacket::new(source, DamageType::Energy, 16.0);
            damage.specialization_multiplier = 1.0;
            combat.spawn_area(caster, RinProfile::PULSE_RADIUS, damage);
            self.special_cooldown = Self::SPECIAL_COOLDOWN;
        }
    }

    pub fn energy(&self) -> f32 {
        self.carbine.energy()
    }

    pub fn special_cooldown(&self) -> u32 {
        self.special_cooldown
    }
}

impl Default for GeneralistCombat {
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
    use crate::bombardier::TessaProfile;
    use crate::combat::{CombatTarget, DamageTarget, EntityId, Team};
    use crate::fighter::JaeProfile;
    use crate::mage::MiraProfile;
    use crate::marksman::ArdenProfile;
    use syringa_p::physics::CollisionWorld;

    use super::*;

    fn source() -> DamageSource {
        DamageSource {
            entity: EntityId(1),
            team: Team::Player,
        }
    }

    #[test]
    fn profile_is_broad_but_below_specialist_peaks() {
        let profile = RinProfile::movement_profile();
        assert_eq!(RinProfile::MAXIMUM_HEALTH, 100);
        assert_eq!(profile.run_speed, 8.0);
        assert_eq!(profile.ground_acceleration, 52.0);
        assert_eq!(profile.air_control, 0.65);
        assert_eq!(profile.jump_speed, 12.5);
        assert_eq!(profile.gait, GaitStyle::Balanced);
        assert_eq!(RinProfile::compatibility(false, 0.2), 0.85);
        assert_eq!(RinProfile::compatibility(false, 2.0), 1.0);
        const {
            assert!(
                RinProfile::SERVICE_CARBINE_COMPATIBILITY
                    < ArdenProfile::PRECISION_RIFLE_COMPATIBILITY
                    && RinProfile::SERVICE_CARBINE_COMPATIBILITY
                        < MiraProfile::RUNE_STAFF_COMPATIBILITY
                    && RinProfile::SERVICE_CARBINE_COMPATIBILITY
                        < TessaProfile::GRENADE_MORTAR_COMPATIBILITY
                    && RinProfile::SERVICE_CARBINE_COMPATIBILITY
                        < JaeProfile::GAUNTLET_COMPATIBILITY
                    && RinProfile::PULSE_RADIUS < 2.8
            );
        }
    }

    #[test]
    fn burst_emits_three_moderate_energy_projectiles() {
        let mut rin = GeneralistCombat::new();
        let mut combat = CombatWorld::new(CollisionWorld::new());
        for _ in 0..8 {
            rin.tick(
                &mut combat,
                Vec2::ZERO,
                Vec2::new(5.0, 0.0),
                GeneralistInput {
                    fire: true,
                    ..Default::default()
                },
                source(),
            );
        }
        assert_eq!(combat.projectile_count(), 3);
        assert!(rin.energy() < 100.0);
    }

    #[test]
    fn compact_pulse_hits_close_target_and_uses_energy_cooldown() {
        let mut rin = GeneralistCombat::new();
        let mut combat = CombatWorld::new(CollisionWorld::new());
        combat.insert_target(CombatTarget {
            damage: DamageTarget::new(EntityId(2), Team::Enemy),
            body: Aabb::new(Vec2::new(1.0, -1.0), Vec2::new(2.0, 1.0)),
        });
        rin.tick(
            &mut combat,
            Vec2::ZERO,
            Vec2::new(5.0, 0.0),
            GeneralistInput {
                fire: false,
                special_pressed: true,
            },
            source(),
        );
        combat.step(1.0 / 60.0);
        assert_eq!(combat.events().len(), 1);
        assert!(combat.events()[0].final_amount <= 16);
        assert!(rin.energy() <= 80.0);
        assert_eq!(rin.special_cooldown(), 45);
    }
}
