use std::error::Error;
use std::fmt;

use serde::Deserialize;
use syringa_p::physics::{Aabb, Vec2};
use syringa_p::platform::PlatformWorld;

use crate::combat::{CombatTarget, CombatWorld, DamagePacket, DamageRejection, EntityId};
use crate::content::{DamageType, Enemy, EnemyMovementKind, Id, Level};
use crate::enemy_actor::{EnemyActor, EnemyBehavior};
use crate::enemy_ai::{AiEvent, AiParameters, AiState};
use crate::health::DamageOutcome;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Biome5EnemyKind {
    Aegis,
    Nullifier,
    Overlord,
    Harbinger,
}

impl Biome5EnemyKind {
    pub const ALL: [Self; 4] = [
        Self::Aegis,
        Self::Nullifier,
        Self::Overlord,
        Self::Harbinger,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Aegis => "enemy.l5_aegis",
            Self::Nullifier => "enemy.l5_nullifier",
            Self::Overlord => "enemy.l5_overlord",
            Self::Harbinger => "enemy.l5_harbinger",
        }
    }

    pub fn from_id(id: &Id) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id.0)
    }

    const fn movement(self) -> EnemyMovementKind {
        match self {
            Self::Aegis | Self::Overlord => EnemyMovementKind::Ground,
            Self::Nullifier | Self::Harbinger => EnemyMovementKind::Flying,
        }
    }

    const fn body_half_extents(self) -> Vec2 {
        match self {
            Self::Aegis => Vec2::new(0.65, 0.55),
            Self::Nullifier => Vec2::new(0.55, 0.65),
            Self::Overlord => Vec2::new(0.65, 0.55),
            Self::Harbinger => Vec2::new(0.55, 0.55),
        }
    }

    const fn telegraph_ticks(self) -> u16 {
        match self {
            Self::Aegis => 24,
            Self::Nullifier => 26,
            Self::Overlord => 30,
            Self::Harbinger => 34,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Biome5EnemyError(pub String);

impl fmt::Display for Biome5EnemyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for Biome5EnemyError {}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Biome5EnemyCatalog {
    pub schema_version: u32,
    pub enemies: Vec<Enemy>,
}

impl Biome5EnemyCatalog {
    pub fn from_json(input: &str) -> Result<Self, Biome5EnemyError> {
        let catalog: Self = serde_json::from_str(input)
            .map_err(|error| Biome5EnemyError(format!("biome 5 enemy JSON: {error}")))?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn load_embedded() -> Result<Self, Biome5EnemyError> {
        Self::from_json(include_str!("../content/biome5_enemies.json"))
    }

    pub fn validate(&self) -> Result<(), Biome5EnemyError> {
        if self.schema_version != 1 || self.enemies.len() != Biome5EnemyKind::ALL.len() {
            return Err(Biome5EnemyError(
                "expected schema 1 and exactly four biome 5 enemies".to_owned(),
            ));
        }
        for kind in Biome5EnemyKind::ALL {
            let enemy = self
                .definition(kind)
                .ok_or_else(|| Biome5EnemyError(format!("missing biome 5 enemy {}", kind.id())))?;
            if enemy.boss
                || !enemy.health.is_finite()
                || enemy.health <= 0.0
                || enemy.health > 150.0
                || enemy.movement.kind != kind.movement()
                || enemy.attacks.len() != 1
                || enemy.appearance.shapes.is_empty()
            {
                return Err(Biome5EnemyError(format!(
                    "{} has invalid health, movement or appearance",
                    kind.id()
                )));
            }
            let attack = &enemy.attacks[0];
            if !attack.damage.amount.is_finite()
                || attack.damage.amount <= 0.0
                || attack.damage.amount > 24.0
                || attack.projectile.is_some() != (kind == Biome5EnemyKind::Nullifier)
            {
                return Err(Biome5EnemyError(format!(
                    "{} has invalid damage or attack family",
                    kind.id()
                )));
            }
        }
        Ok(())
    }

    pub fn definition(&self, kind: Biome5EnemyKind) -> Option<&Enemy> {
        self.enemies.iter().find(|enemy| enemy.id.0 == kind.id())
    }

    pub fn spawn(
        &self,
        kind: Biome5EnemyKind,
        entity_id: EntityId,
        position: Vec2,
    ) -> Result<Biome5Enemy, Biome5EnemyError> {
        let enemy = self
            .definition(kind)
            .ok_or_else(|| Biome5EnemyError(format!("missing biome 5 enemy {}", kind.id())))?;
        let attack = enemy.attacks[0].clone();
        let ai = AiParameters {
            detection_range: 16.0,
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
        Ok(Biome5Enemy {
            kind,
            actor: EnemyActor::new(
                entity_id,
                Aabb::from_center(position, kind.body_half_extents()),
                enemy.health.round() as u32,
                ai,
                behavior,
            ),
            dash_remaining: 0,
            dash_direction: 1.0,
            phase_pending: false,
            phase_shift_ticks: 0,
            vulnerable_ticks: 0,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Biome5Enemy {
    kind: Biome5EnemyKind,
    actor: EnemyActor,
    dash_remaining: u16,
    dash_direction: f32,
    phase_pending: bool,
    phase_shift_ticks: u16,
    vulnerable_ticks: u16,
}

impl Biome5Enemy {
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
        match self.kind {
            Biome5EnemyKind::Overlord => {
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
            }
            Biome5EnemyKind::Nullifier => {
                if self.phase_pending {
                    let direction = (enemy_position.x - target_position.x).signum();
                    let movement = world
                        .collision()
                        .move_body(self.actor.body(), Vec2::new(direction * 2.5, 0.0));
                    self.actor.character_mut().body = movement.body;
                    self.phase_pending = false;
                    self.phase_shift_ticks = 8;
                }
                self.phase_shift_ticks = self.phase_shift_ticks.saturating_sub(1);
            }
            Biome5EnemyKind::Harbinger => {
                let delta = target_position - enemy_position;
                if matches!(
                    self.actor.ai().state(),
                    AiState::Pursue | AiState::Telegraph
                ) && length_squared(delta) < 81.0
                {
                    self.actor.character_mut().velocity =
                        normalized(Vec2::new(-delta.y, delta.x)) * 3.8;
                }
                self.vulnerable_ticks = self.vulnerable_ticks.saturating_sub(1);
            }
            Biome5EnemyKind::Aegis => {}
        }
        let emit_standard = match self.kind {
            Biome5EnemyKind::Aegis | Biome5EnemyKind::Nullifier => true,
            Biome5EnemyKind::Overlord => self.phase() == 1,
            Biome5EnemyKind::Harbinger => false,
        };
        let phase = self.phase();
        let events = self.actor.step_with_attacks(
            world,
            combat,
            target,
            target_alive,
            fixed_dt,
            emit_standard,
        );
        for event in events {
            if let AiEvent::Attack { origin, damage, .. } = event {
                match self.kind {
                    Biome5EnemyKind::Overlord if phase == 1 => {
                        for offset in [(-1.4, 0.0), (1.4, 0.0), (0.0, -1.4), (0.0, 1.4)] {
                            combat.spawn_area(
                                Vec2::new(origin.x + offset.0, origin.y + offset.1),
                                1.0,
                                *damage,
                            );
                        }
                    }
                    Biome5EnemyKind::Harbinger => {
                        for offset in [(-1.4, 0.0), (1.4, 0.0), (0.0, -1.4), (0.0, 1.4)] {
                            combat.spawn_area(
                                Vec2::new(origin.x + offset.0, origin.y + offset.1),
                                1.0,
                                *damage,
                            );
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
        let reduction = match (self.kind, packet.kind) {
            (Biome5EnemyKind::Aegis, DamageType::Kinetic | DamageType::Explosive) => 0.5,
            (Biome5EnemyKind::Nullifier, DamageType::Arcane | DamageType::Energy) => 0.5,
            _ => 1.0,
        };
        packet.base_amount *= reduction;
        if self.kind == Biome5EnemyKind::Harbinger && self.vulnerable_ticks > 0 {
            packet.base_amount *= 1.5;
        }
        let outcome = self.actor.apply_damage(packet)?;
        if self.kind == Biome5EnemyKind::Nullifier && outcome != DamageOutcome::Ignored {
            self.phase_pending = outcome != DamageOutcome::Died;
        }
        Ok(outcome)
    }

    pub fn kind(&self) -> Biome5EnemyKind {
        self.kind
    }

    pub fn actor(&self) -> &EnemyActor {
        &self.actor
    }

    pub fn phase(&self) -> u8 {
        let health = self.actor.ai().health();
        u8::from(health.current * 2 <= health.maximum)
    }

    pub fn phase_shift_ticks(&self) -> u16 {
        self.phase_shift_ticks
    }

    pub fn vulnerable_ticks(&self) -> u16 {
        self.vulnerable_ticks
    }

    pub fn dash_ticks_remaining(&self) -> u16 {
        self.dash_remaining
    }
}

pub fn validate_biome5_levels(levels: &[Level]) -> Result<(), Biome5EnemyError> {
    let mut fifth_levels = 0;
    for (index, level) in levels.iter().enumerate() {
        let biome_spawns: Vec<_> = level
            .spawns
            .iter()
            .filter(|spawn| Biome5EnemyKind::from_id(&spawn.enemy_id).is_some())
            .collect();
        if level.order != 5 {
            if let Some(spawn) = biome_spawns.first() {
                return Err(Biome5EnemyError(format!(
                    "levels[{index}].spawns: {} is exclusive to level 5",
                    spawn.enemy_id.0
                )));
            }
            continue;
        }
        fifth_levels += 1;
        let sequence: Vec<_> = biome_spawns
            .iter()
            .map(|spawn| Biome5EnemyKind::from_id(&spawn.enemy_id).unwrap())
            .collect();
        if sequence != Biome5EnemyKind::ALL {
            return Err(Biome5EnemyError(format!(
                "levels[{index}].spawns: expected Aegis, Nullifier, Overlord, Harbinger"
            )));
        }
    }
    if fifth_levels != 1 {
        return Err(Biome5EnemyError(format!(
            "expected exactly one level 5 with four biome 5 enemies, got {fifth_levels}"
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
    use crate::combat::{DamageSource, DamageTarget, EntityId, Team};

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
    fn aegis_and_nullifier_have_distinct_specialization_weaknesses() {
        let catalog = Biome5EnemyCatalog::load_embedded().unwrap();
        let mut aegis = catalog
            .spawn(Biome5EnemyKind::Aegis, EntityId(50), Vec2::ZERO)
            .unwrap();
        aegis
            .apply_damage(packet(DamageType::Kinetic, 20.0))
            .unwrap();
        assert_eq!(aegis.actor().ai().health().current, 120);
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        for _ in 0..3 {
            aegis.step(&world, &mut combat, target(30.0, 1.0), false, DT);
        }
        aegis
            .apply_damage(packet(DamageType::Arcane, 20.0))
            .unwrap();
        assert_eq!(aegis.actor().ai().health().current, 100);
        let mut nullifier = catalog
            .spawn(Biome5EnemyKind::Nullifier, EntityId(51), Vec2::ZERO)
            .unwrap();
        nullifier
            .apply_damage(packet(DamageType::Energy, 20.0))
            .unwrap();
        assert_eq!(nullifier.actor().ai().health().current, 70);
        for _ in 0..3 {
            nullifier.step(&world, &mut combat, target(30.0, 1.0), false, DT);
        }
        nullifier
            .apply_damage(packet(DamageType::Kinetic, 20.0))
            .unwrap();
        assert_eq!(nullifier.actor().ai().health().current, 50);
        assert!(nullifier.phase_pending);
    }

    #[test]
    fn overlord_changes_from_dash_to_radial_areas_at_half_health() {
        let catalog = Biome5EnemyCatalog::load_embedded().unwrap();
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(
                Biome5EnemyKind::Overlord,
                EntityId(52),
                Vec2::new(0.0, 1.56),
            )
            .unwrap();
        enemy.step(&world, &mut combat, target(1.5, 1.0), true, DT);
        enemy.step(&world, &mut combat, target(1.5, 1.0), true, DT);
        enemy.step(&world, &mut combat, target(1.5, 1.0), true, DT);
        assert!(
            enemy.actor().character().velocity.x > 7.0,
            "state={:?} dash={} velocity={:?}",
            enemy.actor().ai().state(),
            enemy.dash_ticks_remaining(),
            enemy.actor().character().velocity
        );
        assert_eq!(enemy.phase(), 0);
        for _ in 0..30 {
            enemy.step(&world, &mut combat, target(1.5, 1.0), true, DT);
        }
        enemy
            .apply_damage(packet(DamageType::Arcane, 60.0))
            .unwrap();
        assert_eq!(enemy.phase(), 1);
        for _ in 0..80 {
            enemy.step(&world, &mut combat, target(1.5, 1.0), true, DT);
        }
        assert_eq!(
            combat.area_count(),
            4,
            "state={:?} phase={} health={}",
            enemy.actor().ai().state(),
            enemy.phase(),
            enemy.actor().ai().health().current
        );
    }

    #[test]
    fn harbinger_orbits_and_opens_a_real_vulnerability_window() {
        let catalog = Biome5EnemyCatalog::load_embedded().unwrap();
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(
                Biome5EnemyKind::Harbinger,
                EntityId(53),
                Vec2::new(0.0, 4.0),
            )
            .unwrap();
        enemy.step(&world, &mut combat, target(2.0, 3.5), true, DT);
        enemy.step(&world, &mut combat, target(2.0, 3.5), true, DT);
        assert!(enemy.actor().character().velocity.y.abs() > 2.0);
        for _ in 0..33 {
            enemy.step(&world, &mut combat, target(2.0, 3.5), true, DT);
        }
        assert_eq!(combat.area_count(), 4);
        assert_eq!(enemy.vulnerable_ticks(), 24);
        enemy
            .apply_damage(packet(DamageType::Kinetic, 20.0))
            .unwrap();
        assert_eq!(enemy.actor().ai().health().current, 60);
        for _ in 0..27 {
            enemy.step(&world, &mut combat, target(2.0, 3.5), true, DT);
        }
        enemy
            .apply_damage(packet(DamageType::Kinetic, 20.0))
            .unwrap();
        assert_eq!(enemy.actor().ai().health().current, 40);
    }

    #[test]
    fn catalog_validates_final_budgets() {
        let catalog = Biome5EnemyCatalog::load_embedded().unwrap();
        for kind in Biome5EnemyKind::ALL {
            let enemy = catalog.definition(kind).unwrap();
            assert!(enemy.health <= 150.0);
            assert!(enemy.attacks[0].damage.amount <= 24.0);
            assert_eq!(enemy.movement.kind, kind.movement());
            assert!(kind.telegraph_ticks() >= 24);
        }
    }
}
