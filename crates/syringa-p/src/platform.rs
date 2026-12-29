use crate::physics::{
    Aabb, ColliderId, CollisionWorld, Contact, MovementResult, SweepHit, Vec2, sweep_aabb,
};

const SUPPORT_EPSILON: f32 = 0.001;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct OneWayId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlatformId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    Solid(ColliderId),
    OneWay(OneWayId),
    Moving(PlatformId),
}

#[derive(Debug, Clone)]
struct MovingPlatform {
    collider: ColliderId,
    body: Aabb,
    velocity: Vec2,
    delta: Vec2,
}

#[derive(Debug, Clone, Default)]
pub struct PlatformWorld {
    collision: CollisionWorld,
    one_way: Vec<Aabb>,
    moving: Vec<MovingPlatform>,
}

impl PlatformWorld {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn collision(&self) -> &CollisionWorld {
        &self.collision
    }

    pub fn collision_mut(&mut self) -> &mut CollisionWorld {
        &mut self.collision
    }

    pub fn add_one_way(&mut self, platform: Aabb) -> OneWayId {
        let id = OneWayId(self.one_way.len());
        self.one_way.push(platform);
        id
    }

    pub fn add_moving(&mut self, body: Aabb, velocity: Vec2) -> PlatformId {
        let collider = self.collision.add_solid(body);
        let id = PlatformId(self.moving.len());
        self.moving.push(MovingPlatform {
            collider,
            body,
            velocity,
            delta: Vec2::ZERO,
        });
        id
    }

    pub fn set_moving_velocity(&mut self, id: PlatformId, velocity: Vec2) -> bool {
        if let Some(platform) = self.moving.get_mut(id.0) {
            platform.velocity = velocity;
            true
        } else {
            false
        }
    }

    pub fn advance_platforms(&mut self, dt: f32) {
        for platform in &mut self.moving {
            platform.delta = platform.velocity * dt;
            platform.body = platform.body.translated(platform.delta);
            self.collision.set_solid(platform.collider, platform.body);
        }
    }

    pub fn support(&self, body: Aabb, include_one_way: bool) -> Option<Support> {
        if let Some(collider) = self.collision.support(body, SUPPORT_EPSILON) {
            if let Some(index) = self
                .moving
                .iter()
                .position(|platform| platform.collider == collider)
            {
                return Some(Support::Moving(PlatformId(index)));
            }
            return Some(Support::Solid(collider));
        }
        if include_one_way {
            for (index, platform) in self.one_way.iter().enumerate() {
                let horizontal_overlap = body.min.x < platform.max.x && body.max.x > platform.min.x;
                if horizontal_overlap && (body.min.y - platform.max.y).abs() <= SUPPORT_EPSILON {
                    return Some(Support::OneWay(OneWayId(index)));
                }
            }
        }
        None
    }

    fn platform_delta(&self, id: PlatformId) -> Option<Vec2> {
        self.moving.get(id.0).map(|platform| platform.delta)
    }

    fn move_vertical(
        &self,
        body: Aabb,
        delta: Vec2,
        include_one_way: bool,
    ) -> (MovementResult, Option<OneWayId>) {
        let solid = self.collision.sweep_solids(body, delta);
        let one_way = if include_one_way {
            self.earliest_one_way(body, delta)
        } else {
            None
        };
        let use_one_way = match (solid, one_way) {
            (Some((_, solid_hit)), Some((_, one_way_hit))) => one_way_hit.time < solid_hit.time,
            (None, Some(_)) => true,
            _ => false,
        };
        if use_one_way {
            let (id, hit) = one_way.expect("one-way hit checked above");
            let movement = self.collision.move_body(body, delta * hit.time);
            (movement, Some(id))
        } else {
            (self.collision.move_body(body, delta), None)
        }
    }

