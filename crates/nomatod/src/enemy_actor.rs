use syringa_p::physics::{Aabb, Vec2};
use syringa_p::platform::{KinematicCharacter, PlatformWorld};

use crate::combat::{CombatTarget, CombatWorld, DamageRejection, EntityId};
use crate::content::{Attack, Enemy, EnemyMovement, EnemyMovementKind};
use crate::enemy_ai::{AiEvent, AiParameters, AiState, EnemyAi, TargetObservation};
use crate::health::DamageOutcome;

#[derive(Debug, Clone, PartialEq)]
pub struct EnemyBehavior {
    pub movement: EnemyMovement,
    pub attack: Attack,
    pub patrol_radius: f32,
    pub gravity: f32,
    pub max_fall_speed: f32,
}

#[derive(Debug, Clone)]
pub struct EnemyActor {
    ai: EnemyAi,
    character: KinematicCharacter,
    behavior: EnemyBehavior,
    home: Vec2,
    patrol_direction: f32,
}

impl EnemyActor {
    pub fn from_resource(id: EntityId, body: Aabb, enemy: &Enemy) -> Self {
        let attack = enemy.attacks[0].clone();
        let ai = AiParameters::from_resource(enemy.behavior.ai, &attack);
        let behavior = EnemyBehavior {
            movement: enemy.movement.clone(),
            attack,
            patrol_radius: enemy.behavior.patrol_radius,
            gravity: enemy.behavior.gravity,
            max_fall_speed: enemy.behavior.max_fall_speed,
        };
        Self::new(id, body, enemy.health.round() as u32, ai, behavior)
    }

    pub fn new(
        id: EntityId,
        body: Aabb,
        maximum_health: u32,
        mut ai_parameters: AiParameters,
        behavior: EnemyBehavior,
    ) -> Self {
        ai_parameters.attack_range = behavior.attack.range;
        ai_parameters.recover_ticks = behavior.attack.cooldown_ticks as u16;
        ai_parameters.attack_damage = behavior.attack.damage.amount;
        ai_parameters.attack_damage_kind = behavior.attack.damage.kind;
        let home = center(body);
        Self {
            ai: EnemyAi::new(id, home, maximum_health, ai_parameters),
            character: KinematicCharacter::new(body),
            behavior,
            home,
            patrol_direction: 1.0,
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
        self.step_with_attacks(world, combat, target, target_alive, fixed_dt, true)
    }

    pub fn step_with_attacks(
        &mut self,
        world: &PlatformWorld,
        combat: &mut CombatWorld,
        target: CombatTarget,
        target_alive: bool,
        fixed_dt: f32,
        emit_attacks: bool,
    ) -> &[AiEvent] {
        self.ai.set_position(center(self.character.body));
        let target_position = center(target.body);
        let line_of_sight = has_line_of_sight(world, self.ai.position(), target_position);
        let events = self.ai.step(TargetObservation {
            position: target_position,
            alive: target_alive,
            line_of_sight,
        });
        if target_alive {
            combat.insert_target(target);
        } else {
            combat.remove_target(target.damage.entity);
        }
        let attacks: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                AiEvent::Attack {
                    origin,
                    target,
                    damage,
                } if emit_attacks => Some((*origin, *target, *damage)),
                _ => None,
            })
            .collect();
        for (origin, attack_target, damage) in attacks {
            self.spawn_attack(combat, origin, attack_target, damage);
        }

