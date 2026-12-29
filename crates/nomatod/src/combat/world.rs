use std::collections::{BTreeMap, BTreeSet};

use syringa_p::physics::{Aabb, CollisionWorld, Vec2, sweep_aabb};

use super::{DamagePacket, DamageTarget, EntityId, HitEvent, calculate_hit};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombatTarget {
    pub damage: DamageTarget,
    pub body: Aabb,
}

#[derive(Debug, Clone)]
pub struct Projectile {
    pub id: u64,
    pub body: Aabb,
    pub velocity: Vec2,
    pub damage: DamagePacket,
    pub lifetime_ticks: u32,
    pub piercing_remaining: u16,
    hit_targets: BTreeSet<EntityId>,
    active: bool,
}

#[derive(Debug, Clone)]
pub struct MeleeAttack {
    pub hurtbox: Aabb,
    pub damage: DamagePacket,
    pub remaining_ticks: u32,
    hit_targets: BTreeSet<EntityId>,
}

#[derive(Debug, Clone)]
pub struct AreaAttack {
    pub center: Vec2,
    pub radius: f32,
    pub damage: DamagePacket,
    pub remaining_ticks: u32,
    hit_targets: BTreeSet<EntityId>,
}

#[derive(Debug, Clone)]
pub struct CombatWorld {
    pub collision: CollisionWorld,
    targets: BTreeMap<EntityId, CombatTarget>,
    projectiles: Vec<Projectile>,
    melee: Vec<MeleeAttack>,
    areas: Vec<AreaAttack>,
    events: Vec<HitEvent>,
    next_projectile_id: u64,
}

impl CombatWorld {
    pub fn new(collision: CollisionWorld) -> Self {
        Self {
            collision,
            targets: BTreeMap::new(),
            projectiles: Vec::new(),
            melee: Vec::new(),
            areas: Vec::new(),
            events: Vec::new(),
            next_projectile_id: 0,
        }
    }

    pub fn insert_target(&mut self, target: CombatTarget) {
        self.targets.insert(target.damage.entity, target);
    }

    pub fn remove_target(&mut self, id: EntityId) -> Option<CombatTarget> {
        self.targets.remove(&id)
    }

    pub fn spawn_projectile(
        &mut self,
        body: Aabb,
        velocity: Vec2,
        damage: DamagePacket,
        lifetime_ticks: u32,
        piercing: u16,
    ) -> u64 {
        self.next_projectile_id += 1;
        let id = self.next_projectile_id;
        self.projectiles.push(Projectile {
            id,
            body,
            velocity,
            damage,
            lifetime_ticks,
            piercing_remaining: piercing,
            hit_targets: BTreeSet::new(),
            active: true,
        });
        id
    }

    pub fn spawn_melee(&mut self, hurtbox: Aabb, damage: DamagePacket, duration_ticks: u32) {
        self.melee.push(MeleeAttack {
            hurtbox,
            damage,
            remaining_ticks: duration_ticks.max(1),
            hit_targets: BTreeSet::new(),
        });
    }

    pub fn spawn_area(&mut self, center: Vec2, radius: f32, damage: DamagePacket) {
        self.areas.push(AreaAttack {
            center,
            radius,
            damage,
            remaining_ticks: 1,
            hit_targets: BTreeSet::new(),
        });
    }

    pub fn step(&mut self, fixed_dt: f32) {
        self.events.clear();
        for projectile in &mut self.projectiles {
            step_projectile(
                &self.collision,
                &self.targets,
                projectile,
                &mut self.events,
                fixed_dt,
            );
            if projectile.active {
                projectile.lifetime_ticks = projectile.lifetime_ticks.saturating_sub(1);
                if projectile.lifetime_ticks == 0 {
                    projectile.active = false;
                }
            }
        }
        self.projectiles
            .retain(|projectile| projectile.active && projectile.lifetime_ticks > 0);
        for attack in &mut self.melee {
            for target in self.targets.values() {
                if attack.hit_targets.contains(&target.damage.entity)
                    || !attack.hurtbox.overlaps(target.body)
                {
                    continue;
                }
                if let Ok(event) = calculate_hit(attack.damage, target.damage) {
                    attack.hit_targets.insert(target.damage.entity);
                    self.events.push(event);
                }
            }
            attack.remaining_ticks = attack.remaining_ticks.saturating_sub(1);
        }
        self.melee.retain(|attack| attack.remaining_ticks > 0);
        for attack in &mut self.areas {
            for target in self.targets.values() {
                if attack.hit_targets.contains(&target.damage.entity)
                    || !circle_intersects(attack.center, attack.radius, target.body)
                {
                    continue;
                }
                if let Ok(event) = calculate_hit(attack.damage, target.damage) {
                    attack.hit_targets.insert(target.damage.entity);
                    self.events.push(event);
                }
            }
            attack.remaining_ticks = attack.remaining_ticks.saturating_sub(1);
        }
        self.areas.retain(|attack| attack.remaining_ticks > 0);
    }

