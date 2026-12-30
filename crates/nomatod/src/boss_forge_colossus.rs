use std::error::Error;
use std::fmt;

use syringa_p::physics::{Aabb, Vec2};
use syringa_p::platform::PlatformWorld;

use crate::combat::{CombatTarget, CombatWorld, DamagePacket, DamageRejection, EntityId};
use crate::content::{DamageType, Enemy, Id};
use crate::enemy_actor::{EnemyActor, EnemyBehavior};
use crate::enemy_ai::{AiEvent, AiParameters, AiState};
use crate::health::DamageOutcome;

const REWARD_ID: &str = "artifact.adaptive_core";
const SHELL_TICKS: u16 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeColossusError(pub String);

impl fmt::Display for ForgeColossusError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for ForgeColossusError {}

#[derive(Debug, Clone)]
pub struct ForgeShell {
    pub body: Aabb,
    pub velocity: Vec2,
    pub remaining_ticks: u16,
    pub rebounds_remaining: u8,
    damage: DamagePacket,
}

#[derive(Debug, Clone)]
pub struct ForgeColossus {
    definition: Enemy,
    position: Vec2,
    actor: EnemyActor,
    active: bool,
    reward: Option<Id>,
    shells: Vec<ForgeShell>,
    vulnerable_ticks: u16,
}

