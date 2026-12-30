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

const DASH_TICKS: u16 = 18;
const SHELL_TICKS: u16 = 60;
const MINE_TICKS: u16 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Biome4EnemyKind {
    Rammer,
    Climber,
    Catapult,
    Skater,
}

impl Biome4EnemyKind {
    pub const ALL: [Self; 4] = [Self::Rammer, Self::Climber, Self::Catapult, Self::Skater];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Rammer => "enemy.l4_rammer",
            Self::Climber => "enemy.l4_climber",
            Self::Catapult => "enemy.l4_catapult",
            Self::Skater => "enemy.l4_skater",
        }
    }

    pub fn from_id(id: &Id) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id.0)
    }

    const fn movement(self) -> EnemyMovementKind {
        match self {
            Self::Rammer | Self::Climber | Self::Skater => EnemyMovementKind::Ground,
            Self::Catapult => EnemyMovementKind::Stationary,
        }
    }

    const fn body_half_extents(self) -> Vec2 {
        match self {
            Self::Rammer => Vec2::new(0.7, 0.45),
            Self::Climber => Vec2::new(0.5, 0.55),
            Self::Catapult => Vec2::new(0.65, 0.55),
            Self::Skater => Vec2::new(0.6, 0.55),
        }
    }

    const fn telegraph_ticks(self) -> u16 {
        match self {
            Self::Rammer => 22,
            Self::Climber => 24,
            Self::Catapult => 36,
            Self::Skater => 28,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Biome4EnemyError(pub String);

impl fmt::Display for Biome4EnemyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for Biome4EnemyError {}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Biome4EnemyCatalog {
    pub schema_version: u32,
    pub enemies: Vec<Enemy>,
}

impl Biome4EnemyCatalog {
    pub fn from_json(input: &str) -> Result<Self, Biome4EnemyError> {
        let catalog: Self = serde_json::from_str(input)
            .map_err(|error| Biome4EnemyError(format!("biome 4 enemy JSON: {error}")))?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn load_embedded() -> Result<Self, Biome4EnemyError> {
        Self::from_json(include_str!("../content/biome4_enemies.json"))
    }

    pub fn validate(&self) -> Result<(), Biome4EnemyError> {
        if self.schema_version != 1 || self.enemies.len() != Biome4EnemyKind::ALL.len() {
            return Err(Biome4EnemyError(
                "expected schema 1 and exactly four biome 4 enemies".to_owned(),
            ));
        }
        for kind in Biome4EnemyKind::ALL {
            let enemy = self
                .definition(kind)
                .ok_or_else(|| Biome4EnemyError(format!("missing biome 4 enemy {}", kind.id())))?;
            if enemy.boss
                || !enemy.health.is_finite()
                || enemy.health <= 0.0
                || enemy.health > 130.0
                || enemy.movement.kind != kind.movement()
                || enemy.attacks.len() != 1
                || enemy.appearance.shapes.is_empty()
            {
                return Err(Biome4EnemyError(format!(
                    "{} has invalid health, movement or appearance",
                    kind.id()
                )));
            }
            let attack = &enemy.attacks[0];
            if !attack.damage.amount.is_finite()
                || attack.damage.amount <= 0.0
                || attack.damage.amount > 22.0
                || attack.projectile.is_some() != (kind == Biome4EnemyKind::Climber)
            {
                return Err(Biome4EnemyError(format!(
                    "{} has invalid damage or attack family",
                    kind.id()
                )));
            }
        }
        Ok(())
    }

    pub fn definition(&self, kind: Biome4EnemyKind) -> Option<&Enemy> {
        self.enemies.iter().find(|enemy| enemy.id.0 == kind.id())
    }

    pub fn spawn(
        &self,
        kind: Biome4EnemyKind,
        entity_id: EntityId,
        position: Vec2,
    ) -> Result<Biome4Enemy, Biome4EnemyError> {
        let enemy = self
            .definition(kind)
            .ok_or_else(|| Biome4EnemyError(format!("missing biome 4 enemy {}", kind.id())))?;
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
        Ok(Biome4Enemy {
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
            shells: Vec::new(),
            mines: Vec::new(),
        })
    }
}

#[derive(Debug, Clone)]
pub struct ArcShell {
    pub body: Aabb,
    pub velocity: Vec2,
    pub remaining_ticks: u16,
    damage: DamagePacket,
}

#[derive(Debug, Clone)]
pub struct DropMine {
    pub center: Vec2,
    pub radius: f32,
    pub remaining_ticks: u16,
    damage: DamagePacket,
}

#[derive(Debug, Clone)]
pub struct Biome4Enemy {
    kind: Biome4EnemyKind,
    actor: EnemyActor,
    dash_remaining: u16,
    dash_direction: f32,
    shells: Vec<ArcShell>,
    mines: Vec<DropMine>,
}

impl Biome4Enemy {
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
            Biome4EnemyKind::Rammer => {
                if self.actor.ai().state() == AiState::Telegraph
                    && self.actor.ai().state_ticks() <= 1
                {
                    self.dash_remaining = DASH_TICKS;
                    self.dash_direction = (target_position.x - enemy_position.x).signum();
                }
                if self.dash_remaining > 0 {
                    self.dash_remaining -= 1;
                    self.actor.character_mut().velocity.x = self.dash_direction * 10.0;
                }
            }
            Biome4EnemyKind::Climber => {
                if self.actor.ai().state() == AiState::Telegraph
                    && self.actor.ai().state_ticks() <= 1
                    && self.actor.character().grounded
                {
                    self.actor.character_mut().velocity.y = 10.0;
                    self.actor.character_mut().grounded = false;
                    self.actor.character_mut().riding = None;
                }
            }
            Biome4EnemyKind::Skater => {
                if self.actor.ai().state() == AiState::Telegraph
                    && self.actor.ai().state_ticks() <= 1
                {
                    self.actor.character_mut().drop_through(14);
                }
            }
            Biome4EnemyKind::Catapult => {}
        }
        let attack_range = self.actor.behavior().attack.range;
        let attack_damage = self.actor.behavior().attack.damage;
        let projectile = self.actor.behavior().attack.projectile.clone();
        let entity_id = self.actor.ai().id();
        let rammer_hit_wall = self.kind == Biome4EnemyKind::Rammer
            && self.dash_remaining > 0
            && !world
                .collision()
                .move_body(
                    self.actor.body(),
                    Vec2::new(self.dash_direction * 10.0 * fixed_dt, 0.0),
                )
                .contacts
                .is_empty();
        let emit_standard = self.kind == Biome4EnemyKind::Rammer;
        let events = self.actor.step_with_attacks(
            world,
            combat,
            target,
            target_alive,
            fixed_dt,
            emit_standard,
        );
        if rammer_hit_wall {
            self.dash_remaining = 0;
            combat.spawn_area(
                enemy_position,
                2.0,
                DamagePacket::new(
                    DamageSource {
                        entity: entity_id,
                        team: Team::Enemy,
                    },
                    attack_damage.kind,
                    attack_damage.amount,
                ),
            );
        }
        for event in events {
            if let AiEvent::Attack {
                origin,
                target,
                damage,
            } = event
            {
                match self.kind {
                    Biome4EnemyKind::Climber => {
                        if let Some(projectile) = &projectile {
                            combat.spawn_projectile(
                                Aabb::from_center(
                                    *origin,
                                    Vec2::new(projectile.radius, projectile.radius),
                                ),
                                Vec2::new(0.0, -projectile.speed),
                                *damage,
                                projectile.lifetime_ticks,
                                projectile.piercing,
                            );
                        }
                    }
                    Biome4EnemyKind::Catapult => {
                        let direction = (target.x - origin.x).signum();
                        self.shells.push(ArcShell {
                            body: Aabb::from_center(*origin, Vec2::new(0.16, 0.16)),
                            velocity: Vec2::new(direction * 6.0, 9.0),
                            remaining_ticks: SHELL_TICKS,
                            damage: *damage,
                        });
                    }
                    Biome4EnemyKind::Skater => self.mines.push(DropMine {
                        center: enemy_position,
                        radius: attack_range.min(1.8),
                        remaining_ticks: MINE_TICKS,
                        damage: *damage,
                    }),
                    Biome4EnemyKind::Rammer => {}
                }
            }
        }
        if self.kind == Biome4EnemyKind::Catapult {
            for shell in &mut self.shells {
                shell.velocity.y = (shell.velocity.y - 20.0 * fixed_dt).max(-20.0);
                let movement = world
                    .collision()
                    .move_body(shell.body, shell.velocity * fixed_dt);
                shell.body = movement.body;
                shell.remaining_ticks = shell.remaining_ticks.saturating_sub(1);
                if !movement.contacts.is_empty() || shell.remaining_ticks == 0 {
                    combat.spawn_area(center(shell.body), 1.5, shell.damage);
                    shell.remaining_ticks = 0;
                }
            }
            self.shells.retain(|shell| shell.remaining_ticks > 0);
        }
        if self.kind == Biome4EnemyKind::Skater {
            for mine in &mut self.mines {
                mine.remaining_ticks = mine.remaining_ticks.saturating_sub(1);
                if mine.remaining_ticks == 0 {
                    combat.spawn_area(mine.center, mine.radius, mine.damage);
                }
            }
            self.mines.retain(|mine| mine.remaining_ticks > 0);
        }
        events
    }

    pub fn apply_damage(&mut self, packet: DamagePacket) -> Result<DamageOutcome, DamageRejection> {
        self.actor.apply_damage(packet)
    }

    pub fn kind(&self) -> Biome4EnemyKind {
        self.kind
    }

    pub fn actor(&self) -> &EnemyActor {
        &self.actor
    }

    pub fn dash_ticks_remaining(&self) -> u16 {
        self.dash_remaining
    }

    pub fn shells(&self) -> &[ArcShell] {
        &self.shells
    }

    pub fn mines(&self) -> &[DropMine] {
        &self.mines
    }
}

pub fn validate_biome4_levels(levels: &[Level]) -> Result<(), Biome4EnemyError> {
    let mut fourth_levels = 0;
    for (index, level) in levels.iter().enumerate() {
        let biome_spawns: Vec<_> = level
            .spawns
            .iter()
            .filter(|spawn| Biome4EnemyKind::from_id(&spawn.enemy_id).is_some())
            .collect();
        if level.order != 4 {
            if let Some(spawn) = biome_spawns.first() {
                return Err(Biome4EnemyError(format!(
                    "levels[{index}].spawns: {} is exclusive to level 4",
                    spawn.enemy_id.0
                )));
            }
            continue;
        }
        fourth_levels += 1;
        let sequence: Vec<_> = biome_spawns
            .iter()
            .map(|spawn| Biome4EnemyKind::from_id(&spawn.enemy_id).unwrap())
            .collect();
        if sequence != Biome4EnemyKind::ALL {
            return Err(Biome4EnemyError(format!(
                "levels[{index}].spawns: expected Rammer, Climber, Catapult, Skater"
            )));
        }
    }
    if fourth_levels != 1 {
        return Err(Biome4EnemyError(format!(
            "expected exactly one level 4 with four biome 4 enemies, got {fourth_levels}"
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
    fn catalog_has_four_geometry_archetypes_within_budget() {
        let catalog = Biome4EnemyCatalog::load_embedded().unwrap();
        for kind in Biome4EnemyKind::ALL {
            let enemy = catalog.definition(kind).unwrap();
            assert!(enemy.health <= 130.0);
            assert!(enemy.attacks[0].damage.amount <= 22.0);
            assert_eq!(enemy.movement.kind, kind.movement());
        }
        assert!(
            catalog
                .definition(Biome4EnemyKind::Climber)
                .unwrap()
                .attacks[0]
                .projectile
                .is_some()
        );
    }

    #[test]
    fn rammer_rebounds_from_wall_and_emits_shockwave() {
        let catalog = Biome4EnemyCatalog::load_embedded().unwrap();
        let mut world = world();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(2.0, 1.0), Vec2::new(2.5, 5.0)));
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(Biome4EnemyKind::Rammer, EntityId(40), Vec2::new(0.0, 1.46))
            .unwrap();
        for _ in 0..50 {
            enemy.step(&world, &mut combat, target(0.5, 1.0), true, DT);
        }
        assert!(enemy.actor().body().max.x <= 2.001);
        assert!(
            combat.area_count() > 0,
            "body={:?} dash={} areas={}",
            enemy.actor().body(),
            enemy.dash_ticks_remaining(),
            combat.area_count()
        );
    }

    #[test]
    fn climber_jumps_and_fires_downward() {
        let catalog = Biome4EnemyCatalog::load_embedded().unwrap();
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(Biome4EnemyKind::Climber, EntityId(41), Vec2::new(0.0, 1.56))
            .unwrap();
        enemy.step(&world, &mut combat, target(0.0, 1.2), true, DT);
        enemy.step(&world, &mut combat, target(0.0, 1.2), true, DT);
        assert!(enemy.actor().character().velocity.y > 5.0);
        let mut health = Health::new(100, 0);
        for _ in 0..70 {
            enemy.step(&world, &mut combat, target(0.0, 1.2), true, DT);
            combat.step(DT);
            for hit in combat.events() {
                hit.apply(&mut health);
            }
        }
        assert!(
            health.current < 100,
            "body={:?} projectiles={} health={}",
            enemy.actor().body(),
            combat.projectile_count(),
            health.current
        );
    }

    #[test]
    fn catapult_shell_respects_floor_collision() {
        let catalog = Biome4EnemyCatalog::load_embedded().unwrap();
        let world = world();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(
                Biome4EnemyKind::Catapult,
                EntityId(42),
                Vec2::new(0.0, 1.56),
            )
            .unwrap();
        for _ in 0..37 {
            enemy.step(&world, &mut combat, target(5.0, 1.0), true, DT);
        }
        assert_eq!(enemy.shells().len(), 1);
        for _ in 0..60 {
            enemy.step(&world, &mut combat, target(5.0, 1.0), true, DT);
        }
        assert!(enemy.shells().is_empty());
        assert!(combat.area_count() > 0);
    }

    #[test]
    fn skater_drops_through_one_way_and_detonates_mine() {
        let catalog = Biome4EnemyCatalog::load_embedded().unwrap();
        let mut world = world();
        world.add_one_way(Aabb::new(Vec2::new(-3.0, 3.8), Vec2::new(3.0, 4.0)));
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = catalog
            .spawn(Biome4EnemyKind::Skater, EntityId(43), Vec2::new(0.0, 4.56))
            .unwrap();
        enemy.step(&world, &mut combat, target(1.5, 3.0), true, DT);
        for _ in 0..14 {
            enemy.step(&world, &mut combat, target(1.5, 3.0), true, DT);
        }
        assert!(enemy.actor().body().min.y < 3.8);
        for _ in 0..30 {
            enemy.step(&world, &mut combat, target(1.5, 3.0), true, DT);
        }
        assert_eq!(enemy.mines().len(), 1);
        for _ in 0..30 {
            enemy.step(&world, &mut combat, target(1.5, 3.0), true, DT);
        }
        assert!(combat.area_count() > 0);
    }

    #[test]
    fn damage_uses_shared_health_rules() {
        let catalog = Biome4EnemyCatalog::load_embedded().unwrap();
        let mut enemy = catalog
            .spawn(Biome4EnemyKind::Rammer, EntityId(44), Vec2::ZERO)
            .unwrap();
        enemy
            .apply_damage(DamagePacket::new(
                DamageSource {
                    entity: EntityId(1),
                    team: Team::Player,
                },
                DamageType::Kinetic,
                10.0,
            ))
            .unwrap();
        assert_eq!(enemy.actor().ai().health().current, 85);
    }
}