        if self.ai.state() != AiState::Dead {
            let desired_velocity = match self.behavior.movement.kind {
                EnemyMovementKind::Ground => self.ground_velocity(world, fixed_dt),
                EnemyMovementKind::Flying => self.flying_velocity(fixed_dt),
                EnemyMovementKind::Stationary => Vec2::ZERO,
            };
            self.character.step(world, desired_velocity, fixed_dt);
            self.ai.set_position(center(self.character.body));
        }
        self.ai.events()
    }

    pub fn apply_damage(
        &mut self,
        packet: crate::combat::DamagePacket,
    ) -> Result<DamageOutcome, DamageRejection> {
        self.ai.apply_damage(packet)
    }

    pub fn ai(&self) -> &EnemyAi {
        &self.ai
    }

    pub fn body(&self) -> Aabb {
        self.character.body
    }

    pub fn character(&self) -> &KinematicCharacter {
        &self.character
    }

    pub fn character_mut(&mut self) -> &mut KinematicCharacter {
        &mut self.character
    }

    pub fn behavior(&self) -> &EnemyBehavior {
        &self.behavior
    }

    fn ground_velocity(&mut self, world: &PlatformWorld, fixed_dt: f32) -> Vec2 {
        let intent = self.ai.intent();
        let mut direction = if intent.can_move {
            match intent.target {
                Some(target) => {
                    let delta = target.x - self.ai.position().x;
                    if delta.abs() > self.behavior.attack.range * 0.6 {
                        delta.signum()
                    } else {
                        0.0
                    }
                }
                None => self.patrol_direction(),
            }
        } else {
            0.0
        };

        let body = self.character.body;
        if direction != 0.0 && self.character.grounded {
            let probe_distance = (body.max.x - body.min.x) * 0.65 + 0.1;
            let probe = body.translated(Vec2::new(direction * probe_distance, 0.0));
            let can_drop_to_target = intent.target.is_some_and(|target| target.y < body.max.y);
            if world.support(probe, true).is_none() && !can_drop_to_target {
                self.patrol_direction = -direction;
                direction = 0.0;
            }
        }

        let speed = self.behavior.movement.speed;
        let horizontal = approach(
            self.character.velocity.x,
            direction * speed,
            self.behavior.movement.acceleration * fixed_dt,
        );
        let mut vertical = self.character.velocity.y;
        let target_above = intent
            .target
            .is_some_and(|target| target.y > body.max.y + 0.25);
        let wall_ahead = direction != 0.0
            && world
                .collision()
                .sweep_solids(body, Vec2::new(direction * 0.12, 0.0))
                .is_some();
        if self.character.grounded && direction != 0.0 && (target_above || wall_ahead) {
            if let Some(jump_speed) = self.behavior.movement.jump_speed {
                vertical = jump_speed;
                self.character.grounded = false;
                self.character.riding = None;
            }
        }
        vertical = (vertical - self.behavior.gravity * fixed_dt).max(-self.behavior.max_fall_speed);
        Vec2::new(horizontal, vertical)
    }

    fn flying_velocity(&self, fixed_dt: f32) -> Vec2 {
        let intent = self.ai.intent();
        let desired = if intent.can_move {
            match intent.target {
                Some(target) => {
                    normalized(target - self.ai.position()) * self.behavior.movement.speed
                }
                None => Vec2::ZERO,
            }
        } else {
            Vec2::ZERO
        };
        let change = self.behavior.movement.acceleration * fixed_dt;
        Vec2::new(
            approach(self.character.velocity.x, desired.x, change),
            approach(self.character.velocity.y, desired.y, change),
        )
    }

    fn patrol_direction(&mut self) -> f32 {
        let offset = self.ai.position().x - self.home.x;
        let radius = self.behavior.patrol_radius.max(0.0);
        if offset >= radius {
            self.patrol_direction = -1.0;
        } else if offset <= -radius {
            self.patrol_direction = 1.0;
        }
        self.patrol_direction
    }

    fn spawn_attack(
        &self,
        combat: &mut CombatWorld,
        origin: Vec2,
        target: Vec2,
        damage: crate::combat::DamagePacket,
    ) {
        if let Some(projectile) = &self.behavior.attack.projectile {
            let body = Aabb::from_center(origin, Vec2::new(projectile.radius, projectile.radius));
            combat.spawn_projectile(
                body,
                normalized(target - origin) * projectile.speed,
                damage,
                projectile.lifetime_ticks,
                projectile.piercing,
            );
        } else {
            let width = self.behavior.attack.range.max(0.1);
            let height = self.character.body.max.y - self.character.body.min.y;
            let direction = if target.x >= origin.x { 1.0 } else { -1.0 };
            let center = Vec2::new(origin.x + direction * width * 0.5, origin.y);
            combat.spawn_melee(
                Aabb::from_center(center, Vec2::new(width * 0.5, height * 0.5)),
                damage,
                self.ai.parameters().attack_ticks.max(1) as u32,
            );
        }
    }
}

pub fn has_line_of_sight(world: &PlatformWorld, from: Vec2, to: Vec2) -> bool {
    let point = Aabb::from_center(from, Vec2::new(0.0001, 0.0001));
    world.collision().sweep_solids(point, to - from).is_none()
}

fn center(body: Aabb) -> Vec2 {
    Vec2::new(
        (body.min.x + body.max.x) * 0.5,
        (body.min.y + body.max.y) * 0.5,
    )
}