    pub fn events(&self) -> &[HitEvent] {
        &self.events
    }

    pub fn projectile_count(&self) -> usize {
        self.projectiles.len()
    }

    pub fn melee_count(&self) -> usize {
        self.melee.len()
    }

    pub fn area_count(&self) -> usize {
        self.areas.len()
    }
}

fn step_projectile(
    collision: &CollisionWorld,
    targets: &BTreeMap<EntityId, CombatTarget>,
    projectile: &mut Projectile,
    events: &mut Vec<HitEvent>,
    fixed_dt: f32,
) {
    if projectile.lifetime_ticks == 0 {
        projectile.active = false;
        return;
    }
    let delta = projectile.velocity * fixed_dt;
    let wall_time = collision
        .sweep_solids(projectile.body, delta)
        .map(|(_, hit)| hit.time)
        .unwrap_or(f32::INFINITY);
    let mut candidates = Vec::new();
    for (id, target) in targets {
        if projectile.hit_targets.contains(id) {
            continue;
        }
        let time = if projectile.body.overlaps(target.body) {
            Some(0.0)
        } else {
            sweep_aabb(projectile.body, delta, target.body).map(|hit| hit.time)
        };
        if let Some(time) = time {
            candidates.push((time, *id));
        }
    }
    candidates.sort_by(|first, second| {
        first
            .0
            .total_cmp(&second.0)
            .then_with(|| first.1.cmp(&second.1))
    });
    let mut final_time = wall_time.min(1.0);
    let mut stopped = wall_time <= 1.0;
    for (time, id) in candidates {
        if time > wall_time || time > 1.0 {
            break;
        }
        let target = &targets[&id];
        if let Ok(event) = calculate_hit(projectile.damage, target.damage) {
            events.push(event);
            projectile.hit_targets.insert(id);
            if projectile.piercing_remaining == 0 {
                final_time = time;
                stopped = true;
                break;
            }
            projectile.piercing_remaining -= 1;
        }
    }
    projectile.body = projectile.body.translated(delta * final_time);
    if stopped {
        projectile.active = false;
    }
}

fn circle_intersects(center: Vec2, radius: f32, body: Aabb) -> bool {
    if !radius.is_finite() || radius < 0.0 {
        return false;
    }
    let nearest_x = center.x.clamp(body.min.x, body.max.x);
    let nearest_y = center.y.clamp(body.min.y, body.max.y);
    let dx = center.x - nearest_x;
    let dy = center.y - nearest_y;
    dx * dx + dy * dy <= radius * radius
}

#[cfg(test)]
mod tests {
    use crate::combat::{DamageSource, Team};
    use crate::content::DamageType;

    use super::*;

    fn source() -> DamageSource {
        DamageSource {
            entity: EntityId(1),
            team: Team::Player,
        }
    }

    fn target(id: u64, team: Team, x: f32) -> CombatTarget {
        CombatTarget {
            damage: DamageTarget::new(EntityId(id), team),
            body: Aabb::new(Vec2::new(x, 0.0), Vec2::new(x + 1.0, 1.0)),
        }
    }

    fn packet(kind: DamageType) -> DamagePacket {
        DamagePacket::new(source(), kind, 20.0)
    }

    #[test]
    fn high_speed_projectile_skips_owner_and_friendly_but_hits_enemy() {
        let mut world = CombatWorld::new(CollisionWorld::new());
        world.insert_target(target(1, Team::Player, 0.0));
        world.insert_target(target(2, Team::Player, 2.0));
        world.insert_target(target(3, Team::Enemy, 5.0));
        world.spawn_projectile(
            Aabb::new(Vec2::ZERO, Vec2::new(1.0, 1.0)),
            Vec2::new(20.0, 0.0),
            packet(DamageType::Kinetic),
            10,
            0,
        );
        world.step(1.0);
        assert_eq!(world.events().len(), 1);
        assert_eq!(world.events()[0].target, EntityId(3));
        assert_eq!(world.projectile_count(), 0);
        world.step(1.0 / 60.0);
        assert!(world.events().is_empty());
    }

