use syringa_p::graphics::vector::Scene;
use syringa_p::physics::Vec2;

use crate::biome5_enemies::{Biome5Enemy, Biome5EnemyCatalog, Biome5EnemyError, Biome5EnemyKind};
use crate::biome5_visual::Biome5Visual;
use crate::combat::{CombatTarget, CombatWorld, EntityId};
use crate::content::{Id, Level};
use crate::interactions::InteractionEvent;
use crate::level_runtime::CompiledLevel;

#[derive(Debug, Clone)]
struct ScheduledSpawn {
    kind: Biome5EnemyKind,
    position: Vec2,
    first_tick: u64,
}

#[derive(Debug, Clone)]
pub struct Biome5Encounter {
    level: Level,
    catalog: Biome5EnemyCatalog,
    compiled: CompiledLevel,
    combat: CombatWorld,
    pending: Vec<ScheduledSpawn>,
    enemies: Vec<Biome5Enemy>,
    visuals: Vec<Biome5Visual>,
    collected_artifacts: Vec<Id>,
    evacuated: bool,
    ticks: u64,
    next_entity: u64,
}

impl Biome5Encounter {
    pub fn from_level(
        level: &Level,
        catalog: Biome5EnemyCatalog,
    ) -> Result<Self, Biome5EnemyError> {
        let compiled =
            CompiledLevel::compile(level).map_err(|error| Biome5EnemyError(error.to_string()))?;
        let mut pending = Vec::new();
        for spawn in &level.spawns {
            let Some(kind) = Biome5EnemyKind::from_id(&spawn.enemy_id) else {
                continue;
            };
            if spawn.count != 1 {
                return Err(Biome5EnemyError(format!(
                    "{}: biome 5 encounter expects one actor per spawn record",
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
        let combat = CombatWorld::new(compiled.platform.collision().clone());
        let mut encounter = Self {
            level: level.clone(),
            catalog,
            compiled,
            combat,
            pending,
            enemies: Vec::new(),
            visuals: Vec::new(),
            collected_artifacts: Vec::new(),
            evacuated: false,
            ticks: 0,
            next_entity: 500,
        };
        encounter.spawn_due()?;
        Ok(encounter)
    }

    pub fn step(
        &mut self,
        target: CombatTarget,
        target_alive: bool,
        fixed_dt: f32,
    ) -> Result<(), Biome5EnemyError> {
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
    ) -> Result<(), Biome5EnemyError> {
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
    ) -> Result<(), Biome5EnemyError> {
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
    ) -> Result<(), Biome5EnemyError> {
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
        self.step_with_combat(combat, target, target_alive, fixed_dt)
    }

    pub fn retry(&mut self) -> Result<(), Biome5EnemyError> {
        *self = Self::from_level(&self.level, self.catalog.clone())?;
        Ok(())
    }

    pub fn draw(&mut self, scene: &mut Scene) {
        for (enemy, visual) in self.enemies.iter().zip(&mut self.visuals) {
            visual.step();
            visual.draw(scene, enemy);
        }
    }

    pub fn enemies(&self) -> &[Biome5Enemy] {
        &self.enemies
    }

    pub fn enemy(&self, kind: Biome5EnemyKind) -> Option<&Biome5Enemy> {
        self.enemies.iter().find(|enemy| enemy.kind() == kind)
    }

    pub fn enemy_mut(&mut self, kind: Biome5EnemyKind) -> Option<&mut Biome5Enemy> {
        self.enemies.iter_mut().find(|enemy| enemy.kind() == kind)
    }

    pub fn enemy_by_entity_mut(&mut self, id: EntityId) -> Option<&mut Biome5Enemy> {
        self.enemies
            .iter_mut()
            .find(|enemy| enemy.actor().ai().id() == id)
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

    fn spawn_due(&mut self) -> Result<(), Biome5EnemyError> {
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
            self.visuals.push(Biome5Visual::new(spawn.kind));
        }
        Ok(())
    }
}