fn normalized(vector: Vec2) -> Vec2 {
    let length_squared = vector.x * vector.x + vector.y * vector.y;
    if length_squared <= f32::EPSILON || !length_squared.is_finite() {
        Vec2::ZERO
    } else {
        vector * length_squared.sqrt().recip()
    }
}

fn approach(current: f32, target: f32, maximum_delta: f32) -> f32 {
    if current < target {
        (current + maximum_delta).min(target)
    } else {
        (current - maximum_delta).max(target)
    }
}

#[cfg(test)]
mod tests {
    use crate::combat::{DamageTarget, Team};
    use crate::content::{Damage, Projectile, VectorAppearance};
    use crate::health::Health;

    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn movement(kind: EnemyMovementKind) -> EnemyMovement {
        EnemyMovement {
            kind,
            speed: 4.0,
            acceleration: 30.0,
            jump_speed: Some(10.0),
        }
    }

    fn attack(projectile: Option<Projectile>) -> Attack {
        Attack {
            name: "enemy.test.attack".to_owned(),
            damage: Damage {
                amount: 15.0,
                kind: crate::content::DamageType::Electric,
            },
            cooldown_ticks: 30,
            range: 2.0,
            projectile,
        }
    }

    fn actor(kind: EnemyMovementKind, body: Aabb, attack: Attack) -> EnemyActor {
        EnemyActor::new(
            EntityId(10),
            body,
            40,
            AiParameters {
                detection_range: 20.0,
                field_of_view_degrees: 360.0,
                telegraph_ticks: 1,
                attack_ticks: 2,
                invulnerability_ticks: 0,
                ..AiParameters::default()
            },
            EnemyBehavior {
                movement: movement(kind),
                attack,
                patrol_radius: 4.0,
                gravity: 35.0,
                max_fall_speed: 20.0,
            },
        )
    }

    fn room() -> PlatformWorld {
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
    fn resource_behavior_drives_ai_attack_and_movement_parameters() {
        let enemy: Enemy = serde_json::from_str(
            r#"{
                "id": "enemy.resource",
                "name": "enemy.resource.name",
                "boss": false,
                "health": 42.0,
                "movement": {"kind": "ground", "speed": 5.0, "acceleration": 24.0, "jump_speed": 9.0},
                "behavior": {
                    "patrol_radius": 3.5,
                    "gravity": 28.0,
                    "max_fall_speed": 16.0,
                    "ai": {
                        "detection_range": 18.0,
                        "field_of_view_degrees": 270.0,
                        "memory_ticks": 120,
                        "telegraph_ticks": 24,
                        "attack_ticks": 4,
                        "hurt_ticks": 10,
                        "invulnerability_ticks": 6
                    }
                },
                "attacks": [{
                    "name": "enemy.resource.attack",
                    "damage": {"amount": 12.0, "kind": "electric"},
                    "cooldown_ticks": 45,
                    "range": 3.0,
                    "projectile": null
                }],
                "appearance": {"shapes": []},
                "drops": []
            }"#,
        )
        .unwrap();
        let actor = EnemyActor::from_resource(
            EntityId(10),
            Aabb::from_center(Vec2::ZERO, Vec2::new(0.5, 0.5)),
            &enemy,
        );
        let ai = actor.ai().parameters();
        assert_eq!(ai.detection_range, 18.0);
        assert_eq!(ai.field_of_view_degrees, 270.0);
        assert_eq!(ai.memory_ticks, 120);
        assert_eq!(ai.telegraph_ticks, 24);
        assert_eq!(ai.attack_ticks, 4);
        assert_eq!(ai.hurt_ticks, 10);
        assert_eq!(ai.invulnerability_ticks, 6);
        assert_eq!(ai.attack_range, 3.0);
        assert_eq!(ai.recover_ticks, 45);
        assert_eq!(ai.attack_damage, 12.0);
        assert_eq!(ai.attack_damage_kind, crate::content::DamageType::Electric);
        assert_eq!(actor.behavior().patrol_radius, 3.5);
        assert_eq!(actor.behavior().gravity, 28.0);
        assert_eq!(actor.behavior().max_fall_speed, 16.0);
        assert_eq!(actor.behavior().movement.speed, 5.0);
    }