    fn earliest_one_way(&self, body: Aabb, delta: Vec2) -> Option<(OneWayId, SweepHit)> {
        if delta.y >= 0.0 {
            return None;
        }
        let mut earliest = None;
        for (index, platform) in self.one_way.iter().enumerate() {
            if body.min.y < platform.max.y - SUPPORT_EPSILON {
                continue;
            }
            if let Some(hit) = sweep_aabb(body, delta, *platform) {
                if hit.normal.y != 1.0 {
                    continue;
                }
                if earliest
                    .as_ref()
                    .is_none_or(|(_, current): &(OneWayId, SweepHit)| hit.time < current.time)
                {
                    earliest = Some((OneWayId(index), hit));
                }
            }
        }
        earliest
    }
}

#[derive(Debug, Clone)]
pub struct KinematicCharacter {
    pub body: Aabb,
    pub velocity: Vec2,
    pub grounded: bool,
    pub riding: Option<PlatformId>,
    drop_through_ticks: u32,
}

impl KinematicCharacter {
    pub fn new(body: Aabb) -> Self {
        Self {
            body,
            velocity: Vec2::ZERO,
            grounded: false,
            riding: None,
            drop_through_ticks: 0,
        }
    }

    pub fn drop_through(&mut self, ticks: u32) {
        self.drop_through_ticks = ticks.max(1);
        self.grounded = false;
        self.riding = None;
    }

