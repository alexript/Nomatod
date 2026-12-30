use syringa_p::physics::{Aabb, Vec2};

use crate::combat::{CombatWorld, DamagePacket, DamageSource};
use crate::content::{DamageType, GaitStyle, MovementProfile};
use crate::movement::MovementParameters;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TessaProfile;

impl TessaProfile {
    pub const MAXIMUM_HEALTH: u32 = 125;
    pub const GRENADE_MORTAR_COMPATIBILITY: f32 = 1.20;

    pub fn movement_profile() -> MovementProfile {
        MovementProfile {
            run_speed: 6.5,
            ground_acceleration: 45.0,
            air_control: 0.45,
            jump_speed: 11.8,
            gait: GaitStyle::Heavy,
        }
    }

    pub fn movement_parameters() -> MovementParameters {
        MovementParameters::from_profile(&Self::movement_profile())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BombardierInput {
    pub fire: bool,
    pub special_pressed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BombardierEvent {
    Launched { charge: u32 },
    ClusterLaunched,
    Exploded { position: Vec2, radius: f32 },
}

#[derive(Debug, Clone)]
struct Shell {
    position: Vec2,
    velocity: Vec2,
    fuse: u32,
    radius: f32,
    damage: DamagePacket,
}

#[derive(Debug, Clone)]
pub struct BombardierCombat {
    ammo: u32,
    cooldown: u32,
    charge: u32,
    fire_was_down: bool,
    shells: Vec<Shell>,
}

impl BombardierCombat {
    pub const MAX_AMMO: u32 = 6;
    pub const MAX_CHARGE: u32 = 45;
    pub const BLAST_RADIUS: f32 = 2.8;
    pub const ARMOR_MULTIPLIER: f32 = 1.35;

    pub fn new() -> Self {
        Self {
            ammo: Self::MAX_AMMO,
            cooldown: 0,
            charge: 0,
            fire_was_down: false,
            shells: Vec::new(),
        }
    }

    pub fn tick(
        &mut self,
        combat: &mut CombatWorld,
        origin: Vec2,
        input: BombardierInput,
        source: DamageSource,
    ) -> Vec<BombardierEvent> {
        self.cooldown = self.cooldown.saturating_sub(1);
        let released = !input.fire && self.fire_was_down;
        if input.fire {
            self.charge = (self.charge + 1).min(Self::MAX_CHARGE);
        }
        let mut events = Vec::new();
        if released {
            if self.cooldown == 0 && self.ammo > 0 {
                self.spawn_shell(origin, self.charge, 0, source, Self::BLAST_RADIUS, 35.0);
                self.ammo -= 1;
                self.cooldown = 24;
                events.push(BombardierEvent::Launched {
                    charge: self.charge,
                });
            }
            self.charge = 0;
        }
        if input.special_pressed && self.cooldown == 0 && self.ammo >= 2 {
            for (charge, damage) in [(12, 20.0), (28, 20.0), (42, 20.0)] {
                self.spawn_shell(origin, charge, 1, source, 1.9, damage);
            }
            self.ammo -= 2;
            self.cooldown = 45;
            events.push(BombardierEvent::ClusterLaunched);
        }
        self.fire_was_down = input.fire;

        let dt = 1.0 / 60.0;
        let mut exploded = Vec::new();
        for (index, shell) in self.shells.iter_mut().enumerate() {
            shell.velocity.y -= 18.0 * dt;
            let movement = combat.collision.move_body(
                Aabb::from_center(shell.position, Vec2::new(0.12, 0.12)),
                shell.velocity * dt,
            );
            shell.position = Vec2::new(
                (movement.body.min.x + movement.body.max.x) * 0.5,
                (movement.body.min.y + movement.body.max.y) * 0.5,
            );
            shell.fuse = shell.fuse.saturating_sub(1);
            if !movement.contacts.is_empty() || shell.fuse == 0 {
                exploded.push(index);
            }
        }
        for index in exploded.into_iter().rev() {
            let shell = self.shells.remove(index);
            combat.spawn_area(shell.position, shell.radius, shell.damage);
            events.push(BombardierEvent::Exploded {
                position: shell.position,
                radius: shell.radius,
            });
        }
        events
    }

    pub fn reload(&mut self) {
        self.ammo = Self::MAX_AMMO;
    }

    pub fn ammo(&self) -> u32 {
        self.ammo
    }

    pub fn charge(&self) -> u32 {
        self.charge
    }

    pub fn cooldown(&self) -> u32 {
        self.cooldown
    }

    pub fn shell_positions(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.shells.iter().map(|shell| shell.position)
    }

    fn spawn_shell(
        &mut self,
        origin: Vec2,
        charge: u32,
        spread: i32,
        source: DamageSource,
        radius: f32,
        amount: f32,
    ) {
        let charge = charge as f32;
        let mut damage = DamagePacket::new(source, DamageType::Explosive, amount);
        damage.specialization_multiplier =
            TessaProfile::GRENADE_MORTAR_COMPATIBILITY * Self::ARMOR_MULTIPLIER;
        self.shells.push(Shell {
            position: origin,
            velocity: Vec2::new(9.0 + charge * 0.14, 7.0 + charge * 0.12 + spread as f32),
            fuse: 180,
            radius,
            damage,
        });
    }
}

impl Default for BombardierCombat {
    fn default() -> Self {
        Self::new()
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
    fn profile_matches_tessa_design() {
        let profile = TessaProfile::movement_profile();
        assert_eq!(TessaProfile::MAXIMUM_HEALTH, 125);
        assert_eq!(profile.run_speed, 6.5);
        assert_eq!(profile.ground_acceleration, 45.0);
        assert_eq!(profile.air_control, 0.45);
        assert_eq!(profile.jump_speed, 11.8);
        assert_eq!(profile.gait, GaitStyle::Heavy);
    }

    #[test]
    fn charge_controls_arc_and_ammo_cooldown_limit_fire() {
        let mut tessa = BombardierCombat::new();
        let mut combat = CombatWorld::new(CollisionWorld::new());
        for _ in 0..20 {
            tessa.tick(
                &mut combat,
                Vec2::ZERO,
                BombardierInput {
                    fire: true,
                    ..Default::default()
                },
                source(),
            );
        }
        let events = tessa.tick(
            &mut combat,
            Vec2::ZERO,
            BombardierInput::default(),
            source(),
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, BombardierEvent::Launched { charge: 20 }))
        );
        assert_eq!(tessa.ammo(), 5);
        assert_eq!(tessa.cooldown(), 24);
        for _ in 0..10 {
            tessa.tick(
                &mut combat,
                Vec2::ZERO,
                BombardierInput {
                    fire: true,
                    ..Default::default()
                },
                source(),
            );
        }
        assert!(
            tessa
                .tick(
                    &mut combat,
                    Vec2::ZERO,
                    BombardierInput::default(),
                    source()
                )
                .is_empty()
        );
    }

    #[test]
    fn shell_detonates_on_floor_and_hits_group_with_explosive_damage() {
        let mut collision = CollisionWorld::new();
        collision.add_solid(Aabb::new(Vec2::new(-10.0, -1.0), Vec2::new(30.0, 0.0)));
        let mut combat = CombatWorld::new(collision);
        for (id, x) in [(2, 5.0), (3, 6.0)] {
            combat.insert_target(CombatTarget {
                damage: DamageTarget::new(EntityId(id), Team::Enemy),
                body: Aabb::new(Vec2::new(x, 0.0), Vec2::new(x + 1.0, 2.0)),
            });
        }
        let mut tessa = BombardierCombat::new();
        tessa.tick(
            &mut combat,
            Vec2::new(0.0, 1.0),
            BombardierInput {
                fire: true,
                ..Default::default()
            },
            source(),
        );
        tessa.tick(
            &mut combat,
            Vec2::new(0.0, 1.0),
            BombardierInput::default(),
            source(),
        );
        let mut hit_count = 0;
        for _ in 0..180 {
            tessa.tick(
                &mut combat,
                Vec2::ZERO,
                BombardierInput::default(),
                source(),
            );
            combat.step(1.0 / 60.0);
            hit_count += combat.events().len();
            if hit_count >= 2 {
                break;
            }
        }
        assert_eq!(hit_count, 2);
        assert!(
            combat
                .events()
                .iter()
                .all(|event| event.kind == DamageType::Explosive)
        );
    }

    #[test]
    fn wall_collision_stops_shell_before_targets_behind_it() {
        let mut collision = CollisionWorld::new();
        collision.add_solid(Aabb::new(Vec2::new(2.0, 0.0), Vec2::new(3.0, 8.0)));
        let mut combat = CombatWorld::new(collision);
        combat.insert_target(CombatTarget {
            damage: DamageTarget::new(EntityId(2), Team::Enemy),
            body: Aabb::new(Vec2::new(8.0, 0.0), Vec2::new(9.0, 2.0)),
        });
        let mut tessa = BombardierCombat::new();
        tessa.tick(
            &mut combat,
            Vec2::ZERO,
            BombardierInput {
                fire: true,
                ..Default::default()
            },
            source(),
        );
        tessa.tick(
            &mut combat,
            Vec2::ZERO,
            BombardierInput::default(),
            source(),
        );
        for _ in 0..180 {
            tessa.tick(
                &mut combat,
                Vec2::ZERO,
                BombardierInput::default(),
                source(),
            );
            combat.step(1.0 / 60.0);
        }
        assert!(combat.events().is_empty());
    }
}
