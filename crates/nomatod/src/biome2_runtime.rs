use syringa_p::graphics::vector::Scene;
use syringa_p::physics::Vec2;

use crate::biome2_enemies::{Biome2Enemy, Biome2EnemyCatalog, Biome2EnemyError, Biome2EnemyKind};
use crate::biome2_visual::Biome2Visual;
use crate::boss_relay_warden::OptionalBoss;
use crate::boss_relay_warden_visual::RelayWardenVisual;
use crate::combat::{CombatTarget, CombatWorld, DamageTarget, EntityId, Team};
use crate::content::{Id, InteractiveKind, Level};
use crate::interactions::InteractionEvent;
use crate::level_runtime::CompiledLevel;

#[derive(Debug, Clone)]
struct ScheduledSpawn {
    kind: Biome2EnemyKind,
    position: Vec2,
    first_tick: u64,
}

#[derive(Debug, Clone)]
pub struct Biome2Encounter {
    level: Level,
    catalog: Biome2EnemyCatalog,
    compiled: CompiledLevel,
    combat: CombatWorld,
    pending: Vec<ScheduledSpawn>,
    enemies: Vec<Biome2Enemy>,
    visuals: Vec<Biome2Visual>,
    boss: Option<OptionalBoss>,
    boss_visual: RelayWardenVisual,
    boss_rewards: Vec<Id>,
    evacuated: bool,
    ticks: u64,
    next_entity: u64,
}

impl Biome2Encounter {
    pub fn from_level(
        level: &Level,
        catalog: Biome2EnemyCatalog,
    ) -> Result<Self, Biome2EnemyError> {
        let compiled =
            CompiledLevel::compile(level).map_err(|error| Biome2EnemyError(error.to_string()))?;
        let mut pending = Vec::new();
        for spawn in &level.spawns {
            let Some(kind) = Biome2EnemyKind::from_id(&spawn.enemy_id) else {
                continue;
            };
            if spawn.count != 1 {
                return Err(Biome2EnemyError(format!(
                    "{}: biome 2 encounter expects one actor per spawn record",
                    spawn.enemy_id.0
                )));
            }
            pending.push(ScheduledSpawn {
                kind,
                position: Vec2::new(spawn.position.x, spawn.position.y),
                first_tick: spawn.first_tick,
            });
        }
        pending.sort_by_key(|spawn| spawn.first_tick);
        let boss_zone = level
            .interactives
            .iter()
            .find_map(|interactive| match &interactive.kind {
                InteractiveKind::BossZone { boss_id } if boss_id.0 == "enemy.boss_relay_warden" => {
                    Some(&interactive.zone.bounds)
                }
                _ => None,
            });
        let boss = boss_zone
            .map(|zone| {
                OptionalBoss::load_embedded(
                    EntityId(100),
                    Vec2::new((zone.min.x + zone.max.x) * 0.5, zone.min.y + 0.61),
                )
                .map_err(|error| Biome2EnemyError(error.to_string()))
            })
            .transpose()?;
        let combat = CombatWorld::new(compiled.platform.collision().clone());
        let mut encounter = Self {
            level: level.clone(),
            catalog,
            compiled,
            combat,
            pending,
            enemies: Vec::new(),
            visuals: Vec::new(),
            boss,
            boss_visual: RelayWardenVisual::default(),
            boss_rewards: Vec::new(),
            evacuated: false,
            ticks: 0,
            next_entity: 200,
        };
        encounter.spawn_due()?;
        Ok(encounter)
    }

    pub fn step(
        &mut self,
        target: CombatTarget,
        target_alive: bool,
        fixed_dt: f32,
    ) -> Result<(), Biome2EnemyError> {
        self.ticks = self.ticks.saturating_add(1);
        self.spawn_due()?;
        for enemy in &mut self.enemies {
            enemy.step(
                &self.compiled.platform,
                &mut self.combat,
                target,
                target_alive,
                fixed_dt,
            );
        }
        Ok(())
    }

    pub fn step_with_combat(
        &mut self,
        combat: &mut CombatWorld,
        target: CombatTarget,
        target_alive: bool,
        fixed_dt: f32,
    ) -> Result<(), Biome2EnemyError> {
        self.ticks = self.ticks.saturating_add(1);
        self.spawn_due()?;
        for enemy in &mut self.enemies {
            enemy.step(
                &self.compiled.platform,
                combat,
                target,
                target_alive,
                fixed_dt,
            );
        }
        Ok(())
    }

    pub fn step_level(
        &mut self,
        target: CombatTarget,
        target_alive: bool,
        fixed_dt: f32,
    ) -> Result<(), Biome2EnemyError> {
        let mut combat = self.combat.clone();
        let result = self.step_level_with_combat(&mut combat, target, target_alive, fixed_dt);
        self.combat = combat;
        result
    }

