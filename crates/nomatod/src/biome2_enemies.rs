use std::error::Error;
use std::fmt;

use serde::Deserialize;
use syringa_p::physics::{Aabb, Vec2};
use syringa_p::platform::PlatformWorld;

use crate::combat::{
    CombatTarget, CombatWorld, DamagePacket, DamageRejection, DamageSource, EntityId, Team,
};
use crate::content::{Damage, Enemy, EnemyMovementKind, Id, Level};
use crate::enemy_actor::{EnemyActor, EnemyBehavior};
use crate::enemy_ai::{AiEvent, AiParameters, AiState};
use crate::health::DamageOutcome;

const MINE_TICKS: u16 = 45;
const DASH_TICKS: u16 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Biome2EnemyKind {
    Charger,
    Mortar,
    Drifter,
    MineLayer,
}

impl Biome2EnemyKind {
    pub const ALL: [Self; 4] = [Self::Charger, Self::Mortar, Self::Drifter, Self::MineLayer];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Charger => "enemy.l2_charger",
            Self::Mortar => "enemy.l2_mortar",
            Self::Drifter => "enemy.l2_drifter",
            Self::MineLayer => "enemy.l2_minelayer",
        }
    }

    pub fn from_id(id: &Id) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id.0)
    }

    const fn movement(self) -> EnemyMovementKind {
        match self {
            Self::Charger | Self::MineLayer => EnemyMovementKind::Ground,
            Self::Mortar | Self::Drifter => EnemyMovementKind::Flying,
        }
    }

    const fn body_half_extents(self) -> Vec2 {
        match self {
            Self::Charger => Vec2::new(0.7, 0.45),
            Self::Mortar => Vec2::new(0.65, 0.4),
            Self::Drifter => Vec2::new(0.5, 0.65),
            Self::MineLayer => Vec2::new(0.6, 0.55),
        }
    }

    const fn telegraph_ticks(self) -> u16 {
        match self {
            Self::Charger => 20,
            Self::Mortar => 36,
            Self::Drifter => 24,
            Self::MineLayer => 32,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Biome2EnemyError(pub String);

impl fmt::Display for Biome2EnemyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for Biome2EnemyError {}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Biome2EnemyCatalog {
    pub schema_version: u32,
    pub enemies: Vec<Enemy>,
}

impl Biome2EnemyCatalog {
    pub fn from_json(input: &str) -> Result<Self, Biome2EnemyError> {
        let catalog: Self = serde_json::from_str(input)
            .map_err(|error| Biome2EnemyError(format!("biome 2 enemy JSON: {error}")))?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn load_embedded() -> Result<Self, Biome2EnemyError> {
        Self::from_json(include_str!("../content/biome2_enemies.json"))
    }

    pub fn validate(&self) -> Result<(), Biome2EnemyError> {
        if self.schema_version != 1 || self.enemies.len() != Biome2EnemyKind::ALL.len() {
            return Err(Biome2EnemyError(
                "expected schema 1 and exactly four biome 2 enemies".to_owned(),
            ));
        }
        for kind in Biome2EnemyKind::ALL {
            let enemy = self
                .definition(kind)
                .ok_or_else(|| Biome2EnemyError(format!("missing biome 2 enemy {}", kind.id())))?;
            if enemy.boss
                || !enemy.health.is_finite()
                || enemy.health <= 0.0
                || enemy.health > 90.0
                || enemy.movement.kind != kind.movement()
                || enemy.attacks.len() != 1
                || enemy.appearance.shapes.is_empty()
            {
                return Err(Biome2EnemyError(format!(
                    "{} has invalid tutorial budget, movement or appearance",
                    kind.id()
                )));
            }
            let attack = &enemy.attacks[0];
            if !attack.damage.amount.is_finite()
                || attack.damage.amount <= 0.0
                || attack.damage.amount > 16.0
                || attack.projectile.is_some() != (kind == Biome2EnemyKind::Drifter)
            {
                return Err(Biome2EnemyError(format!(
                    "{} has invalid damage or attack family",
                    kind.id()
                )));
            }
        }
        Ok(())
    }

    pub fn definition(&self, kind: Biome2EnemyKind) -> Option<&Enemy> {
        self.enemies.iter().find(|enemy| enemy.id.0 == kind.id())
    }

    pub fn spawn(
        &self,
        kind: Biome2EnemyKind,
        entity_id: EntityId,
        position: Vec2,
    ) -> Result<Biome2Enemy, Biome2EnemyError> {
        let enemy = self
            .definition(kind)
            .ok_or_else(|| Biome2EnemyError(format!("missing biome 2 enemy {}", kind.id())))?;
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
        Ok(Biome2Enemy {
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
            mines: Vec::new(),
        })
    }
}

#[derive(Debug, Clone)]
pub struct Mine {
    pub center: Vec2,
    pub radius: f32,
    pub remaining_ticks: u16,
    damage: Damage,
}

#[derive(Debug, Clone)]
pub struct Biome2Enemy {
    kind: Biome2EnemyKind,
    actor: EnemyActor,
    dash_remaining: u16,
    dash_direction: f32,
    phase_pending: bool,
    phase_shift_ticks: u16,
    mines: Vec<Mine>,
}

impl Biome2Enemy {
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
            Biome2EnemyKind::Charger => {
                if self.actor.ai().state() == AiState::Telegraph
                    && self.actor.ai().state_ticks() <= 1
                {
                    self.dash_remaining = DASH_TICKS;
                    self.dash_direction = (target_position.x - enemy_position.x).signum();
                }
                if self.dash_remaining > 0 {
                    self.dash_remaining -= 1;
                    self.actor.character_mut().velocity.x = self.dash_direction * 9.0;
                }
            }
            Biome2EnemyKind::Drifter => {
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
            Biome2EnemyKind::MineLayer => {
                let away = enemy_position - target_position;
                if matches!(
                    self.actor.ai().state(),
                    AiState::Pursue | AiState::Telegraph
                ) && length_squared(away) < 16.0
                {
                    self.actor.character_mut().velocity.x = normalized(away).x * 4.5;
                }
            }
            Biome2EnemyKind::Mortar => {}
        }
        let attack_range = self.actor.behavior().attack.range;
        let attack_damage = self.actor.behavior().attack.damage;
        let entity_id = self.actor.ai().id();
        let emit_standard = matches!(
            self.kind,
            Biome2EnemyKind::Charger | Biome2EnemyKind::Drifter
        );
        let events = self.actor.step_with_attacks(
            world,
            combat,
            target,
            target_alive,
            fixed_dt,
            emit_standard,
        );
        for event in events {
            if let AiEvent::Attack { target, damage, .. } = event {
                match self.kind {
                    Biome2EnemyKind::Mortar => {
                        for offset in [-2.0, 0.0, 2.0] {
                            combat.spawn_area(Vec2::new(target.x + offset, target.y), 1.1, *damage);
                        }
                    }
                    Biome2EnemyKind::MineLayer => self.mines.push(Mine {
                        center: *target,
                        radius: attack_range.min(1.6),
                        remaining_ticks: MINE_TICKS,
                        damage: attack_damage,
                    }),
                    _ => {}
                }
            }
        }
        if self.kind == Biome2EnemyKind::MineLayer {
            for mine in &mut self.mines {
                mine.remaining_ticks = mine.remaining_ticks.saturating_sub(1);
                if mine.remaining_ticks == 0 {
                    combat.spawn_area(
                        mine.center,
                        mine.radius,
                        DamagePacket::new(
                            DamageSource {
                                entity: entity_id,
                                team: Team::Enemy,
                            },
                            mine.damage.kind,
                            mine.damage.amount,
                        ),
                    );
                }
            }
            self.mines.retain(|mine| mine.remaining_ticks > 0);
        }
        events
    }

    pub fn apply_damage(&mut self, packet: DamagePacket) -> Result<DamageOutcome, DamageRejection> {
        let outcome = self.actor.apply_damage(packet)?;
        if self.kind == Biome2EnemyKind::Drifter && outcome != DamageOutcome::Ignored {
            self.phase_pending = outcome != DamageOutcome::Died;
        }
        Ok(outcome)
    }

    pub fn kind(&self) -> Biome2EnemyKind {
        self.kind
    }

    pub fn actor(&self) -> &EnemyActor {
        &self.actor
    }

    pub fn dash_ticks_remaining(&self) -> u16 {
        self.dash_remaining
    }

    pub fn mines(&self) -> &[Mine] {
        &self.mines
    }

    pub fn phase_shift_ticks(&self) -> u16 {
        self.phase_shift_ticks
    }
}

pub fn validate_biome2_levels(levels: &[Level]) -> Result<(), Biome2EnemyError> {
    let mut second_levels = 0;
    for (index, level) in levels.iter().enumerate() {
        let biome_spawns: Vec<_> = level
            .spawns
            .iter()
            .filter(|spawn| Biome2EnemyKind::from_id(&spawn.enemy_id).is_some())
            .collect();
        if level.order != 2 {
            if let Some(spawn) = biome_spawns.first() {
                return Err(Biome2EnemyError(format!(
                    "levels[{index}].spawns: {} is exclusive to level 2",
                    spawn.enemy_id.0
                )));
            }
            continue;
        }
        second_levels += 1;
        let sequence: Vec<_> = biome_spawns
            .iter()
            .map(|spawn| Biome2EnemyKind::from_id(&spawn.enemy_id).unwrap())
            .collect();
        if sequence != Biome2EnemyKind::ALL {
            return Err(Biome2EnemyError(format!(
                "levels[{index}].spawns: expected Charger, Mortar, Drifter, MineLayer"
            )));
        }
    }
    if second_levels != 1 {
        return Err(Biome2EnemyError(format!(
            "expected exactly one level 2 with four biome 2 enemies, got {second_levels}"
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
    fn catalog_has_four_new_archetypes_within_artifact_budget() {
        let catalog = Biome2EnemyCatalog::load_embedded().unwrap();
        assert_eq!(catalog.enemies.len(), 4);
        for kind in Biome2EnemyKind::ALL {
            let enemy = catalog.definition(kind).unwrap();
            assert!(enemy.health <= 90.0);
            assert!(enemy.attacks[0].damage.amount <= 16.0);
            assert_eq!(enemy.movement.kind, kind.movement());
        }
        assert!(
            catalog
                .definition(Biome2EnemyKind::Drifter)
                .unwrap()
                .attacks[0]
                .projectile
                .is_some()
        );
        assert!(
            catalog.definition(Biome2EnemyKind::Mortar).unwrap().attacks[0]
                .projectile
                .is_none()
        );
    }

    #[test]
    fn charger_dashes_horizontally_after_telegraph() {
        let catalog = Biome2EnemyCatalog::load_embedded().unwrap();
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(Biome2EnemyKind::Charger, EntityId(20), Vec2::new(0.0, 1.46))
            .unwrap();
        enemy.step(&world, &mut combat, target(1.5, 1.0), true, DT);
        enemy.step(&world, &mut combat, target(1.5, 1.0), true, DT);
        assert!(enemy.actor().character().velocity.x > 7.0);
        assert_eq!(enemy.dash_remaining, DASH_TICKS - 1);
    }

    #[test]
    fn mortar_places_three_areas_on_the_locked_target() {
        let catalog = Biome2EnemyCatalog::load_embedded().unwrap();
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(Biome2EnemyKind::Mortar, EntityId(21), Vec2::new(0.0, 4.0))
            .unwrap();
        for _ in 0..37 {
            enemy.step(&world, &mut combat, target(2.0, 3.5), true, DT);
        }
        assert_eq!(combat.area_count(), 3);
    }

    #[test]
    fn drifter_phase_shift_is_immediate_and_collision_safe() {
        let catalog = Biome2EnemyCatalog::load_embedded().unwrap();
        let mut world = world();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-2.0, 1.0), Vec2::new(-1.5, 6.0)));
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(Biome2EnemyKind::Drifter, EntityId(22), Vec2::new(0.0, 4.0))
            .unwrap();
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
        enemy.step(&world, &mut combat, target(5.0, 4.0), true, DT);
        assert!(enemy.actor().body().min.x >= -1.5);
        assert!(enemy.actor().body().max.x < 0.0);
        assert!(enemy.phase_shift_ticks() > 0);
    }

    #[test]
    fn minelayer_retreats_and_detonates_a_delayed_mine() {
        let catalog = Biome2EnemyCatalog::load_embedded().unwrap();
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(
                Biome2EnemyKind::MineLayer,
                EntityId(23),
                Vec2::new(0.0, 1.56),
            )
            .unwrap();
        enemy.step(&world, &mut combat, target(2.0, 1.0), true, DT);
        enemy.step(&world, &mut combat, target(2.0, 1.0), true, DT);
        assert!(enemy.actor().character().velocity.x < 0.0);
        for _ in 0..32 {
            enemy.step(&world, &mut combat, target(2.0, 1.0), true, DT);
        }
        assert_eq!(enemy.mines().len(), 1);
        let mut health = Health::new(100, 0);
        for _ in 0..44 {
            enemy.step(&world, &mut combat, target(2.0, 1.0), true, DT);
            combat.step(DT);
            for hit in combat.events() {
                hit.apply(&mut health);
            }
        }
        assert_eq!(health.current, 85);
        for _ in 0..3 {
            enemy.step(&world, &mut combat, target(2.0, 1.0), true, DT);
            combat.step(DT);
            for hit in combat.events() {
                hit.apply(&mut health);
            }
        }
        assert_eq!(health.current, 85);
    }
}