    #[test]
    fn wall_blocks_projectile_before_target() {
        let mut collision = CollisionWorld::new();
        collision.add_solid(Aabb::new(Vec2::new(3.0, -1.0), Vec2::new(4.0, 2.0)));
        let mut world = CombatWorld::new(collision);
        world.insert_target(target(3, Team::Enemy, 5.0));
        world.spawn_projectile(
            Aabb::new(Vec2::ZERO, Vec2::new(1.0, 1.0)),
            Vec2::new(20.0, 0.0),
            packet(DamageType::Energy),
            10,
            0,
        );
        world.step(1.0);
        assert!(world.events().is_empty());
        assert_eq!(world.projectile_count(), 0);
    }

    #[test]
    fn piercing_hits_each_target_once_in_stable_order() {
        let mut world = CombatWorld::new(CollisionWorld::new());
        world.insert_target(target(2, Team::Enemy, 2.0));
        world.insert_target(target(3, Team::Enemy, 4.0));
        world.spawn_projectile(
            Aabb::new(Vec2::ZERO, Vec2::new(1.0, 1.0)),
            Vec2::new(5.0, 0.0),
            packet(DamageType::Explosive),
            10,
            2,
        );
        world.step(1.0);
        assert_eq!(
            world
                .events()
                .iter()
                .map(|event| event.target.0)
                .collect::<Vec<_>>(),
            [2, 3]
        );
        assert_eq!(world.projectile_count(), 1);
        world.step(1.0);
        assert!(world.events().is_empty());
    }

    #[test]
    fn melee_hits_overlap_only_once_for_its_duration() {
        let mut world = CombatWorld::new(CollisionWorld::new());
        world.insert_target(target(2, Team::Enemy, 0.5));
        world.spawn_melee(
            Aabb::new(Vec2::ZERO, Vec2::new(1.0, 1.0)),
            packet(DamageType::Kinetic),
            2,
        );
        world.step(1.0 / 60.0);
        assert_eq!(world.events().len(), 1);
        world.step(1.0 / 60.0);
        assert!(world.events().is_empty());
        assert_eq!(world.melee_count(), 0);
    }

    #[test]
    fn area_uses_radius_aabb_and_team_rules() {
        let mut world = CombatWorld::new(CollisionWorld::new());
        world.insert_target(target(2, Team::Enemy, 1.0));
        world.insert_target(target(3, Team::Enemy, 10.0));
        world.insert_target(target(4, Team::Player, 1.0));
        world.spawn_area(Vec2::ZERO, 2.0, packet(DamageType::Explosive));
        world.step(1.0 / 60.0);
        assert_eq!(world.events().len(), 1);
        assert_eq!(world.events()[0].target, EntityId(2));
        assert_eq!(world.area_count(), 0);
    }

    #[test]
    fn lifetime_expires_without_reaching_later_targets() {
        let mut world = CombatWorld::new(CollisionWorld::new());
        world.insert_target(target(2, Team::Enemy, 5.0));
        world.spawn_projectile(
            Aabb::new(Vec2::ZERO, Vec2::new(1.0, 1.0)),
            Vec2::new(1.0, 0.0),
            packet(DamageType::Electric),
            1,
            0,
        );
        world.step(1.0 / 60.0);
        assert_eq!(world.projectile_count(), 0);
        assert!(world.events().is_empty());
    }

    #[test]
    fn every_specialization_uses_shared_projectile_damage() {
        for kind in [
            DamageType::Kinetic,
            DamageType::Energy,
            DamageType::Explosive,
            DamageType::Arcane,
            DamageType::Electric,
        ] {
            let mut world = CombatWorld::new(CollisionWorld::new());
            world.insert_target(target(2, Team::Enemy, 1.0));
            world.spawn_projectile(
                Aabb::new(Vec2::ZERO, Vec2::new(0.5, 0.5)),
                Vec2::new(4.0, 0.0),
                packet(kind),
                2,
                0,
            );
            world.step(1.0);
            assert_eq!(world.events().len(), 1);
            assert_eq!(world.events()[0].kind, kind);
            assert_eq!(world.events()[0].final_amount, 20);
        }
    }
}
