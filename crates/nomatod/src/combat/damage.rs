use crate::content::DamageType;
use crate::health::{DamageOutcome, Health};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Team {
    Player,
    Ally,
    Enemy,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageSource {
    pub entity: EntityId,
    pub team: Team,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamagePacket {
    pub source: DamageSource,
    pub kind: DamageType,
    pub base_amount: f32,
    pub specialization_multiplier: f32,
    pub allow_self: bool,
    pub allow_friendly: bool,
}

impl DamagePacket {
    pub fn new(source: DamageSource, kind: DamageType, base_amount: f32) -> Self {
        Self {
            source,
            kind,
            base_amount,
            specialization_multiplier: 1.0,
            allow_self: false,
            allow_friendly: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamageResistances {
    multipliers: [f32; 5],
}

impl Default for DamageResistances {
    fn default() -> Self {
        Self {
            multipliers: [1.0; 5],
        }
    }
}

impl DamageResistances {
    pub fn set(&mut self, kind: DamageType, multiplier: f32) {
        self.multipliers[damage_index(kind)] = multiplier;
    }

    pub fn get(self, kind: DamageType) -> f32 {
        self.multipliers[damage_index(kind)]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamageTarget {
    pub entity: EntityId,
    pub team: Team,
    pub resistances: DamageResistances,
}

impl DamageTarget {
    pub fn new(entity: EntityId, team: Team) -> Self {
        Self {
            entity,
            team,
            resistances: DamageResistances::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitEvent {
    pub source: DamageSource,
    pub target: EntityId,
    pub kind: DamageType,
    pub raw_amount: f32,
    pub multiplier: f32,
    pub final_amount: u32,
}

impl HitEvent {
    pub fn apply(self, health: &mut Health) -> DamageOutcome {
        health.apply_damage(self.final_amount)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageRejection {
    SelfHit,
    FriendlyFire,
    InvalidAmount,
    ZeroDamage,
}

pub fn calculate_hit(
    packet: DamagePacket,
    target: DamageTarget,
) -> Result<HitEvent, DamageRejection> {
    if packet.source.entity == target.entity && !packet.allow_self {
        return Err(DamageRejection::SelfHit);
    }
    if packet.source.team == target.team && !packet.allow_friendly {
        return Err(DamageRejection::FriendlyFire);
    }
    let resistance = target.resistances.get(packet.kind);
    if !packet.base_amount.is_finite()
        || packet.base_amount <= 0.0
        || !packet.specialization_multiplier.is_finite()
        || packet.specialization_multiplier < 0.0
        || !resistance.is_finite()
        || resistance < 0.0
    {
        return Err(DamageRejection::InvalidAmount);
    }
    let multiplier = packet.specialization_multiplier * resistance;
    let scaled = packet.base_amount * multiplier;
    if !scaled.is_finite() {
        return Err(DamageRejection::InvalidAmount);
    }
    if scaled <= 0.0 {
        return Err(DamageRejection::ZeroDamage);
    }
    let final_amount = scaled.round().max(1.0).min(u32::MAX as f32) as u32;
    Ok(HitEvent {
        source: packet.source,
        target: target.entity,
        kind: packet.kind,
        raw_amount: packet.base_amount,
        multiplier,
        final_amount,
    })
}

fn damage_index(kind: DamageType) -> usize {
    match kind {
        DamageType::Kinetic => 0,
        DamageType::Energy => 1,
        DamageType::Explosive => 2,
        DamageType::Arcane => 3,
        DamageType::Electric => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> DamageSource {
        DamageSource {
            entity: EntityId(1),
            team: Team::Player,
        }
    }

    #[test]
    fn all_specializations_use_the_same_resistance_and_rounding_rules() {
        for kind in [
            DamageType::Kinetic,
            DamageType::Energy,
            DamageType::Explosive,
            DamageType::Arcane,
            DamageType::Electric,
        ] {
            let mut packet = DamagePacket::new(source(), kind, 100.0);
            packet.specialization_multiplier = 1.2;
            let mut target = DamageTarget::new(EntityId(2), Team::Enemy);
            target.resistances.set(kind, 0.5);
            let hit = calculate_hit(packet, target).unwrap();
            assert_eq!(hit.final_amount, 60);
            assert_eq!(hit.kind, kind);
            assert_eq!(hit.multiplier, 0.6);
        }
    }

    #[test]
    fn self_and_friendly_hits_require_explicit_permission() {
        let self_target = DamageTarget::new(EntityId(1), Team::Enemy);
        assert_eq!(
            calculate_hit(
                DamagePacket::new(source(), DamageType::Kinetic, 10.0),
                self_target
            ),
            Err(DamageRejection::SelfHit)
        );
        let friendly = DamageTarget::new(EntityId(2), Team::Player);
        assert_eq!(
            calculate_hit(
                DamagePacket::new(source(), DamageType::Kinetic, 10.0),
                friendly
            ),
            Err(DamageRejection::FriendlyFire)
        );
        let mut packet = DamagePacket::new(source(), DamageType::Explosive, 10.0);
        packet.allow_friendly = true;
        assert!(calculate_hit(packet, friendly).is_ok());
        packet.allow_self = true;
        assert!(calculate_hit(packet, self_target).is_ok());
    }

    #[test]
    fn invalid_and_zero_damage_are_rejected() {
        let target = DamageTarget::new(EntityId(2), Team::Enemy);
        for amount in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(
                calculate_hit(
                    DamagePacket::new(source(), DamageType::Energy, amount),
                    target
                ),
                Err(DamageRejection::InvalidAmount)
            );
        }
        let mut immune = target;
        immune.resistances.set(DamageType::Arcane, 0.0);
        assert_eq!(
            calculate_hit(
                DamagePacket::new(source(), DamageType::Arcane, 10.0),
                immune
            ),
            Err(DamageRejection::ZeroDamage)
        );
    }

    #[test]
    fn very_small_positive_hit_rounds_to_one() {
        let hit = calculate_hit(
            DamagePacket::new(source(), DamageType::Electric, 0.1),
            DamageTarget::new(EntityId(2), Team::Enemy),
        )
        .unwrap();
        assert_eq!(hit.final_amount, 1);
    }

    #[test]
    fn hit_event_uses_the_shared_health_rules() {
        let hit = calculate_hit(
            DamagePacket::new(source(), DamageType::Kinetic, 20.0),
            DamageTarget::new(EntityId(2), Team::Enemy),
        )
        .unwrap();
        let mut health = Health::new(100, 60);
        assert_eq!(
            hit.apply(&mut health),
            DamageOutcome::Applied { remaining: 80 }
        );
        assert_eq!(hit.apply(&mut health), DamageOutcome::Ignored);
    }
}