    pub fn step_level_with_combat(
        &mut self,
        combat: &mut CombatWorld,
        target: CombatTarget,
        target_alive: bool,
        fixed_dt: f32,
    ) -> Result<(), Biome2EnemyError> {
        let events = self
            .compiled
            .interactions
            .step(
                &mut self.compiled.platform,
                target.body,
                target_alive,
                false,
            )
            .to_vec();
        for event in events {
            match event {
                InteractionEvent::BossEntered { boss_id, .. }
                    if boss_id.0 == "enemy.boss_relay_warden" =>
                {
                    if let Some(boss) = &mut self.boss {
                        boss.engage();
                    }
                }
                InteractionEvent::Evacuated(_) => self.evacuated = true,
                _ => {}
            }
        }
        if self.evacuated || !target_alive {
            return Ok(());
        }
        if let Some(boss) = &self.boss {
            if boss.active() && !boss.defeated() {
                combat.insert_target(CombatTarget {
                    damage: DamageTarget::new(boss.actor().ai().id(), Team::Enemy),
                    body: boss.actor().body(),
                });
            }
        }
        self.step_with_combat(combat, target, target_alive, fixed_dt)?;
        if let Some(boss) = &mut self.boss {
            boss.step(
                &self.compiled.platform,
                combat,
                target,
                target_alive,
                fixed_dt,
            );
            if boss.defeated() {
                combat.remove_target(boss.actor().ai().id());
            }
            if let Some(reward) = boss.take_reward() {
                self.boss_rewards.push(reward);
            }
        }
        Ok(())
    }

    pub fn retry(&mut self) -> Result<(), Biome2EnemyError> {
        *self = Self::from_level(&self.level, self.catalog.clone())?;
        Ok(())
    }

    pub fn draw(&mut self, scene: &mut Scene) {
        for (enemy, visual) in self.enemies.iter().zip(&mut self.visuals) {
            visual.step();
            visual.draw(scene, enemy);
        }
        if let Some(boss) = &self.boss {
            self.boss_visual.step();
            self.boss_visual.draw(scene, boss);
        }
    }

    pub fn enemies(&self) -> &[Biome2Enemy] {
        &self.enemies
    }

    pub fn enemy(&self, kind: Biome2EnemyKind) -> Option<&Biome2Enemy> {
        self.enemies.iter().find(|enemy| enemy.kind() == kind)
    }

    pub fn enemy_mut(&mut self, kind: Biome2EnemyKind) -> Option<&mut Biome2Enemy> {
        self.enemies.iter_mut().find(|enemy| enemy.kind() == kind)
    }

    pub fn enemy_by_entity_mut(&mut self, id: EntityId) -> Option<&mut Biome2Enemy> {
        self.enemies
            .iter_mut()
            .find(|enemy| enemy.actor().ai().id() == id)
    }

    pub fn boss(&self) -> Option<&OptionalBoss> {
        self.boss.as_ref()
    }

    pub fn boss_mut(&mut self) -> Option<&mut OptionalBoss> {
        self.boss.as_mut()
    }

    pub fn boss_rewards(&self) -> &[Id] {
        &self.boss_rewards
    }

    pub fn evacuated(&self) -> bool {
        self.evacuated
    }

    pub fn combat(&self) -> &CombatWorld {
        &self.combat
    }

    pub fn combat_mut(&mut self) -> &mut CombatWorld {
        &mut self.combat
    }

    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    fn spawn_due(&mut self) -> Result<(), Biome2EnemyError> {
        let due: Vec<_> = self
            .pending
            .iter()
            .filter(|spawn| spawn.first_tick <= self.ticks)
            .cloned()
            .collect();
        self.pending.retain(|spawn| spawn.first_tick > self.ticks);
        for spawn in due {
            let enemy =
                self.catalog
                    .spawn(spawn.kind, EntityId(self.next_entity), spawn.position)?;
            self.next_entity = self.next_entity.saturating_add(1);
            self.enemies.push(enemy);
            self.visuals.push(Biome2Visual::new(spawn.kind));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use syringa_p::physics::Aabb;

    use crate::combat::{DamagePacket, DamageSource};
    use crate::content::DamageType;

    use super::*;

    fn target(x: f32) -> CombatTarget {
        CombatTarget {
            damage: DamageTarget::new(EntityId(1), Team::Player),
            body: Aabb::new(Vec2::new(x, 1.0), Vec2::new(x + 0.85, 2.9)),
        }
    }

    #[test]
    fn boss_branch_grants_reward_and_retry_restores_the_attempt() {
        let level: Level =
            serde_json::from_str(include_str!("../content/biome2_level.json")).unwrap();
        let mut encounter =
            Biome2Encounter::from_level(&level, Biome2EnemyCatalog::load_embedded().unwrap())
                .unwrap();
        encounter
            .step_level(target(17.2), true, 1.0 / 60.0)
            .unwrap();
        assert!(encounter.boss().unwrap().active());
        encounter
            .boss_mut()
            .unwrap()
            .apply_damage(DamagePacket::new(
                DamageSource {
                    entity: EntityId(1),
                    team: Team::Player,
                },
                DamageType::Kinetic,
                200.0,
            ))
            .unwrap();
        encounter
            .step_level(target(17.2), true, 1.0 / 60.0)
            .unwrap();
        assert_eq!(encounter.boss_rewards()[0].0, "artifact.echo_coil");
        encounter.retry().unwrap();
        assert!(!encounter.boss().unwrap().active());
        assert_eq!(encounter.boss().unwrap().actor().ai().health().current, 180);
        assert!(encounter.boss_rewards().is_empty());
        assert_eq!(encounter.combat().area_count(), 0);
        encounter
            .step_level(target(21.1), true, 1.0 / 60.0)
            .unwrap();
        assert!(encounter.evacuated());
        assert!(!encounter.boss().unwrap().active());
    }
}
