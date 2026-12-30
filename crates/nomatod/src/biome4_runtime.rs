use syringa_p::graphics::vector::Scene;
use syringa_p::physics::Vec2;

use crate::biome4_enemies::{Biome4Enemy, Biome4EnemyCatalog, Biome4EnemyError, Biome4EnemyKind};
use crate::biome4_visual::Biome4Visual;
use crate::combat::{CombatTarget, CombatWorld, EntityId};
use crate::content::Level;
use crate::level_runtime::CompiledLevel;

#[derive(Debug, Clone)]
struct ScheduledSpawn {
    kind: Biome4EnemyKind,
    position: Vec2,
    first_tick: u64,
}

#[derive(Debug, Clone)]
pub struct Biome4Encounter {
    catalog: Biome4EnemyCatalog,
    compiled: CompiledLevel,
    combat: CombatWorld,
    pending: Vec<ScheduledSpawn>,
    enemies: Vec<Biome4Enemy>,
    visuals: Vec<Biome4Visual>,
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
        let combat = CombatWorld::new(compiled.platform.collision().clone());
        let mut encounter = Self {
            catalog,
            compiled,
            combat,
            pending,
            enemies: Vec::new(),
            visuals: Vec::new(),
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

    pub fn draw(&mut self, scene: &mut Scene) {
        for (enemy, visual) in self.enemies.iter().zip(&mut self.visuals) {
            visual.step();
            visual.draw(scene, enemy);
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
