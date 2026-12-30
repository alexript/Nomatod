use std::error::Error;
use std::fmt;

use serde::Deserialize;
use syringa_p::physics::{Aabb, Vec2};
use syringa_p::platform::PlatformWorld;

use crate::combat::{
    CombatTarget, CombatWorld, DamagePacket, DamageRejection, DamageSource, EntityId, Team,
};
use crate::content::{DamageType, Enemy, EnemyMovementKind, Id, Level};
use crate::enemy_actor::{EnemyActor, EnemyBehavior};
use crate::enemy_ai::{AiEvent, AiParameters, AiState};
use crate::health::DamageOutcome;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Biome3EnemyKind {
    Bulwark,
    Prism,
    Orbit,
    Spiker,
}

impl Biome3EnemyKind {
    pub const ALL: [Self; 4] = [Self::Bulwark, Self::Prism, Self::Orbit, Self::Spiker];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Bulwark => "enemy.l3_bulwark",
            Self::Prism => "enemy.l3_prism",
            Self::Orbit => "enemy.l3_orbit",
            Self::Spiker => "enemy.l3_spiker",
        }
    }

    pub fn from_id(id: &Id) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id.0)
    }

    const fn movement(self) -> EnemyMovementKind {
        match self {
            Self::Bulwark => EnemyMovementKind::Ground,
            Self::Prism | Self::Orbit => EnemyMovementKind::Flying,
            Self::Spiker => EnemyMovementKind::Stationary,
        }
    }

    const fn body_half_extents(self) -> Vec2 {
        match self {
            Self::Bulwark => Vec2::new(0.65, 0.55),
            Self::Prism => Vec2::new(0.55, 0.6),
            Self::Orbit => Vec2::new(0.55, 0.55),
            Self::Spiker => Vec2::new(0.6, 0.65),
        }
    }

    const fn telegraph_ticks(self) -> u16 {
        match self {
            Self::Bulwark => 24,
            Self::Prism => 26,
            Self::Orbit => 32,
            Self::Spiker => 32,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Biome3EnemyError(pub String);

impl fmt::Display for Biome3EnemyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for Biome3EnemyError {}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Biome3EnemyCatalog {
    pub schema_version: u32,
    pub enemies: Vec<Enemy>,
}

impl Biome3EnemyCatalog {
    pub fn from_json(input: &str) -> Result<Self, Biome3EnemyError> {
        let catalog: Self = serde_json::from_str(input)
            .map_err(|error| Biome3EnemyError(format!("biome 3 enemy JSON: {error}")))?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn load_embedded() -> Result<Self, Biome3EnemyError> {
        Self::from_json(include_str!("../content/biome3_enemies.json"))
    }

    pub fn validate(&self) -> Result<(), Biome3EnemyError> {
        if self.schema_version != 1 || self.enemies.len() != Biome3EnemyKind::ALL.len() {
            return Err(Biome3EnemyError(
                "expected schema 1 and exactly four biome 3 enemies".to_owned(),
            ));
        }
        for kind in Biome3EnemyKind::ALL {
            let enemy = self
                .definition(kind)
                .ok_or_else(|| Biome3EnemyError(format!("missing biome 3 enemy {}", kind.id())))?;
            if enemy.boss
                || !enemy.health.is_finite()
                || enemy.health <= 0.0
                || enemy.health > 110.0
                || enemy.movement.kind != kind.movement()
                || enemy.attacks.len() != 1
                || enemy.appearance.shapes.is_empty()
            {
                return Err(Biome3EnemyError(format!(
                    "{} has invalid health, movement or appearance",
                    kind.id()
                )));
            }
            let attack = &enemy.attacks[0];
            if !attack.damage.amount.is_finite()
                || attack.damage.amount <= 0.0
                || attack.damage.amount > 20.0
                || attack.projectile.is_some() != (kind == Biome3EnemyKind::Prism)
            {
                return Err(Biome3EnemyError(format!(
                    "{} has invalid damage or attack family",
                    kind.id()
                )));
            }
        }
        Ok(())
    }

    pub fn definition(&self, kind: Biome3EnemyKind) -> Option<&Enemy> {
        self.enemies.iter().find(|enemy| enemy.id.0 == kind.id())
    }

    pub fn spawn(
        &self,
        kind: Biome3EnemyKind,
        entity_id: EntityId,
        position: Vec2,
    ) -> Result<Biome3Enemy, Biome3EnemyError> {
        let enemy = self
            .definition(kind)
            .ok_or_else(|| Biome3EnemyError(format!("missing biome 3 enemy {}", kind.id())))?;
        let attack = enemy.attacks[0].clone();
        let ai = AiParameters {
            detection_range: 15.0,
            field_of_view_degrees: 360.0,
            telegraph_ticks: kind.telegraph_ticks(),
            attack_ticks: 4,
            recover_ticks: attack.cooldown_ticks as u16,
            invulnerability_ticks: 2,
            ..AiParameters::default()
        };
        let behavior = EnemyBehavior {
            movement: enemy.movement.clone(),
            attack,
            patrol_radius: 2.5,
            gravity: 35.0,
            max_fall_speed: 20.0,
        };
        Ok(Biome3Enemy {
            kind,
            actor: EnemyActor::new(
                entity_id,
                Aabb::from_center(position, kind.body_half_extents()),
                enemy.health.round() as u32,
                ai,
                behavior,
            ),
            spikes: Vec::new(),
        })
    }
}

#[derive(Debug, Clone)]
pub struct Spike {
    pub center: Vec2,
    pub radius: f32,
    pub remaining_ticks: u16,
    damage: DamagePacket,
}

#[derive(Debug, Clone)]
pub struct Biome3Enemy {
    kind: Biome3EnemyKind,
    actor: EnemyActor,
    spikes: Vec<Spike>,
}

impl Biome3Enemy {
    pub fn step(
        &mut self,
        world: &PlatformWorld,
        combat: &mut CombatWorld,
        target: CombatTarget,
        target_alive: bool,
        fixed_dt: f32,
    ) -> &[AiEvent] {
        let enemy_position = center(self.actor.body());
        let target_position = center(target.body);
        if self.kind == Biome3EnemyKind::Orbit
            && matches!(
                self.actor.ai().state(),
                AiState::Pursue | AiState::Telegraph
            )
        {
            let delta = target_position - enemy_position;
            if length_squared(delta) < 81.0 {
                self.actor.character_mut().velocity =
                    normalized(Vec2::new(-delta.y, delta.x)) * 3.5;
            }
        }
        let emit_standard = matches!(self.kind, Biome3EnemyKind::Bulwark | Biome3EnemyKind::Prism);
        let entity_id = self.actor.ai().id();
        let events = self.actor.step_with_attacks(
            world,
            combat,
            target,
            target_alive,
            fixed_dt,
            emit_standard,
        );
        for event in events {
            if let AiEvent::Attack {
                origin,
                target,
                damage,
            } = event
            {
                match self.kind {
                    Biome3EnemyKind::Orbit => {
                        for offset in [(-1.4, 0.0), (1.4, 0.0), (0.0, -1.4), (0.0, 1.4)] {
                            combat.spawn_area(
                                Vec2::new(origin.x + offset.0, origin.y + offset.1),
                                1.0,
                                *damage,
                            );
                        }
                    }
                    Biome3EnemyKind::Spiker => {
                        for (index, offset) in [-3.0, -1.0, 1.0, 3.0].into_iter().enumerate() {
                            self.spikes.push(Spike {
                                center: Vec2::new(target.x + offset, target.y),
                                radius: 0.8,
                                remaining_ticks: 1 + index as u16 * 6,
                                damage: *damage,
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        if self.kind == Biome3EnemyKind::Spiker {
            for spike in &mut self.spikes {
                spike.remaining_ticks = spike.remaining_ticks.saturating_sub(1);
                if spike.remaining_ticks == 0 {
                    combat.spawn_area(
                        spike.center,
                        spike.radius,
                        DamagePacket::new(
                            DamageSource {
                                entity: entity_id,
                                team: Team::Enemy,
                            },
                            spike.damage.kind,
                            spike.damage.base_amount,
                        ),
                    );
                }
            }
            self.spikes.retain(|spike| spike.remaining_ticks > 0);
        }
        events
    }

    pub fn apply_damage(
        &mut self,
        mut packet: DamagePacket,
    ) -> Result<DamageOutcome, DamageRejection> {
        let reduction = match (self.kind, packet.kind) {
            (Biome3EnemyKind::Bulwark, DamageType::Kinetic) => 0.35,
            (Biome3EnemyKind::Prism, DamageType::Electric | DamageType::Energy) => 0.4,
            _ => 1.0,
        };
        packet.base_amount *= reduction;
        self.actor.apply_damage(packet)
    }

    pub fn kind(&self) -> Biome3EnemyKind {
        self.kind
    }

    pub fn actor(&self) -> &EnemyActor {
        &self.actor
    }

    pub fn spikes(&self) -> &[Spike] {
        &self.spikes
    }
}

pub fn validate_biome3_levels(levels: &[Level]) -> Result<(), Biome3EnemyError> {
    let mut third_levels = 0;
    for (index, level) in levels.iter().enumerate() {
        let biome_spawns: Vec<_> = level
            .spawns
            .iter()
            .filter(|spawn| Biome3EnemyKind::from_id(&spawn.enemy_id).is_some())
            .collect();
        if level.order != 3 {
            if let Some(spawn) = biome_spawns.first() {
                return Err(Biome3EnemyError(format!(
                    "levels[{index}].spawns: {} is exclusive to level 3",
                    spawn.enemy_id.0
                )));
            }
            continue;
        }
        third_levels += 1;
        let sequence: Vec<_> = biome_spawns
            .iter()
            .map(|spawn| Biome3EnemyKind::from_id(&spawn.enemy_id).unwrap())
            .collect();
        if sequence != Biome3EnemyKind::ALL {
            return Err(Biome3EnemyError(format!(
                "levels[{index}].spawns: expected Bulwark, Prism, Orbit, Spiker"
            )));
        }
    }
    if third_levels != 1 {
        return Err(Biome3EnemyError(format!(
            "expected exactly one level 3 with four biome 3 enemies, got {third_levels}"
        )));
    }
    Ok(())
}

fn center(body: Aabb) -> Vec2 {
    Vec2::new(
        (body.min.x + body.max.x) * 0.5,
        (body.min.y + body.max.y) * 0.5,
    )
}

fn normalized(vector: Vec2) -> Vec2 {
    let squared = length_squared(vector);
    if squared <= f32::EPSILON || !squared.is_finite() {
        Vec2::new(0.0, 1.0)
    } else {
        vector * squared.sqrt().recip()
    }
}

fn length_squared(vector: Vec2) -> f32 {
    vector.x * vector.x + vector.y * vector.y
}

#[cfg(test)]
mod tests {
    use crate::combat::{DamageTarget, EntityId};
    use crate::health::Health;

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

    #[test]
    fn mitigation_reduces_specializations_without_immunity() {
        let catalog = Biome3EnemyCatalog::load_embedded().unwrap();
        let mut bulwark = catalog
            .spawn(Biome3EnemyKind::Bulwark, EntityId(30), Vec2::ZERO)
            .unwrap();
        bulwark
            .apply_damage(packet(DamageType::Kinetic, 20.0))
            .unwrap();
        assert_eq!(bulwark.actor().ai().health().current, 93);
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        for _ in 0..3 {
            bulwark.step(&world, &mut combat, target(100.0, 1.0), false, DT);
        }
        bulwark
            .apply_damage(packet(DamageType::Arcane, 20.0))
            .unwrap();
        assert_eq!(bulwark.actor().ai().health().current, 73);
        let mut prism = catalog
            .spawn(Biome3EnemyKind::Prism, EntityId(31), Vec2::ZERO)
            .unwrap();
        prism
            .apply_damage(packet(DamageType::Electric, 20.0))
            .unwrap();
        assert_eq!(prism.actor().ai().health().current, 57);
        for _ in 0..3 {
            prism.step(&world, &mut combat, target(100.0, 1.0), false, DT);
        }
        prism
            .apply_damage(packet(DamageType::Kinetic, 20.0))
            .unwrap();
        assert_eq!(prism.actor().ai().health().current, 37);
    }

    #[test]
    fn orbit_moves_perpendicular_and_emits_four_radial_areas() {
        let catalog = Biome3EnemyCatalog::load_embedded().unwrap();
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(Biome3EnemyKind::Orbit, EntityId(32), Vec2::new(0.0, 4.0))
            .unwrap();
        enemy.step(&world, &mut combat, target(2.0, 3.5), true, DT);
        enemy.step(&world, &mut combat, target(2.0, 3.5), true, DT);
        assert!(enemy.actor().character().velocity.y.abs() > 2.0);
        for _ in 0..32 {
            enemy.step(&world, &mut combat, target(2.0, 3.5), true, DT);
        }
        assert_eq!(combat.area_count(), 4);
    }

    #[test]
    fn spiker_releases_four_areas_in_sequence() {
        let catalog = Biome3EnemyCatalog::load_embedded().unwrap();
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(Biome3EnemyKind::Spiker, EntityId(33), Vec2::new(0.0, 1.66))
            .unwrap();
        for _ in 0..33 {
            enemy.step(&world, &mut combat, target(2.0, 1.0), true, DT);
        }
        assert_eq!(enemy.spikes().len(), 3);
        assert_eq!(combat.area_count(), 1);
        let mut counts = Vec::new();
        for _ in 0..21 {
            enemy.step(&world, &mut combat, target(2.0, 1.0), true, DT);
            counts.push(combat.area_count());
            combat.step(DT);
        }
        assert_eq!(
            counts,
            [
                1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0
            ],
            "{counts:?}"
        );
    }

    #[test]
    fn catalog_validates_all_budgets_and_attack_families() {
        let catalog = Biome3EnemyCatalog::load_embedded().unwrap();
        for kind in Biome3EnemyKind::ALL {
            let enemy = catalog.definition(kind).unwrap();
            assert!(enemy.health <= 110.0);
            assert!(enemy.attacks[0].damage.amount <= 20.0);
            assert_eq!(enemy.movement.kind, kind.movement());
            assert!(kind.telegraph_ticks() >= 24);
        }
        let mut health = Health::new(100, 0);
        health.apply_damage(1);
        assert_eq!(health.current, 99);
    }
}
