use syringa_p::physics::Vec2;

use crate::combat::{CombatWorld, DamagePacket, DamageSource};
use crate::content::{DamageType, GaitStyle, MovementProfile};
use crate::movement::MovementParameters;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MiraProfile;

impl MiraProfile {
    pub const MAXIMUM_HEALTH: u32 = 85;
    pub const RUNE_STAFF_COMPATIBILITY: f32 = 1.20;

    pub fn movement_profile() -> MovementProfile {
        MovementProfile {
            run_speed: 7.2,
            ground_acceleration: 42.0,
            air_control: 0.90,
            jump_speed: 13.2,
            gait: GaitStyle::Graceful,
        }
    }

    pub fn movement_parameters() -> MovementParameters {
        MovementParameters::from_profile(&Self::movement_profile())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MageInput {
    pub fire_pressed: bool,
    pub special_pressed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MageEvent {
    GuidedLaunched,
    GuidedDetonated {
        position: Vec2,
    },
    AreaTelegraphed {
        center: Vec2,
        radius: f32,
        ticks: u32,
    },
    AreaDetonated {
        center: Vec2,
        radius: f32,
    },
}

#[derive(Debug, Clone)]
struct GuidedBolt {
    position: Vec2,
    velocity: Vec2,
    lifetime: u32,
    damage: DamagePacket,
}

#[derive(Debug, Clone)]
pub struct MageCombat {
    resonance: f32,
    fire_cooldown: u32,
    special_cooldown: u32,
    guided: Option<GuidedBolt>,
    pending_area: Option<(Vec2, u32)>,
}

impl MageCombat {
    pub const MAX_RESONANCE: f32 = 100.0;
    pub const GUIDED_COST: f32 = 10.0;
    pub const AREA_COST: f32 = 35.0;
    pub const AREA_RADIUS: f32 = 3.0;
    pub const AREA_TELEGRAPH_TICKS: u32 = 12;
    pub const SPECIAL_COOLDOWN: u32 = 60;

    pub fn new() -> Self {
        Self {
            resonance: Self::MAX_RESONANCE,
            fire_cooldown: 0,
            special_cooldown: 0,
            guided: None,
            pending_area: None,
        }
    }

    pub fn tick(
        &mut self,
        combat: &mut CombatWorld,
        caster: Vec2,
        target: Vec2,
        input: MageInput,
        source: DamageSource,
    ) -> Vec<MageEvent> {
        self.fire_cooldown = self.fire_cooldown.saturating_sub(1);
        self.special_cooldown = self.special_cooldown.saturating_sub(1);
        self.resonance = (self.resonance + 0.12).min(Self::MAX_RESONANCE);
        let mut events = Vec::new();
        if input.fire_pressed
            && self.fire_cooldown == 0
            && self.guided.is_none()
            && self.resonance >= Self::GUIDED_COST
        {
            let mut damage = DamagePacket::new(source, DamageType::Arcane, 18.0);
            damage.specialization_multiplier = MiraProfile::RUNE_STAFF_COMPATIBILITY;
            self.guided = Some(GuidedBolt {
                position: caster,
                velocity: normalized(target - caster) * 8.0,
                lifetime: 180,
                damage,
            });
            self.resonance -= Self::GUIDED_COST;
            self.fire_cooldown = 8;
            events.push(MageEvent::GuidedLaunched);
        }
        if input.special_pressed
            && self.special_cooldown == 0
            && self.pending_area.is_none()
            && self.resonance >= Self::AREA_COST
        {
            self.pending_area = Some((target, Self::AREA_TELEGRAPH_TICKS));
            self.resonance -= Self::AREA_COST;
            self.special_cooldown = Self::SPECIAL_COOLDOWN;
            events.push(MageEvent::AreaTelegraphed {
                center: target,
                radius: Self::AREA_RADIUS,
                ticks: Self::AREA_TELEGRAPH_TICKS,
            });
        }

        let dt = 1.0 / 60.0;
        if let Some(guided) = &mut self.guided {
            let desired = normalized(target - guided.position) * 8.0;
            guided.velocity += (desired - guided.velocity) * 0.12;
            guided.position += guided.velocity * dt;
            guided.lifetime = guided.lifetime.saturating_sub(1);
            let delta = target - guided.position;
            let arrived = delta.x * delta.x + delta.y * delta.y <= 0.25;
            if arrived || guided.lifetime == 0 {
                combat.spawn_area(guided.position, 0.65, guided.damage);
                events.push(MageEvent::GuidedDetonated {
                    position: guided.position,
                });
                self.guided = None;
            }
        }
        if let Some((center, remaining)) = &mut self.pending_area {
            *remaining = remaining.saturating_sub(1);
            if *remaining == 0 {
                let mut damage = DamagePacket::new(source, DamageType::Arcane, 26.0);
                damage.specialization_multiplier = MiraProfile::RUNE_STAFF_COMPATIBILITY;
                combat.spawn_area(*center, Self::AREA_RADIUS, damage);
                events.push(MageEvent::AreaDetonated {
                    center: *center,
                    radius: Self::AREA_RADIUS,
                });
                self.pending_area = None;
            }
        }
        events
    }

    pub fn resonance(&self) -> f32 {
        self.resonance
    }

    pub fn special_cooldown(&self) -> u32 {
        self.special_cooldown
    }

    pub fn guided_position(&self) -> Option<Vec2> {
        self.guided.as_ref().map(|guided| guided.position)
    }
}

impl Default for MageCombat {
    fn default() -> Self {
        Self::new()
    }
}

fn normalized(vector: Vec2) -> Vec2 {
    let length = (vector.x * vector.x + vector.y * vector.y).sqrt();
    if length > f32::EPSILON && length.is_finite() {
        vector * length.recip()
    } else {
        Vec2::ZERO
    }
}

#[cfg(test)]
mod tests {
    use crate::combat::{CombatTarget, DamageTarget, EntityId, Team};
    use syringa_p::physics::{Aabb, CollisionWorld};

    use super::*;

    fn source() -> DamageSource {
        DamageSource {
            entity: EntityId(1),
            team: Team::Player,
        }
    }

    #[test]
    fn profile_matches_mira_design() {
        let profile = MiraProfile::movement_profile();
        assert_eq!(MiraProfile::MAXIMUM_HEALTH, 85);
        assert_eq!(profile.run_speed, 7.2);
        assert_eq!(profile.ground_acceleration, 42.0);
        assert_eq!(profile.air_control, 0.9);
        assert_eq!(profile.jump_speed, 13.2);
        assert_eq!(profile.gait, GaitStyle::Graceful);
    }

    #[test]
    fn area_telegraph_hits_group_and_enforces_resource_cooldown() {
        let mut mage = MageCombat::new();
        let mut combat = CombatWorld::new(CollisionWorld::new());
        for (id, x) in [(2, 5.0), (3, 6.0), (4, 12.0)] {
            combat.insert_target(CombatTarget {
                damage: DamageTarget::new(EntityId(id), Team::Enemy),
                body: Aabb::new(Vec2::new(x, 0.0), Vec2::new(x + 1.0, 2.0)),
            });
        }
        let events = mage.tick(
            &mut combat,
            Vec2::ZERO,
            Vec2::new(5.5, 1.0),
            MageInput {
                fire_pressed: false,
                special_pressed: true,
            },
            source(),
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, MageEvent::AreaTelegraphed { .. }))
        );
        assert_eq!(
            mage.resonance(),
            MageCombat::MAX_RESONANCE - MageCombat::AREA_COST
        );
        for _ in 0..12 {
            mage.tick(
                &mut combat,
                Vec2::ZERO,
                Vec2::new(5.5, 1.0),
                MageInput::default(),
                source(),
            );
        }
        combat.step(1.0 / 60.0);
        assert_eq!(combat.events().len(), 2);
        assert!(
            combat
                .events()
                .iter()
                .all(|event| event.kind == DamageType::Arcane)
        );
        assert!(mage.special_cooldown() > 0);
        let denied = mage.tick(
            &mut combat,
            Vec2::ZERO,
            Vec2::new(5.5, 1.0),
            MageInput {
                special_pressed: true,
                ..MageInput::default()
            },
            source(),
        );
        assert!(denied.is_empty());
    }

    #[test]
    fn guided_bolt_steers_to_updated_target_and_uses_shared_damage() {
        let mut mage = MageCombat::new();
        let mut combat = CombatWorld::new(CollisionWorld::new());
        combat.insert_target(CombatTarget {
            damage: DamageTarget::new(EntityId(2), Team::Enemy),
            body: Aabb::new(Vec2::new(5.0, 5.0), Vec2::new(6.0, 7.0)),
        });
        mage.tick(
            &mut combat,
            Vec2::ZERO,
            Vec2::new(4.0, 0.0),
            MageInput {
                fire_pressed: true,
                special_pressed: false,
            },
            source(),
        );
        let target = Vec2::new(5.5, 6.0);
        for _ in 0..180 {
            mage.tick(
                &mut combat,
                Vec2::ZERO,
                target,
                MageInput::default(),
                source(),
            );
            combat.step(1.0 / 60.0);
            if !combat.events().is_empty() {
                break;
            }
        }
        assert_eq!(combat.events().len(), 1);
        assert_eq!(combat.events()[0].kind, DamageType::Arcane);
        assert!(mage.guided_position().is_none());
    }
}