    #[test]
    fn ground_enemy_patrols_without_walking_off_a_ledge() {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-5.0, 0.0), Vec2::new(3.0, 1.0)));
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = actor(
            EnemyMovementKind::Ground,
            Aabb::new(Vec2::new(1.5, 1.0), Vec2::new(2.5, 2.5)),
            attack(None),
        );
        for _ in 0..180 {
            enemy.step(&world, &mut combat, target(-20.0, 1.0), false, DT);
        }
        assert!(enemy.body().max.x <= 3.001);
        assert!(enemy.character().grounded);
        assert_eq!(enemy.body().min.y, 1.0);
    }

    #[test]
    fn ground_enemy_jumps_over_geometry_while_pursuing() {
        let mut world = room();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(2.0, 1.0), Vec2::new(3.0, 2.0)));
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = actor(
            EnemyMovementKind::Ground,
            Aabb::new(Vec2::new(0.0, 1.0), Vec2::new(1.0, 2.5)),
            attack(None),
        );
        let mut jumped = false;
        for _ in 0..100 {
            enemy.step(&world, &mut combat, target(6.0, 1.0), true, DT);
            jumped |= enemy.body().min.y > 1.1;
        }
        assert!(jumped);
        assert!(
            enemy.body().min.x > 3.0,
            "body={:?} velocity={:?} state={:?}",
            enemy.body(),
            enemy.character().velocity,
            enemy.ai().state()
        );
    }

    #[test]
    fn flying_enemy_moves_toward_visible_target_and_stationary_one_does_not() {
        let world = room();
        let mut combat = CombatWorld::new(world.collision().clone());
        let body = Aabb::new(Vec2::new(0.0, 4.0), Vec2::new(1.0, 5.0));
        let mut flying = actor(EnemyMovementKind::Flying, body, attack(None));
        let mut stationary = actor(EnemyMovementKind::Stationary, body, attack(None));
        for _ in 0..30 {
            flying.step(&world, &mut combat, target(6.0, 5.0), true, DT);
            stationary.step(&world, &mut combat, target(6.0, 5.0), true, DT);
        }
        assert!(flying.body().min.x > 1.0);
        assert!(flying.body().min.y > 4.0);
        assert_eq!(stationary.body(), body);
    }

    #[test]
    fn walls_block_enemy_sensors() {
        let mut world = room();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(2.0, 1.0), Vec2::new(3.0, 6.0)));
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = actor(
            EnemyMovementKind::Stationary,
            Aabb::new(Vec2::new(0.0, 1.0), Vec2::new(1.0, 2.5)),
            attack(None),
        );
        enemy.step(&world, &mut combat, target(5.0, 1.0), true, DT);
        assert_eq!(enemy.ai().state(), AiState::Idle);
        assert!(!enemy.ai().target_visible());
    }

    #[test]
    fn projectile_attack_event_uses_shared_combat_damage() {
        let world = room();
        let mut combat = CombatWorld::new(world.collision().clone());
        let projectile = Projectile {
            speed: 12.0,
            radius: 0.1,
            lifetime_ticks: 30,
            piercing: 0,
            appearance: VectorAppearance { shapes: Vec::new() },
        };
        let mut enemy = actor(
            EnemyMovementKind::Stationary,
            Aabb::new(Vec2::new(0.0, 1.0), Vec2::new(1.0, 2.5)),
            attack(Some(projectile)),
        );
        let player = target(1.5, 1.0);
        let mut health = Health::new(100, 0);
        for _ in 0..8 {
            enemy.step(&world, &mut combat, player, true, DT);
            combat.step(DT);
            for hit in combat.events() {
                hit.apply(&mut health);
            }
        }
        assert_eq!(health.current, 85);
        assert_eq!(combat.projectile_count(), 0);
    }

    #[test]
    fn melee_attack_event_respects_telegraph_and_damage_rules() {
        let world = room();
        let mut combat = CombatWorld::new(world.collision().clone());
        let mut enemy = actor(
            EnemyMovementKind::Stationary,
            Aabb::new(Vec2::new(0.0, 1.0), Vec2::new(1.0, 2.5)),
            attack(None),
        );
        let player = target(1.0, 1.0);
        let mut health = Health::new(100, 0);
        enemy.step(&world, &mut combat, player, true, DT);
        combat.step(DT);
        assert_eq!(health.current, 100);
        enemy.step(&world, &mut combat, player, true, DT);
        combat.step(DT);
        for hit in combat.events() {
            hit.apply(&mut health);
        }
        assert_eq!(health.current, 85);
    }
}
