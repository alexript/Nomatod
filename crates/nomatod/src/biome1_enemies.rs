use std::error::Error;
use std::fmt;

use serde::Deserialize;
use syringa_p::physics::{Aabb, Vec2};
use syringa_p::platform::PlatformWorld;

use crate::combat::{
    CombatTarget, CombatWorld, DamagePacket, DamageRejection, DamageSource, EntityId, Team,
};
use crate::content::{Enemy, EnemyMovementKind, Id, Level};
use crate::enemy_actor::{EnemyActor, EnemyBehavior};
use crate::enemy_ai::{AiEvent, AiParameters, AiState};
use crate::health::DamageOutcome;

const EVADE_DISTANCE: f32 = 3.5;
const COUNTER_TICKS: u16 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Biome1EnemyKind {
    Pouncer,
    Evader,
    ZoneWarden,
    Guardian,
}

impl Biome1EnemyKind {
    pub const ALL: [Self; 4] = [
        Self::Pouncer,
        Self::Evader,
        Self::ZoneWarden,
        Self::Guardian,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Pouncer => "enemy.l1_pouncer",
            Self::Evader => "enemy.l1_evader",
            Self::ZoneWarden => "enemy.l1_zone_warden",
            Self::Guardian => "enemy.l1_guardian",
        }
    }

    pub fn from_id(id: &Id) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id.0)
    }

    const fn movement(self) -> EnemyMovementKind {
        match self {
            Self::Pouncer | Self::Guardian => EnemyMovementKind::Ground,
            Self::Evader => EnemyMovementKind::Flying,
            Self::ZoneWarden => EnemyMovementKind::Stationary,
        }
    }

    const fn body_half_extents(self) -> Vec2 {
        match self {
            Self::Pouncer => Vec2::new(0.55, 0.45),
            Self::Evader => Vec2::new(0.65, 0.4),
            Self::ZoneWarden => Vec2::new(0.5, 0.65),
            Self::Guardian => Vec2::new(0.65, 0.55),
        }
    }

    const fn telegraph_ticks(self) -> u16 {
        match self {
            Self::Pouncer => 20,
            Self::Evader => 28,
            Self::ZoneWarden => 36,
            Self::Guardian => 24,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Biome1EnemyError(pub String);

impl fmt::Display for Biome1EnemyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for Biome1EnemyError {}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Biome1EnemyCatalog {
    pub schema_version: u32,
    pub enemies: Vec<Enemy>,
}

impl Biome1EnemyCatalog {
    pub fn from_json(input: &str) -> Result<Self, Biome1EnemyError> {
        let catalog: Self = serde_json::from_str(input)
            .map_err(|error| Biome1EnemyError(format!("biome 1 enemy JSON: {error}")))?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn load_embedded() -> Result<Self, Biome1EnemyError> {
        Self::from_json(include_str!("../content/biome1_enemies.json"))
    }

    pub fn validate(&self) -> Result<(), Biome1EnemyError> {
        if self.schema_version != 1 {
            return Err(Biome1EnemyError(format!(
                "unsupported biome 1 enemy schema {}",
                self.schema_version
            )));
        }
        if self.enemies.len() != Biome1EnemyKind::ALL.len() {
            return Err(Biome1EnemyError(format!(
                "expected exactly four biome 1 enemies, got {}",
                self.enemies.len()
            )));
        }
        for kind in Biome1EnemyKind::ALL {
            let enemy = self
                .definition(kind)
                .ok_or_else(|| Biome1EnemyError(format!("missing biome 1 enemy {}", kind.id())))?;
            if enemy.boss {
                return Err(Biome1EnemyError(format!(
                    "{} must not be a boss",
                    kind.id()
                )));
            }
            if !enemy.health.is_finite() || enemy.health <= 0.0 || enemy.health > 60.0 {
                return Err(Biome1EnemyError(format!(
                    "{} is outside the tutorial health budget",
                    kind.id()
                )));
            }
            if enemy.movement.kind != kind.movement() {
                return Err(Biome1EnemyError(format!(
                    "{} has the wrong movement kind",
                    kind.id()
                )));
            }
            if enemy.attacks.len() != 1 || enemy.appearance.shapes.is_empty() {
                return Err(Biome1EnemyError(format!(
                    "{} needs one attack and a vector appearance",
                    kind.id()
                )));
            }
            let attack = &enemy.attacks[0];
            if !attack.damage.amount.is_finite()
                || attack.damage.amount <= 0.0
                || attack.damage.amount > 12.0
            {
                return Err(Biome1EnemyError(format!(
                    "{} is outside the tutorial damage budget",
                    kind.id()
                )));
            }
            if attack.projectile.is_some() != (kind == Biome1EnemyKind::Evader) {
                return Err(Biome1EnemyError(format!(
                    "{} has the wrong attack family",
                    kind.id()
                )));
            }
        }
        Ok(())
    }

    pub fn definition(&self, kind: Biome1EnemyKind) -> Option<&Enemy> {
        self.enemies.iter().find(|enemy| enemy.id.0 == kind.id())
    }

    pub fn spawn(
        &self,
        kind: Biome1EnemyKind,
        entity_id: EntityId,
        position: Vec2,
    ) -> Result<Biome1Enemy, Biome1EnemyError> {
        let enemy = self
            .definition(kind)
            .ok_or_else(|| Biome1EnemyError(format!("missing biome 1 enemy {}", kind.id())))?;
        let attack = enemy.attacks[0].clone();
        let ai = AiParameters {
            detection_range: 13.0,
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
            patrol_radius: 2.0,
            gravity: 35.0,
            max_fall_speed: 20.0,
        };
        Ok(Biome1Enemy {
            kind,
            actor: EnemyActor::new(
                entity_id,
                Aabb::from_center(position, kind.body_half_extents()),
                enemy.health.round() as u32,
                ai,
                behavior,
            ),
            counter_remaining: None,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Biome1Enemy {
    kind: Biome1EnemyKind,
    actor: EnemyActor,
    counter_remaining: Option<u16>,
}

impl Biome1Enemy {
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
        if self.kind == Biome1EnemyKind::Pouncer
            && self.actor.ai().state() == AiState::Telegraph
            && self.actor.ai().state_ticks() <= 1
            && self.actor.character().grounded
        {
            let direction = (target_position.x - enemy_position.x).signum();
            self.actor.character_mut().velocity = Vec2::new(direction * 5.5, 9.0);
            self.actor.character_mut().grounded = false;
            self.actor.character_mut().riding = None;
        }
        if self.kind == Biome1EnemyKind::Evader
            && matches!(
                self.actor.ai().state(),
                AiState::Pursue | AiState::Telegraph
            )
        {
            let away = enemy_position - target_position;
            if length_squared(away) < EVADE_DISTANCE.powi(2) {
                self.actor.character_mut().velocity = normalized(away) * 5.0;
            }
        }
        let attack_range = self.actor.behavior().attack.range;
        let counter_damage = self.actor.behavior().attack.damage;
        let entity_id = self.actor.ai().id();
        let emit_standard_attack = self.kind != Biome1EnemyKind::ZoneWarden;
        let events = self.actor.step_with_attacks(
            world,
            combat,
            target,
            target_alive,
            fixed_dt,
            emit_standard_attack,
        );
        if self.kind == Biome1EnemyKind::ZoneWarden {
            for event in events {
                if let AiEvent::Attack { target, damage, .. } = event {
                    combat.spawn_area(*target, attack_range, *damage);
                }
            }
        }
        if self.kind == Biome1EnemyKind::Guardian {
            if let Some(remaining) = self.counter_remaining {
                let remaining = remaining.saturating_sub(1);
                self.counter_remaining = (remaining > 0).then_some(remaining);
                if remaining == 0 {
                    combat.spawn_area(
                        enemy_position,
                        attack_range,
                        DamagePacket::new(
                            DamageSource {
                                entity: entity_id,
                                team: Team::Enemy,
                            },
                            counter_damage.kind,
                            counter_damage.amount,
                        ),
                    );
                }
            }
        }
        events
    }

    pub fn apply_damage(&mut self, packet: DamagePacket) -> Result<DamageOutcome, DamageRejection> {
        let outcome = self.actor.apply_damage(packet)?;
        if self.kind == Biome1EnemyKind::Guardian {
            match outcome {
                DamageOutcome::Applied { .. } => self.counter_remaining = Some(COUNTER_TICKS),
                DamageOutcome::Died => self.counter_remaining = None,
                DamageOutcome::Ignored => {}
            }
        }
        Ok(outcome)
    }

    pub fn kind(&self) -> Biome1EnemyKind {
        self.kind
    }

    pub fn actor(&self) -> &EnemyActor {
        &self.actor
    }

    pub fn counter_ticks_remaining(&self) -> Option<u16> {
        self.counter_remaining
    }
}

pub fn validate_biome1_levels(levels: &[Level]) -> Result<(), Biome1EnemyError> {
    let mut first_levels = 0;
    for (index, level) in levels.iter().enumerate() {
        let biome_spawns: Vec<_> = level
            .spawns
            .iter()
            .filter(|spawn| Biome1EnemyKind::from_id(&spawn.enemy_id).is_some())
            .collect();
        if level.order != 1 {
            if let Some(spawn) = biome_spawns.first() {
                return Err(Biome1EnemyError(format!(
                    "levels[{index}].spawns: {} is exclusive to level 1",
                    spawn.enemy_id.0
                )));
            }
            continue;
        }
        first_levels += 1;
        let sequence: Vec<_> = biome_spawns
            .iter()
            .map(|spawn| Biome1EnemyKind::from_id(&spawn.enemy_id).unwrap())
            .collect();
        if sequence != Biome1EnemyKind::ALL {
            return Err(Biome1EnemyError(format!(
                "levels[{index}].spawns: expected Pouncer, Evader, ZoneWarden, Guardian in tutorial order"
            )));
        }
        if biome_spawns.windows(2).any(|pair| {
            pair[0].first_tick > pair[1].first_tick
                || pair[0].position.x > pair[1].position.x
                || pair[0].count != 1
                || pair[1].count != 1
        }) {
            return Err(Biome1EnemyError(format!(
                "levels[{index}].spawns: invalid biome 1 tutorial timing, positions or counts"
            )));
        }
    }
    if first_levels != 1 {
        return Err(Biome1EnemyError(format!(
            "expected exactly one level 1 with four biome 1 enemies, got {first_levels}"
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
        Vec2::new(-1.0, 0.0)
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
    use crate::content::DamageType;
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

    #[test]
    fn catalog_has_four_distinct_tutorial_archetypes() {
        let catalog = Biome1EnemyCatalog::load_embedded().unwrap();
        assert_eq!(catalog.enemies.len(), 4);
        for kind in Biome1EnemyKind::ALL {
            let enemy = catalog.definition(kind).unwrap();
            assert_eq!(enemy.movement.kind, kind.movement());
            assert!(enemy.health <= 60.0);
            assert!(enemy.attacks[0].damage.amount <= 12.0);
            assert!(kind.telegraph_ticks() >= 20);
        }
        assert!(
            catalog
                .definition(Biome1EnemyKind::Pouncer)
                .unwrap()
                .movement
                .jump_speed
                .is_some()
        );
        assert!(
            catalog
                .definition(Biome1EnemyKind::Guardian)
                .unwrap()
                .movement
                .jump_speed
                .is_none()
        );
        assert!(
            catalog.definition(Biome1EnemyKind::Evader).unwrap().attacks[0]
                .projectile
                .is_some()
        );
    }

    #[test]
    fn pouncer_leaps_when_its_melee_telegraph_starts() {
        let catalog = Biome1EnemyCatalog::load_embedded().unwrap();
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(Biome1EnemyKind::Pouncer, EntityId(10), Vec2::new(0.0, 1.45))
            .unwrap();
        enemy.step(&world, &mut combat, target(1.0, 1.0), true, DT);
        enemy.step(&world, &mut combat, target(1.0, 1.0), true, DT);
        assert!(enemy.actor().character().velocity.y > 5.0);
        assert!(!enemy.actor().character().grounded);
    }

    #[test]
    fn evader_retreats_from_a_close_target_instead_of_only_chasing() {
        let catalog = Biome1EnemyCatalog::load_embedded().unwrap();
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(Biome1EnemyKind::Evader, EntityId(11), Vec2::new(0.0, 4.0))
            .unwrap();
        enemy.step(&world, &mut combat, target(2.0, 3.5), true, DT);
        enemy.step(&world, &mut combat, target(2.0, 3.5), true, DT);
        assert!(enemy.actor().character().velocity.x < 0.0);
    }

    #[test]
    fn zone_warden_hits_an_area_only_after_a_long_telegraph() {
        let catalog = Biome1EnemyCatalog::load_embedded().unwrap();
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(
                Biome1EnemyKind::ZoneWarden,
                EntityId(12),
                Vec2::new(0.0, 1.65),
            )
            .unwrap();
        let mut health = Health::new(100, 0);
        for _ in 0..36 {
            enemy.step(&world, &mut combat, target(1.0, 1.0), true, DT);
            combat.step(DT);
        }
        assert_eq!(health.current, 100);
        for _ in 0..4 {
            enemy.step(&world, &mut combat, target(1.0, 1.0), true, DT);
            combat.step(DT);
            for hit in combat.events() {
                hit.apply(&mut health);
            }
        }
        assert_eq!(health.current, 90);
    }

    #[test]
    fn guardian_counters_damage_after_a_readable_delay() {
        let catalog = Biome1EnemyCatalog::load_embedded().unwrap();
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(
                Biome1EnemyKind::Guardian,
                EntityId(13),
                Vec2::new(0.0, 1.56),
            )
            .unwrap();
        enemy.step(&world, &mut combat, target(10.0, 1.0), true, DT);
        assert!(enemy.actor().character().grounded);
        enemy
            .apply_damage(DamagePacket::new(
                DamageSource {
                    entity: EntityId(1),
                    team: Team::Player,
                },
                DamageType::Kinetic,
                5.0,
            ))
            .unwrap();
        assert_eq!(enemy.counter_ticks_remaining(), Some(COUNTER_TICKS));
        let mut health = Health::new(100, 0);
        for tick in 0..COUNTER_TICKS {
            let player = if tick >= 18 {
                target(1.5, 1.0)
            } else {
                target(10.0, 1.0)
            };
            enemy.step(&world, &mut combat, player, true, DT);
            if tick == COUNTER_TICKS - 1 {
                assert_eq!(combat.area_count(), 1, "body={:?}", enemy.actor().body());
            }
            combat.step(DT);
            for hit in combat.events() {
                hit.apply(&mut health);
            }
        }
        assert_eq!(health.current, 88, "body={:?}", enemy.actor().body());
        assert_eq!(enemy.counter_ticks_remaining(), None);
    }
}
