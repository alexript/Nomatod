use std::collections::BTreeSet;
use std::ops::{Add, AddAssign, Mul, Sub};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self::new(0.0, 0.0);

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

impl Add for Vec2 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl Sub for Vec2 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Self;

    fn mul(self, factor: f32) -> Self {
        Self::new(self.x * factor, self.y * factor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: Vec2,
    pub max: Vec2,
}

impl Aabb {
    pub const fn new(min: Vec2, max: Vec2) -> Self {
        Self { min, max }
    }

    pub fn from_center(center: Vec2, half_extents: Vec2) -> Self {
        Self::new(center - half_extents, center + half_extents)
    }

    pub fn translated(self, delta: Vec2) -> Self {
        Self::new(self.min + delta, self.max + delta)
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.min.x < other.max.x
            && self.max.x > other.min.x
            && self.min.y < other.max.y
            && self.max.y > other.min.y
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ColliderId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SweepHit {
    pub time: f32,
    pub normal: Vec2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    pub collider: ColliderId,
    pub normal: Vec2,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MovementResult {
    pub body: Aabb,
    pub contacts: Vec<Contact>,
    pub hazards: Vec<ColliderId>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CollisionWorld {
    solids: Vec<Aabb>,
    disabled_solids: BTreeSet<ColliderId>,
    hazards: Vec<Aabb>,
}

impl CollisionWorld {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_solid(&mut self, solid: Aabb) -> ColliderId {
        let id = ColliderId(self.solids.len());
        self.solids.push(solid);
        id
    }

    pub fn add_tile(&mut self, origin: Vec2, size: Vec2) -> ColliderId {
        self.add_solid(Aabb::new(origin, origin + size))
    }

    pub fn add_hazard(&mut self, hazard: Aabb) -> ColliderId {
        let id = ColliderId(self.hazards.len());
        self.hazards.push(hazard);
        id
    }

    pub fn solid(&self, id: ColliderId) -> Option<Aabb> {
        self.solids.get(id.0).copied()
    }

    pub fn set_solid(&mut self, id: ColliderId, solid: Aabb) -> bool {
        if let Some(current) = self.solids.get_mut(id.0) {
            *current = solid;
            true
        } else {
            false
        }
    }

    pub fn set_solid_enabled(&mut self, id: ColliderId, enabled: bool) -> bool {
        if id.0 >= self.solids.len() {
            return false;
        }
        if enabled {
            self.disabled_solids.remove(&id);
        } else {
            self.disabled_solids.insert(id);
        }
        true
    }

    pub fn solid_enabled(&self, id: ColliderId) -> bool {
        id.0 < self.solids.len() && !self.disabled_solids.contains(&id)
    }

    pub fn sweep_solids(&self, body: Aabb, delta: Vec2) -> Option<(ColliderId, SweepHit)> {
        self.earliest_solid(body, delta)
    }

    pub fn support(&self, body: Aabb, epsilon: f32) -> Option<ColliderId> {
        self.solids.iter().enumerate().find_map(|(index, solid)| {
            let id = ColliderId(index);
            if self.disabled_solids.contains(&id) {
                return None;
            }
            let horizontal_overlap = body.min.x < solid.max.x && body.max.x > solid.min.x;
            if horizontal_overlap && (body.min.y - solid.max.y).abs() <= epsilon {
                Some(id)
            } else {
                None
            }
        })
    }

    pub fn move_body(&self, body: Aabb, delta: Vec2) -> MovementResult {
        const MAX_CONTACTS: usize = 8;

        let mut result = MovementResult {
            body,
            contacts: Vec::new(),
            hazards: Vec::new(),
            truncated: false,
        };
        let mut hazards = BTreeSet::new();
        let mut remaining = delta;
        for _ in 0..MAX_CONTACTS {
            let earliest = self.earliest_solid(result.body, remaining);
            let (segment, hit) = match earliest {
                Some((collider, hit)) => (remaining * hit.time, Some((collider, hit))),
                None => (remaining, None),
            };
            self.collect_hazards(result.body, segment, &mut hazards);
            result.body = result.body.translated(segment);
            let Some((collider, hit)) = hit else {
                remaining = Vec2::ZERO;
                break;
            };
            result.contacts.push(Contact {
                collider,
                normal: hit.normal,
            });
            let mut leftover = remaining * (1.0 - hit.time);
            if hit.normal.x != 0.0 {
                leftover.x = 0.0;
            }
            if hit.normal.y != 0.0 {
                leftover.y = 0.0;
            }
            remaining = leftover;
            if remaining == Vec2::ZERO {
                break;
            }
        }
        if remaining != Vec2::ZERO {
            result.truncated = true;
        }
        result.hazards = hazards.into_iter().collect();
        result
    }

    pub fn hazards_overlapping(&self, body: Aabb) -> Vec<ColliderId> {
        self.hazards
            .iter()
            .enumerate()
            .filter(|(_, hazard)| body.overlaps(**hazard))
            .map(|(index, _)| ColliderId(index))
            .collect()
    }

    fn earliest_solid(&self, body: Aabb, delta: Vec2) -> Option<(ColliderId, SweepHit)> {
        let mut earliest: Option<(ColliderId, SweepHit)> = None;
        for (index, solid) in self.solids.iter().enumerate() {
            if self.disabled_solids.contains(&ColliderId(index)) {
                continue;
            }
            if let Some(hit) = sweep_aabb(body, delta, *solid) {
                if earliest
                    .as_ref()
                    .is_none_or(|(_, current)| hit.time < current.time)
                {
                    earliest = Some((ColliderId(index), hit));
                }
            }
        }
        earliest
    }

    fn collect_hazards(&self, body: Aabb, delta: Vec2, collected: &mut BTreeSet<ColliderId>) {
        for (index, hazard) in self.hazards.iter().enumerate() {
            if body.overlaps(*hazard) || sweep_aabb(body, delta, *hazard).is_some() {
                collected.insert(ColliderId(index));
            }
        }
    }
}

pub fn sweep_aabb(body: Aabb, delta: Vec2, solid: Aabb) -> Option<SweepHit> {
    if body.overlaps(solid) || delta == Vec2::ZERO {
        return None;
    }
    let x = axis_times(body.min.x, body.max.x, solid.min.x, solid.max.x, delta.x)?;
    let y = axis_times(body.min.y, body.max.y, solid.min.y, solid.max.y, delta.y)?;
    let entry = x.entry.max(y.entry);
    let exit = x.exit.min(y.exit);
    if entry > exit || entry < 0.0 || entry > 1.0 || exit < 0.0 {
        return None;
    }
    let normal = if x.entry >= y.entry {
        Vec2::new(if delta.x > 0.0 { -1.0 } else { 1.0 }, 0.0)
    } else {
        Vec2::new(0.0, if delta.y > 0.0 { -1.0 } else { 1.0 })
    };
    Some(SweepHit {
        time: entry,
        normal,
    })
}

#[derive(Clone, Copy)]
struct AxisTimes {
    entry: f32,
    exit: f32,
}

fn axis_times(
    body_min: f32,
    body_max: f32,
    solid_min: f32,
    solid_max: f32,
    delta: f32,
) -> Option<AxisTimes> {
    if delta == 0.0 {
        if body_max <= solid_min || body_min >= solid_max {
            return None;
        }
        return Some(AxisTimes {
            entry: f32::NEG_INFINITY,
            exit: f32::INFINITY,
        });
    }
    let (near, far) = if delta > 0.0 {
        (solid_min - body_max, solid_max - body_min)
    } else {
        (solid_max - body_min, solid_min - body_max)
    };
    Some(AxisTimes {
        entry: near / delta,
        exit: far / delta,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit() -> Aabb {
        Aabb::new(Vec2::ZERO, Vec2::new(1.0, 1.0))
    }

    #[test]
    fn high_speed_movement_cannot_cross_a_wall() {
        let mut world = CollisionWorld::new();
        let wall = world.add_solid(Aabb::new(Vec2::new(5.0, -1.0), Vec2::new(6.0, 2.0)));
        let result = world.move_body(unit(), Vec2::new(20.0, 0.0));
        assert_eq!(result.body.min.x, 4.0);
        assert_eq!(result.contacts[0].collider, wall);
        assert_eq!(result.contacts[0].normal, Vec2::new(-1.0, 0.0));
    }

    #[test]
    fn landing_preserves_horizontal_slide() {
        let mut world = CollisionWorld::new();
        world.add_solid(Aabb::new(Vec2::new(-10.0, 0.0), Vec2::new(10.0, 1.0)));
        let body = Aabb::new(Vec2::new(0.0, 2.0), Vec2::new(1.0, 3.0));
        let result = world.move_body(body, Vec2::new(3.0, -5.0));
        assert_eq!(result.body.min, Vec2::new(3.0, 1.0));
        assert!(
            result
                .contacts
                .iter()
                .any(|contact| contact.normal == Vec2::new(0.0, 1.0))
        );
    }

    #[test]
    fn ceiling_stops_upward_motion() {
        let mut world = CollisionWorld::new();
        world.add_solid(Aabb::new(Vec2::new(-2.0, 3.0), Vec2::new(2.0, 4.0)));
        let result = world.move_body(unit(), Vec2::new(0.0, 10.0));
        assert_eq!(result.body.max.y, 3.0);
        assert_eq!(result.contacts[0].normal, Vec2::new(0.0, -1.0));
    }

    #[test]
    fn corner_contact_does_not_tunnel_or_overlap() {
        let mut world = CollisionWorld::new();
        let block = Aabb::new(Vec2::new(2.0, 2.0), Vec2::new(3.0, 3.0));
        world.add_solid(block);
        let result = world.move_body(unit(), Vec2::new(4.0, 4.0));
        assert!(!result.body.overlaps(block));
        assert_eq!(result.contacts.len(), 1);
        assert!(result.body.min.x <= 1.0 || result.body.min.y <= 1.0);
    }

    #[test]
    fn hazards_are_detected_along_high_speed_path() {
        let mut world = CollisionWorld::new();
        let hazard = world.add_hazard(Aabb::new(Vec2::new(5.0, 0.0), Vec2::new(6.0, 1.0)));
        let result = world.move_body(unit(), Vec2::new(20.0, 0.0));
        assert_eq!(result.hazards, [hazard]);
        assert_eq!(result.body.min.x, 20.0);
    }

    #[test]
    fn solid_wall_prevents_hazard_behind_it() {
        let mut world = CollisionWorld::new();
        world.add_solid(Aabb::new(Vec2::new(3.0, -1.0), Vec2::new(4.0, 2.0)));
        world.add_hazard(Aabb::new(Vec2::new(5.0, 0.0), Vec2::new(6.0, 1.0)));
        let result = world.move_body(unit(), Vec2::new(20.0, 0.0));
        assert!(result.hazards.is_empty());
        assert_eq!(result.body.min.x, 2.0);
    }

    #[test]
    fn disabled_solid_stops_blocking_sweeps_and_support_until_reenabled() {
        let mut world = CollisionWorld::new();
        let wall = world.add_solid(Aabb::new(Vec2::new(2.0, 0.0), Vec2::new(3.0, 3.0)));
        assert!(world.set_solid_enabled(wall, false));
        assert!(!world.solid_enabled(wall));
        assert_eq!(world.move_body(unit(), Vec2::new(5.0, 0.0)).body.min.x, 5.0);
        assert!(world.set_solid_enabled(wall, true));
        assert_eq!(world.move_body(unit(), Vec2::new(5.0, 0.0)).body.min.x, 1.0);
        assert!(!world.set_solid_enabled(ColliderId(99), false));
    }

    #[test]
    fn touching_floor_allows_horizontal_motion() {
        let mut world = CollisionWorld::new();
        world.add_solid(Aabb::new(Vec2::new(-10.0, 0.0), Vec2::new(10.0, 1.0)));
        let body = Aabb::new(Vec2::new(0.0, 1.0), Vec2::new(1.0, 2.0));
        let result = world.move_body(body, Vec2::new(2.0, 0.0));
        assert_eq!(result.body.min, Vec2::new(2.0, 1.0));
        assert!(result.contacts.is_empty());
    }
}