    pub fn step(
        &mut self,
        world: &PlatformWorld,
        desired_velocity: Vec2,
        dt: f32,
    ) -> CharacterStep {
        let include_one_way = self.drop_through_ticks == 0;
        let mut movement = MovementResult {
            body: self.body,
            contacts: Vec::new(),
            hazards: Vec::new(),
            truncated: false,
        };
        if desired_velocity.y > 0.0 {
            self.riding = None;
        }
        if let Some(delta) = self.riding.and_then(|id| world.platform_delta(id)) {
            let carried = world.collision.move_body(movement.body, delta);
            append_movement(&mut movement, carried);
        }

        let horizontal = Vec2::new(desired_velocity.x * dt, 0.0);
        let horizontal_movement = world.collision.move_body(movement.body, horizontal);
        append_movement(&mut movement, horizontal_movement);
        let vertical = Vec2::new(0.0, desired_velocity.y * dt);
        let (vertical_movement, one_way_landing) =
            world.move_vertical(movement.body, vertical, include_one_way);
        append_movement(&mut movement, vertical_movement);

        self.velocity = desired_velocity;
        self.grounded = one_way_landing.is_some();
        for Contact { normal, .. } in &movement.contacts {
            if normal.x != 0.0 {
                self.velocity.x = 0.0;
            }
            if normal.y != 0.0 {
                self.velocity.y = 0.0;
                if normal.y == 1.0 {
                    self.grounded = true;
                }
            }
        }
        self.riding = None;
        if desired_velocity.y <= 0.0 {
            if let Some(support) = world.support(movement.body, include_one_way) {
                self.grounded = true;
                if let Support::Moving(id) = support {
                    self.riding = Some(id);
                }
            }
        }
        self.body = movement.body;
        self.drop_through_ticks = self.drop_through_ticks.saturating_sub(1);
        movement.hazards.sort_unstable_by_key(|id| id.0);
        movement.hazards.dedup();
        CharacterStep {
            movement,
            grounded: self.grounded,
            riding: self.riding,
            landed_on_one_way: one_way_landing,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CharacterStep {
    pub movement: MovementResult,
    pub grounded: bool,
    pub riding: Option<PlatformId>,
    pub landed_on_one_way: Option<OneWayId>,
}

fn append_movement(current: &mut MovementResult, next: MovementResult) {
    current.body = next.body;
    current.contacts.extend(next.contacts);
    current.hazards.extend(next.hazards);
    current.truncated |= next.truncated;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn character(x: f32, y: f32) -> KinematicCharacter {
        KinematicCharacter::new(Aabb::new(Vec2::new(x, y), Vec2::new(x + 1.0, y + 1.0)))
    }

    #[test]
    fn level_1_solid_tiles_protect_from_hazards_for_player_and_enemy() {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(0.0, 0.0), Vec2::new(10.0, 1.0)));
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(5.0, 1.0), Vec2::new(6.0, 4.0)));
        let hazard = world
            .collision_mut()
            .add_hazard(Aabb::new(Vec2::new(7.0, 1.0), Vec2::new(8.0, 2.0)));
        let mut player = character(0.0, 1.0);
        let step = player.step(&world, Vec2::new(40.0, 0.0), 0.25);
        assert_eq!(player.body.min.x, 4.0);
        assert!(step.movement.hazards.is_empty());
        let mut enemy = character(6.0, 1.0);
        let step = enemy.step(&world, Vec2::new(2.0, 0.0), 0.5);
        assert_eq!(step.movement.hazards, [hazard]);
    }

    #[test]
    fn level_2_one_way_allows_jump_from_below_and_landing_from_above() {
        let mut world = PlatformWorld::new();
        let one_way = world.add_one_way(Aabb::new(Vec2::new(-2.0, 3.0), Vec2::new(2.0, 3.25)));
        let mut player = character(0.0, 1.0);
        player.step(&world, Vec2::new(0.0, 10.0), 0.5);
        assert!(player.body.min.y > 3.25);
        assert!(!player.grounded);
        let step = player.step(&world, Vec2::new(0.0, -10.0), 1.0);
        assert_eq!(step.landed_on_one_way, Some(one_way));
        assert_eq!(player.body.min.y, 3.25);
        assert!(step.grounded);
    }

    #[test]
    fn level_3_moving_platform_carries_a_grounded_player() {
        let mut world = PlatformWorld::new();
        let platform = world.add_moving(
            Aabb::new(Vec2::new(0.0, 2.0), Vec2::new(3.0, 3.0)),
            Vec2::new(2.0, 0.0),
        );
        let mut player = character(0.5, 3.0);
        player.step(&world, Vec2::new(0.0, -1.0), 0.1);
        assert_eq!(player.riding, Some(platform));
        world.advance_platforms(0.5);
        let step = player.step(&world, Vec2::new(0.0, -1.0), 0.1);
        assert_eq!(player.body.min.x, 1.5);
        assert!(step.grounded);
        assert_eq!(step.riding, Some(platform));
    }

    #[test]
    fn level_4_enemy_uses_the_same_one_way_and_solid_rules() {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-5.0, 0.0), Vec2::new(5.0, 1.0)));
        world.add_one_way(Aabb::new(Vec2::new(-2.0, 2.0), Vec2::new(2.0, 2.25)));
        let mut enemy = character(0.0, 4.0);
        let step = enemy.step(&world, Vec2::new(0.0, -20.0), 0.2);
        assert_eq!(enemy.body.min.y, 2.25);
        assert!(step.grounded);
        enemy.drop_through(1);
        enemy.step(&world, Vec2::new(0.0, -20.0), 0.2);
        assert_eq!(enemy.body.min.y, 1.0);
        assert!(enemy.grounded);
    }

    #[test]
    fn level_5_drop_through_ignores_one_way_without_disabling_solids() {
        let mut world = PlatformWorld::new();
        world
            .collision_mut()
            .add_solid(Aabb::new(Vec2::new(-5.0, 0.0), Vec2::new(5.0, 1.0)));
        let one_way = world.add_one_way(Aabb::new(Vec2::new(-2.0, 3.0), Vec2::new(2.0, 3.25)));
        let mut player = character(0.0, 3.25);
        player.step(&world, Vec2::new(0.0, -1.0), 0.1);
        assert!(player.grounded);
        player.drop_through(2);
        let step = player.step(&world, Vec2::new(0.0, -2.0), 0.1);
        assert_ne!(step.landed_on_one_way, Some(one_way));
        assert!(player.body.min.y < 3.25);
        player.step(&world, Vec2::new(0.0, -20.0), 0.2);
        assert_eq!(player.body.min.y, 1.0);
        assert!(player.grounded);
    }
}
