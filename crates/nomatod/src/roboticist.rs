use syringa_p::physics::{Aabb, Vec2};

use crate::combat::{CombatWorld, DamagePacket, DamageSource};
use crate::content::{DamageType, GaitStyle, MovementProfile};
use crate::movement::MovementParameters;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IvoProfile;

impl IvoProfile {
    pub const MAXIMUM_HEALTH: u32 = 105;
    pub const DRONE_HIVE_COMPATIBILITY: f32 = 1.20;

    pub fn movement_profile() -> MovementProfile {
        MovementProfile {
            run_speed: 7.5,
            ground_acceleration: 50.0,
            air_control: 0.55,
            jump_speed: 12.0,
            gait: GaitStyle::Mechanical,
        }
    }

    pub fn movement_parameters() -> MovementParameters {
        MovementParameters::from_profile(&Self::movement_profile())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RoboticistInput {
    pub deploy_pressed: bool,
    pub recall_pressed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DroneEvent {
    Deployed(u8),
    LimitRejected,
    Fired(u8),
    Expired(u8),
    Recalled,
}

#[derive(Debug, Clone)]
struct Drone {
    id: u8,
    position: Vec2,
    lifetime: u32,
    fire_cooldown: u32,
}

#[derive(Debug, Clone)]
pub struct RoboticistCombat {
    drones: Vec<Drone>,
    battery: f32,
    next_id: u8,
}

impl RoboticistCombat {
    pub const MAX_DRONES: usize = 2;
    pub const DRONE_LIFETIME: u32 = 600;
    pub const DEPLOY_COST: f32 = 20.0;

    pub fn new() -> Self {
        Self {
            drones: Vec::with_capacity(Self::MAX_DRONES),
            battery: 100.0,
            next_id: 0,
        }
    }

    pub fn tick(
        &mut self,
        combat: &mut CombatWorld,
        caster: Vec2,
        target: Option<Vec2>,
        input: RoboticistInput,
        source: DamageSource,
    ) -> Vec<DroneEvent> {
        let mut events = Vec::new();
        self.battery = (self.battery + 0.1).min(100.0);
        if input.recall_pressed && !self.drones.is_empty() {
            self.drones.clear();
            events.push(DroneEvent::Recalled);
        }
        if input.deploy_pressed {
            if self.drones.len() >= Self::MAX_DRONES {
                events.push(DroneEvent::LimitRejected);
            } else if self.battery >= Self::DEPLOY_COST {
                self.next_id = self.next_id.wrapping_add(1);
                let id = self.next_id;
                self.drones.push(Drone {
                    id,
                    position: caster + Vec2::new(0.0, 1.0),
                    lifetime: Self::DRONE_LIFETIME,
                    fire_cooldown: 1,
                });
                self.battery -= Self::DEPLOY_COST;
                events.push(DroneEvent::Deployed(id));
            }
        }
        let dt = 1.0 / 60.0;
        for drone in &mut self.drones {
            let destination = target.unwrap_or(caster + Vec2::new(-1.0, 1.0));
            let desired = normalized(destination - drone.position) * 5.0;
            let movement = combat.collision.move_body(
                Aabb::from_center(drone.position, Vec2::new(0.35, 0.2)),
                desired * dt,
            );
            drone.position = Vec2::new(
                (movement.body.min.x + movement.body.max.x) * 0.5,
                (movement.body.min.y + movement.body.max.y) * 0.5,
            );
            drone.fire_cooldown = drone.fire_cooldown.saturating_sub(1);
            if let Some(target) = target {
                let delta = target - drone.position;
                if delta.x * delta.x + delta.y * delta.y <= 144.0 && drone.fire_cooldown == 0 {
                    let mut damage = DamagePacket::new(source, DamageType::Electric, 8.0);
                    damage.specialization_multiplier = IvoProfile::DRONE_HIVE_COMPATIBILITY;
                    combat.spawn_projectile(
                        Aabb::from_center(drone.position, Vec2::new(0.08, 0.08)),
                        normalized(delta) * 18.0,
                        damage,
                        90,
                        0,
                    );
                    drone.fire_cooldown = 30;
                    events.push(DroneEvent::Fired(drone.id));
                }
            }
            drone.lifetime = drone.lifetime.saturating_sub(1);
        }
        let expired: Vec<u8> = self
            .drones
            .iter()
            .filter(|drone| drone.lifetime == 0)
            .map(|drone| drone.id)
            .collect();
        self.drones.retain(|drone| drone.lifetime > 0);
        for id in expired {
            events.push(DroneEvent::Expired(id));
        }
        events
    }

    pub fn drone_count(&self) -> usize {
        self.drones.len()
    }

    pub fn drone_positions(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.drones.iter().map(|drone| drone.position)
    }

    pub fn battery(&self) -> f32 {
        self.battery
    }
}

impl Default for RoboticistCombat {
    fn default() -> Self {
        Self::new()
    }
}

fn normalized(vector: Vec2) -> Vec2 {
    let length = (vector.x * vector.x + vector.y * vector.y).sqrt();
    if length > f32::EPSILON && length.is_finite() {
        vector * length.recip()
    } else {
        Vec2::ZERO
    }
}

#[cfg(test)]
mod tests {
    use crate::combat::{CombatTarget, DamageTarget, EntityId, Team};
    use syringa_p::physics::CollisionWorld;

    use super::*;

    fn source() -> DamageSource {
        DamageSource {
            entity: EntityId(1),
            team: Team::Player,
        }
    }

    #[test]
    fn profile_matches_ivo_design() {
        let profile = IvoProfile::movement_profile();
        assert_eq!(IvoProfile::MAXIMUM_HEALTH, 105);
        assert_eq!(profile.run_speed, 7.5);
        assert_eq!(profile.ground_acceleration, 50.0);
        assert_eq!(profile.air_control, 0.55);
        assert_eq!(profile.jump_speed, 12.0);
        assert_eq!(profile.gait, GaitStyle::Mechanical);
    }

    #[test]
    fn deployment_limit_battery_and_recall_are_enforced() {
        let mut ivo = RoboticistCombat::new();
        let mut combat = CombatWorld::new(CollisionWorld::new());
        for _ in 0..2 {
            ivo.tick(
                &mut combat,
                Vec2::ZERO,
                None,
                RoboticistInput {
                    deploy_pressed: true,
                    ..Default::default()
                },
                source(),
            );
        }
        assert_eq!(ivo.drone_count(), 2);
        assert!(ivo.battery() <= 60.1);
        let events = ivo.tick(
            &mut combat,
            Vec2::ZERO,
            None,
            RoboticistInput {
                deploy_pressed: true,
                ..Default::default()
            },
            source(),
        );
        assert!(events.contains(&DroneEvent::LimitRejected));
        let events = ivo.tick(
            &mut combat,
            Vec2::ZERO,
            None,
            RoboticistInput {
                recall_pressed: true,
                ..Default::default()
            },
            source(),
        );
        assert!(events.contains(&DroneEvent::Recalled));
        assert_eq!(ivo.drone_count(), 0);
    }

    #[test]
    fn drone_fires_electric_projectile_at_target_without_blocking_player() {
        let mut ivo = RoboticistCombat::new();
        let mut combat = CombatWorld::new(CollisionWorld::new());
        combat.insert_target(CombatTarget {
            damage: DamageTarget::new(EntityId(2), Team::Enemy),
            body: Aabb::new(Vec2::new(4.0, 0.0), Vec2::new(5.0, 2.0)),
        });
        ivo.tick(
            &mut combat,
            Vec2::ZERO,
            Some(Vec2::new(4.5, 1.0)),
            RoboticistInput {
                deploy_pressed: true,
                ..Default::default()
            },
            source(),
        );
        let player_path = combat.collision.move_body(
            Aabb::new(Vec2::ZERO, Vec2::new(0.85, 1.9)),
            Vec2::new(8.0, 0.0),
        );
        assert_eq!(player_path.body.min.x, 8.0);
        for _ in 0..120 {
            ivo.tick(
                &mut combat,
                Vec2::ZERO,
                Some(Vec2::new(4.5, 1.0)),
                RoboticistInput::default(),
                source(),
            );
            combat.step(1.0 / 60.0);
            if !combat.events().is_empty() {
                break;
            }
        }
        assert_eq!(combat.events().len(), 1);
        assert_eq!(combat.events()[0].kind, DamageType::Electric);
    }

    #[test]
    fn drones_obey_wall_collision_and_expire() {
        let mut collision = CollisionWorld::new();
        collision.add_solid(Aabb::new(Vec2::new(2.0, 0.0), Vec2::new(3.0, 8.0)));
        let mut combat = CombatWorld::new(collision);
        let mut ivo = RoboticistCombat::new();
        ivo.tick(
            &mut combat,
            Vec2::ZERO,
            Some(Vec2::new(8.0, 1.0)),
            RoboticistInput {
                deploy_pressed: true,
                ..Default::default()
            },
            source(),
        );
        for _ in 0..120 {
            ivo.tick(
                &mut combat,
                Vec2::ZERO,
                Some(Vec2::new(8.0, 1.0)),
                RoboticistInput::default(),
                source(),
            );
        }
        assert!(ivo.drone_positions().next().unwrap().x < 2.0);
        let mut expired = false;
        for _ in 0..600 {
            let events = ivo.tick(
                &mut combat,
                Vec2::ZERO,
                None,
                RoboticistInput::default(),
                source(),
            );
            expired |= events
                .iter()
                .any(|event| matches!(event, DroneEvent::Expired(_)));
        }
        assert!(expired);
        assert_eq!(ivo.drone_count(), 0);
    }
}
