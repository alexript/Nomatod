use syringa_p::graphics::vector::Scene;
use syringa_p::physics::Vec2;

use crate::biome4_enemies::{Biome4Enemy, Biome4EnemyCatalog, Biome4EnemyError, Biome4EnemyKind};
use crate::biome4_visual::Biome4Visual;
use crate::boss_forge_colossus::ForgeColossus;
use crate::boss_forge_colossus_visual::ForgeColossusVisual;
use crate::combat::{CombatTarget, CombatWorld, DamageTarget, EntityId, Team};
use crate::content::{Id, InteractiveKind, Level};
use crate::interactions::InteractionEvent;
use crate::level_runtime::CompiledLevel;

#[derive(Debug, Clone)]
struct ScheduledSpawn {
    kind: Biome4EnemyKind,
    position: Vec2,
    first_tick: u64,
}

#[derive(Debug, Clone)]
pub struct Biome4Encounter {
    level: Level,
    catalog: Biome4EnemyCatalog,
    compiled: CompiledLevel,
    combat: CombatWorld,
    pending: Vec<ScheduledSpawn>,
    enemies: Vec<Biome4Enemy>,
    visuals: Vec<Biome4Visual>,
    boss: Option<ForgeColossus>,
    boss_visual: ForgeColossusVisual,
    boss_rewards: Vec<Id>,
    collected_artifacts: Vec<Id>,
    evacuated: bool,
    ticks: u64,
    next_entity: u64,
}

impl Biome4Encounter {
    pub fn from_level(
        level: &Level,
        catalog: Biome4EnemyCatalog,
    ) -> Result<Self, Biome4EnemyError> {
        let compiled =
            CompiledLevel::compile(level).map_err(|error| Biome4EnemyError(error.to_string()))?;
        let mut pending = Vec::new();
        for spawn in &level.spawns {
            let Some(kind) = Biome4EnemyKind::from_id(&spawn.enemy_id) else {
                continue;
            };
            if spawn.count != 1 {
                return Err(Biome4EnemyError(format!(
                    "{}: biome 4 encounter expects one actor per spawn record",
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
                InteractiveKind::BossZone { boss_id }
                    if boss_id.0 == "enemy.boss_forge_colossus" =>
                {
                    Some(&interactive.zone.bounds)
                }
                _ => None,
            });
        let boss = boss_zone
            .map(|zone| {
                ForgeColossus::load_embedded(
                    EntityId(100),
                    Vec2::new((zone.min.x + zone.max.x) * 0.5, zone.min.y + 0.71),
                )
                .map_err(|error| Biome4EnemyError(error.to_string()))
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
            boss_visual: ForgeColossusVisual::default(),
            boss_rewards: Vec::new(),
            collected_artifacts: Vec::new(),
            evacuated: false,
            ticks: 0,
            next_entity: 400,
        };
        encounter.spawn_due()?;
        Ok(encounter)
    }

    pub fn step(
        &mut self,
        target: CombatTarget,
        target_alive: bool,
        fixed_dt: f32,
    ) -> Result<(), Biome4EnemyError> {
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
    ) -> Result<(), Biome4EnemyError> {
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
    ) -> Result<(), Biome4EnemyError> {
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
    ) -> Result<(), Biome4EnemyError> {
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
                    if boss_id.0 == "enemy.boss_forge_colossus" =>
                {
                    if let Some(boss) = &mut self.boss {
                        boss.engage();
                    }
                }
                InteractionEvent::PickedUp { artifact_id, .. } => {
                    self.collected_artifacts.push(artifact_id);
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

    pub fn retry(&mut self) -> Result<(), Biome4EnemyError> {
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

    pub fn enemies(&self) -> &[Biome4Enemy] {
        &self.enemies
    }

    pub fn enemy(&self, kind: Biome4EnemyKind) -> Option<&Biome4Enemy> {
        self.enemies.iter().find(|enemy| enemy.kind() == kind)
    }

    pub fn enemy_mut(&mut self, kind: Biome4EnemyKind) -> Option<&mut Biome4Enemy> {
        self.enemies.iter_mut().find(|enemy| enemy.kind() == kind)
    }

    pub fn enemy_by_entity_mut(&mut self, id: EntityId) -> Option<&mut Biome4Enemy> {
        self.enemies
            .iter_mut()
            .find(|enemy| enemy.actor().ai().id() == id)
    }

    pub fn boss(&self) -> Option<&ForgeColossus> {
        self.boss.as_ref()
    }

    pub fn boss_mut(&mut self) -> Option<&mut ForgeColossus> {
        self.boss.as_mut()
    }

    pub fn boss_rewards(&self) -> &[Id] {
        &self.boss_rewards
    }

    pub fn collected_artifacts(&self) -> &[Id] {
        &self.collected_artifacts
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

    fn spawn_due(&mut self) -> Result<(), Biome4EnemyError> {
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
            self.visuals.push(Biome4Visual::new(spawn.kind));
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
            serde_json::from_str(include_str!("../content/biome4_level.json")).unwrap();
        let mut encounter =
            Biome4Encounter::from_level(&level, Biome4EnemyCatalog::load_embedded().unwrap())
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
                DamageType::Arcane,
                400.0,
            ))
            .unwrap();
        encounter
            .step_level(target(17.2), true, 1.0 / 60.0)
            .unwrap();
        assert_eq!(encounter.boss_rewards()[0].0, "artifact.adaptive_core");
        encounter.retry().unwrap();
        assert!(!encounter.boss().unwrap().active());
        assert_eq!(encounter.boss().unwrap().actor().ai().health().current, 320);
        assert!(encounter.boss_rewards().is_empty());
        assert_eq!(encounter.combat().area_count(), 0);
        encounter
            .step_level(target(21.1), true, 1.0 / 60.0)
            .unwrap();
        assert!(encounter.evacuated());
        assert!(!encounter.boss().unwrap().active());
    }
}