impl ForgeColossus {
    pub fn load_embedded(entity_id: EntityId, position: Vec2) -> Result<Self, ForgeColossusError> {
        let definition: Enemy =
            serde_json::from_str(include_str!("../content/boss_forge_colossus.json"))
                .map_err(|error| ForgeColossusError(format!("Forge Colossus JSON: {error}")))?;
        if !definition.boss
            || definition.attacks.len() != 1
            || definition.appearance.shapes.is_empty()
            || !definition.health.is_finite()
            || definition.health <= 0.0
        {
            return Err(ForgeColossusError(
                "invalid Forge Colossus definition".to_owned(),
            ));
        }
        let actor = spawn_actor(&definition, entity_id, position)?;
        Ok(Self {
            definition,
            position,
            actor,
            active: false,
            reward: None,
            shells: Vec::new(),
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
        self.vulnerable_ticks = self.vulnerable_ticks.saturating_sub(1);
        let phase = self.phase();
        let events =
            self.actor
                .step_with_attacks(world, combat, target, target_alive, fixed_dt, phase == 0);
        for event in events {
            if let AiEvent::Attack { origin, damage, .. } = event {
                match phase {
                    1 => {
                        for (index, horizontal) in [-5.0, 0.0, 5.0].into_iter().enumerate() {
                            self.shells.push(ForgeShell {
                                body: Aabb::from_center(*origin, Vec2::new(0.2, 0.2)),
                                velocity: Vec2::new(horizontal, 8.0 + index as f32),
                                remaining_ticks: SHELL_TICKS,
                                rebounds_remaining: 1,
                                damage: *damage,
                            });
                        }
                    }
                    2 => {
                        for offset in [(-2.0, 0.0), (-1.0, 1.5), (0.0, 2.0), (1.0, 1.5), (2.0, 0.0)]
                        {
                            combat.spawn_area(
                                Vec2::new(origin.x + offset.0, origin.y + offset.1),
                                1.0,
                                *damage,
                            );
                        }
                        self.vulnerable_ticks = 20;
                    }
                    _ => {}
                }
            }
        }
        Self::step_shells(&mut self.shells, world, combat, fixed_dt);
        events
    }

    fn step_shells(
        shells: &mut Vec<ForgeShell>,
        world: &PlatformWorld,
        combat: &mut CombatWorld,
        fixed_dt: f32,
    ) {
        for shell in shells.iter_mut() {
            shell.velocity.y = (shell.velocity.y - 22.0 * fixed_dt).max(-20.0);
            let movement = world
                .collision()
                .move_body(shell.body, shell.velocity * fixed_dt);
            shell.body = movement.body;
            shell.remaining_ticks = shell.remaining_ticks.saturating_sub(1);
            if !movement.contacts.is_empty() {
                if shell.rebounds_remaining > 0 {
                    shell.rebounds_remaining -= 1;
                    shell.velocity.x = -shell.velocity.x * 0.8;
                    shell.velocity.y = 8.0;
                } else {
                    combat.spawn_area(center(shell.body), 1.6, shell.damage);
                    shell.remaining_ticks = 0;
                }
            }
            if shell.remaining_ticks == 0 && movement.contacts.is_empty() {
                combat.spawn_area(center(shell.body), 1.6, shell.damage);
            }
        }
        shells.retain(|shell| shell.remaining_ticks > 0);
    }

    pub fn apply_damage(
        &mut self,
        mut packet: DamagePacket,
    ) -> Result<DamageOutcome, DamageRejection> {
        packet.base_amount *= if packet.kind == self.preferred_damage() {
            1.5
        } else {
            0.75
        };
        if self.phase() == 2 && self.vulnerable_ticks > 0 {
            packet.base_amount *= 1.25;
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

    pub fn reset(&mut self) -> Result<(), ForgeColossusError> {
        self.actor = spawn_actor(&self.definition, self.actor.ai().id(), self.position)?;
        self.active = false;
        self.reward = None;
        self.shells.clear();
        self.vulnerable_ticks = 0;
        Ok(())
    }

    pub fn phase(&self) -> u8 {
        let health = self.actor.ai().health();
        let ratio = health.current as f32 / health.maximum as f32;
        if ratio > 2.0 / 3.0 {
            0
        } else if ratio > 1.0 / 3.0 {
            1
        } else {
            2
        }
    }

    pub fn preferred_damage(&self) -> DamageType {
        match self.phase() {
            0 => DamageType::Arcane,
            1 => DamageType::Electric,
            2 => DamageType::Explosive,
            _ => DamageType::Energy,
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

    pub fn shells(&self) -> &[ForgeShell] {
        &self.shells
    }

    pub fn vulnerable_ticks(&self) -> u16 {
        self.vulnerable_ticks
    }

    pub fn take_reward(&mut self) -> Option<Id> {
        self.reward.take()
    }
}

fn spawn_actor(
    definition: &Enemy,
    entity_id: EntityId,
    position: Vec2,
) -> Result<EnemyActor, ForgeColossusError> {
    let attack = definition.attacks[0].clone();
    let ai = AiParameters {
        detection_range: 20.0,
        field_of_view_degrees: 360.0,
        telegraph_ticks: 24,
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
        Aabb::from_center(position, Vec2::new(0.9, 0.7)),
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

    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn world() -> PlatformWorld {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-30.0, 0.0), Vec2::new(30.0, 1.0)));
        world
    }

    fn target(x: f32) -> CombatTarget {
        CombatTarget {
            damage: DamageTarget::new(EntityId(1), Team::Player),
            body: Aabb::new(Vec2::new(x, 1.0), Vec2::new(x + 1.0, 3.0)),
        }
    }

    fn packet(kind: DamageType, amount: f32) -> DamagePacket {
        DamagePacket::new(
            DamageSource {
                entity: EntityId(1),
                team: Team::Player,
            },
            kind,
            amount,
        )
    }

    fn engaged_boss() -> ForgeColossus {
        let mut boss = ForgeColossus::load_embedded(EntityId(400), Vec2::new(0.0, 1.71)).unwrap();
        boss.engage();
        boss
    }

    #[test]
    fn definition_matches_level_four_artifact_budget() {
        let boss = engaged_boss();
        assert_eq!(boss.actor().ai().health().maximum, 320);
        let artifacts = crate::content::ArtifactCatalog::load_embedded().unwrap();
        assert!(artifacts.power_budget(4) > artifacts.power_budget(3));
        assert!(artifacts.level_rewards[&4].contains(&Id("artifact.adaptive_core".to_owned())));
    }

    #[test]
    fn phases_change_preferred_specializations_without_immunity() {
        let mut boss = engaged_boss();
        boss.apply_damage(packet(DamageType::Arcane, 40.0)).unwrap();
        assert_eq!(boss.actor().ai().health().current, 260);
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        for _ in 0..3 {
            boss.step(&world, &mut combat, target(30.0), false, DT);
        }
        boss.apply_damage(packet(DamageType::Kinetic, 40.0))
            .unwrap();
        assert_eq!(boss.actor().ai().health().current, 230);
        for _ in 0..3 {
            boss.step(&world, &mut combat, target(30.0), false, DT);
        }

        boss.apply_damage(packet(DamageType::Arcane, 40.0)).unwrap();
        assert_eq!(boss.phase(), 1);
        assert_eq!(boss.preferred_damage(), DamageType::Electric);
        for _ in 0..3 {
            boss.step(&world, &mut combat, target(30.0), false, DT);
        }
        boss.apply_damage(packet(DamageType::Electric, 40.0))
            .unwrap();
        assert_eq!(boss.actor().ai().health().current, 110);
        for _ in 0..3 {
            boss.step(&world, &mut combat, target(30.0), false, DT);
        }

        boss.apply_damage(packet(DamageType::Electric, 20.0))
            .unwrap();
        assert_eq!(boss.phase(), 2);
        assert_eq!(boss.preferred_damage(), DamageType::Explosive);
        for _ in 0..3 {
            boss.step(&world, &mut combat, target(30.0), false, DT);
        }
        boss.apply_damage(packet(DamageType::Explosive, 20.0))
            .unwrap();
        assert_eq!(boss.actor().ai().health().current, 50);
    }

    #[test]
    fn rebound_volley_radial_burst_reward_and_reset_are_deterministic() {
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut boss = engaged_boss();
        boss.apply_damage(packet(DamageType::Arcane, 120.0))
            .unwrap();
        assert_eq!(boss.phase(), 1);
        for _ in 0..45 {
            boss.step(&world, &mut combat, target(2.0), true, DT);
        }
        assert_eq!(boss.shells().len(), 3);
        let mut saw_rebound = false;
        for _ in 0..120 {
            boss.step(&world, &mut combat, target(2.0), true, DT);
            saw_rebound |= boss
                .shells()
                .iter()
                .any(|shell| shell.rebounds_remaining == 0);
        }
        assert!(saw_rebound);
        assert!(combat.area_count() >= 3);

        let mut final_boss = engaged_boss();
        final_boss
            .apply_damage(packet(DamageType::Arcane, 160.0))
            .unwrap();
        assert_eq!(final_boss.phase(), 2);
        for _ in 0..45 {
            final_boss.step(&world, &mut combat, target(2.0), true, DT);
        }
        assert!(final_boss.vulnerable_ticks() > 0);
        let health = final_boss.actor().ai().health().current;
        final_boss
            .apply_damage(packet(DamageType::Explosive, 20.0))
            .unwrap();
        assert_eq!(final_boss.actor().ai().health().current, health - 38);
        for _ in 0..3 {
            final_boss.step(&world, &mut combat, target(2.0), true, DT);
        }
        final_boss
            .apply_damage(packet(DamageType::Explosive, 100.0))
            .unwrap();
        assert!(final_boss.defeated());
        assert_eq!(final_boss.take_reward().unwrap().0, REWARD_ID);
        assert!(final_boss.take_reward().is_none());
        final_boss.reset().unwrap();
        assert!(!final_boss.active());
        assert_eq!(final_boss.actor().ai().health().current, 320);
        assert_eq!(final_boss.phase(), 0);
        assert!(final_boss.shells().is_empty());
    }
}
