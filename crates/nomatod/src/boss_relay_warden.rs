use std::error::Error;
use std::fmt;

use syringa_p::physics::{Aabb, Vec2};
use syringa_p::platform::PlatformWorld;

use crate::combat::{CombatTarget, CombatWorld, DamagePacket, DamageRejection, EntityId};
use crate::content::{Enemy, Id};
use crate::enemy_actor::{EnemyActor, EnemyBehavior};
use crate::enemy_ai::{AiEvent, AiParameters, AiState};
use crate::health::DamageOutcome;

const REWARD_ID: &str = "artifact.echo_coil";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BossError(pub String);

impl fmt::Display for BossError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for BossError {}

#[derive(Debug, Clone)]
pub struct OptionalBoss {
    definition: Enemy,
    position: Vec2,
    actor: EnemyActor,
    active: bool,
    reward: Option<Id>,
    dash_remaining: u16,
    dash_direction: f32,
    vulnerable_ticks: u16,
}

impl OptionalBoss {
    pub fn load_embedded(entity_id: EntityId, position: Vec2) -> Result<Self, BossError> {
        let definition: Enemy =
            serde_json::from_str(include_str!("../content/boss_relay_warden.json"))
                .map_err(|error| BossError(format!("Relay Warden JSON: {error}")))?;
        if !definition.boss
            || definition.attacks.len() != 1
            || definition.appearance.shapes.is_empty()
            || !definition.health.is_finite()
            || definition.health <= 0.0
        {
            return Err(BossError("invalid Relay Warden definition".to_owned()));
        }
        let actor = spawn_actor(&definition, entity_id, position)?;
        Ok(Self {
            definition,
            position,
            actor,
            active: false,
            reward: None,
            dash_remaining: 0,
            dash_direction: 1.0,
            vulnerable_ticks: 0,
        })
    }

    pub fn engage(&mut self) {
        if self.actor.ai().state() != AiState::Dead {
            self.active = true;
        }
    }

    pub fn step(
        &mut self,
        world: &PlatformWorld,
        combat: &mut CombatWorld,
        target: CombatTarget,
        target_alive: bool,
        fixed_dt: f32,
    ) -> &[AiEvent] {
        if !self.active {
            return &[];
        }
        let enemy_position = center(self.actor.body());
        let target_position = center(target.body);
        if self.phase() == 0
            && self.actor.ai().state() == AiState::Telegraph
            && self.actor.ai().state_ticks() <= 1
        {
            self.dash_remaining = 12;
            self.dash_direction = (target_position.x - enemy_position.x).signum();
        }
        if self.dash_remaining > 0 {
            self.dash_remaining -= 1;
            self.actor.character_mut().velocity.x = self.dash_direction * 10.0;
        }
        self.vulnerable_ticks = self.vulnerable_ticks.saturating_sub(1);
        let phase = self.phase();
        let events =
            self.actor
                .step_with_attacks(world, combat, target, target_alive, fixed_dt, phase == 0);
        for event in events {
            if let AiEvent::Attack { origin, damage, .. } = event {
                match phase {
                    1 => {
                        for offset in [(-1.5, 0.0), (1.5, 0.0), (0.0, -1.5), (0.0, 1.5)] {
                            combat.spawn_area(
                                Vec2::new(origin.x + offset.0, origin.y + offset.1),
                                1.0,
                                *damage,
                            );
                        }
                    }
                    2 => {
                        for offset in [-2.0, 0.0, 2.0] {
                            combat.spawn_area(Vec2::new(origin.x + offset, origin.y), 1.1, *damage);
                        }
                        self.vulnerable_ticks = 24;
                    }
                    _ => {}
                }
            }
        }
        events
    }

    pub fn apply_damage(
        &mut self,
        mut packet: DamagePacket,
    ) -> Result<DamageOutcome, DamageRejection> {
        if self.phase() == 2 && self.vulnerable_ticks > 0 {
            packet.base_amount *= 1.5;
        }
        let outcome = self.actor.apply_damage(packet)?;
        if outcome == DamageOutcome::Died {
            self.active = false;
            if self.reward.is_none() {
                self.reward = Some(Id(REWARD_ID.to_owned()));
            }
        }
        Ok(outcome)
    }

    pub fn reset(&mut self) -> Result<(), BossError> {
        self.actor = spawn_actor(&self.definition, self.actor.ai().id(), self.position)?;
        self.active = false;
        self.reward = None;
        self.dash_remaining = 0;
        self.dash_direction = 1.0;
        self.vulnerable_ticks = 0;
        Ok(())
    }

    pub fn phase(&self) -> u8 {
        let health = self.actor.ai().health();
        let ratio = health.current as f32 / health.maximum as f32;
        if ratio > 0.6 {
            0
        } else if ratio > 0.3 {
            1
        } else {
            2
        }
    }

    pub fn actor(&self) -> &EnemyActor {
        &self.actor
    }

    pub fn active(&self) -> bool {
        self.active
    }

    pub fn defeated(&self) -> bool {
        self.actor.ai().state() == AiState::Dead
    }

    pub fn vulnerable_ticks(&self) -> u16 {
        self.vulnerable_ticks
    }

    pub fn dash_ticks_remaining(&self) -> u16 {
        self.dash_remaining
    }

    pub fn take_reward(&mut self) -> Option<Id> {
        self.reward.take()
    }
}

fn spawn_actor(
    definition: &Enemy,
    entity_id: EntityId,
    position: Vec2,
) -> Result<EnemyActor, BossError> {
    let attack = definition.attacks[0].clone();
    let ai = AiParameters {
        detection_range: 20.0,
        field_of_view_degrees: 360.0,
        telegraph_ticks: 18,
        attack_ticks: 4,
        recover_ticks: attack.cooldown_ticks as u16,
        invulnerability_ticks: 2,
        ..AiParameters::default()
    };
    let behavior = EnemyBehavior {
        movement: definition.movement.clone(),
        attack,
        patrol_radius: 2.0,
        gravity: 35.0,
        max_fall_speed: 20.0,
    };
    Ok(EnemyActor::new(
        entity_id,
        Aabb::from_center(position, Vec2::new(0.8, 0.6)),
        definition.health.round() as u32,
        ai,
        behavior,
    ))
}

fn center(body: Aabb) -> Vec2 {
    Vec2::new(
        (body.min.x + body.max.x) * 0.5,
        (body.min.y + body.max.y) * 0.5,
    )
}

#[cfg(test)]
mod tests {
    use crate::combat::{DamageSource, DamageTarget, Team};
    use crate::content::DamageType;

    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn world() -> PlatformWorld {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-20.0, 0.0), Vec2::new(20.0, 1.0)));
        world
    }

    fn target(x: f32, y: f32) -> CombatTarget {
        CombatTarget {
            damage: DamageTarget::new(EntityId(1), Team::Player),
            body: Aabb::new(Vec2::new(x, y), Vec2::new(x + 1.0, y + 2.0)),
        }
    }

    fn packet(amount: f32) -> DamagePacket {
        DamagePacket::new(
            DamageSource {
                entity: EntityId(1),
                team: Team::Player,
            },
            DamageType::Kinetic,
            amount,
        )
    }

    #[test]
    fn boss_changes_attacks_at_sixty_and_thirty_percent_health() {
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut boss = OptionalBoss::load_embedded(EntityId(60), Vec2::new(0.0, 1.61)).unwrap();
        boss.engage();
        boss.step(&world, &mut combat, target(1.5, 1.0), true, DT);
        boss.step(&world, &mut combat, target(1.5, 1.0), true, DT);
        assert!(boss.actor().character().velocity.x > 7.0);
        assert_eq!(boss.phase(), 0);
        boss.apply_damage(packet(80.0)).unwrap();
        assert_eq!(boss.phase(), 1);
        for _ in 0..30 {
            boss.step(&world, &mut combat, target(1.5, 1.0), true, DT);
        }
        assert_eq!(combat.area_count(), 4);
        for _ in 0..3 {
            boss.step(&world, &mut combat, target(30.0, 1.0), false, DT);
        }
        boss.apply_damage(packet(60.0)).unwrap();
        assert_eq!(boss.phase(), 2);
        for _ in 0..40 {
            boss.step(&world, &mut combat, target(1.5, 1.0), true, DT);
        }
        assert_eq!(combat.area_count(), 7);
        assert!(boss.vulnerable_ticks() > 0);
        let health = boss.actor().ai().health().current;
        boss.apply_damage(packet(20.0)).unwrap();
        assert_eq!(boss.actor().ai().health().current, health - 30);
    }

    #[test]
    fn reward_is_granted_once_and_reset_restores_the_fight() {
        let mut boss = OptionalBoss::load_embedded(EntityId(61), Vec2::ZERO).unwrap();
        boss.engage();
        assert!(boss.take_reward().is_none());
        boss.apply_damage(packet(200.0)).unwrap();
        assert!(boss.defeated());
        assert_eq!(boss.take_reward().unwrap().0, REWARD_ID);
        assert!(boss.take_reward().is_none());
        boss.reset().unwrap();
        assert!(!boss.active());
        assert_eq!(boss.actor().ai().health().current, 180);
        assert_eq!(boss.phase(), 0);
        assert!(boss.take_reward().is_none());
    }
}
