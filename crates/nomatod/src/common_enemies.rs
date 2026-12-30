use std::error::Error;
use std::fmt;

use serde::Deserialize;
use syringa_p::physics::{Aabb, Vec2};

use crate::combat::EntityId;
use crate::content::{Enemy, EnemyMovementKind, Id};
use crate::enemy_actor::{EnemyActor, EnemyBehavior};
use crate::enemy_ai::AiParameters;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommonEnemyKind {
    Skitter,
    Needlewing,
}

impl CommonEnemyKind {
    pub const ALL: [Self; 2] = [Self::Skitter, Self::Needlewing];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Skitter => "enemy.skitter",
            Self::Needlewing => "enemy.needlewing",
        }
    }

    const fn movement(self) -> EnemyMovementKind {
        match self {
            Self::Skitter => EnemyMovementKind::Ground,
            Self::Needlewing => EnemyMovementKind::Flying,
        }
    }

    const fn body_half_extents(self) -> Vec2 {
        match self {
            Self::Skitter => Vec2::new(0.55, 0.45),
            Self::Needlewing => Vec2::new(0.55, 0.5),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonEnemyError(pub String);

impl fmt::Display for CommonEnemyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for CommonEnemyError {}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommonEnemyCatalog {
    pub schema_version: u32,
    pub enemies: Vec<Enemy>,
}

impl CommonEnemyCatalog {
    pub fn from_json(input: &str) -> Result<Self, CommonEnemyError> {
        let catalog: Self = serde_json::from_str(input)
            .map_err(|error| CommonEnemyError(format!("common enemy JSON: {error}")))?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn load_embedded() -> Result<Self, CommonEnemyError> {
        Self::from_json(include_str!("../content/common_enemies.json"))
    }

    pub fn validate(&self) -> Result<(), CommonEnemyError> {
        if self.schema_version != 1 {
            return Err(CommonEnemyError(format!(
                "unsupported common enemy schema {}",
                self.schema_version
            )));
        }
        if self.enemies.len() != CommonEnemyKind::ALL.len() {
            return Err(CommonEnemyError(format!(
                "expected exactly two common enemies, got {}",
                self.enemies.len()
            )));
        }
        for kind in CommonEnemyKind::ALL {
            let enemy = self
                .definition(kind)
                .ok_or_else(|| CommonEnemyError(format!("missing common enemy {}", kind.id())))?;
            if enemy.boss {
                return Err(CommonEnemyError(format!(
                    "{} must not be a boss",
                    kind.id()
                )));
            }
            if !enemy.health.is_finite() || enemy.health <= 0.0 || enemy.health > u32::MAX as f32 {
                return Err(CommonEnemyError(format!(
                    "{} has invalid health",
                    kind.id()
                )));
            }
            if enemy.movement.kind != kind.movement() {
                return Err(CommonEnemyError(format!(
                    "{} has the wrong movement kind",
                    kind.id()
                )));
            }
            if enemy.attacks.len() != 1 || enemy.appearance.shapes.is_empty() {
                return Err(CommonEnemyError(format!(
                    "{} needs one attack and a vector appearance",
                    kind.id()
                )));
            }
            let has_projectile = enemy.attacks[0].projectile.is_some();
            if has_projectile != (kind == CommonEnemyKind::Needlewing) {
                return Err(CommonEnemyError(format!(
                    "{} has the wrong attack family",
                    kind.id()
                )));
            }
        }
        Ok(())
    }

    pub fn definition(&self, kind: CommonEnemyKind) -> Option<&Enemy> {
        self.enemies.iter().find(|enemy| enemy.id.0 == kind.id())
    }

    pub fn spawn(
        &self,
        kind: CommonEnemyKind,
        entity_id: EntityId,
        position: Vec2,
    ) -> Result<EnemyActor, CommonEnemyError> {
        let enemy = self
            .definition(kind)
            .ok_or_else(|| CommonEnemyError(format!("missing common enemy {}", kind.id())))?;
        let ai = AiParameters {
            detection_range: 14.0,
            field_of_view_degrees: 360.0,
            telegraph_ticks: match kind {
                CommonEnemyKind::Skitter => 16,
                CommonEnemyKind::Needlewing => 22,
            },
            ..AiParameters::default()
        };
        let behavior = EnemyBehavior {
            movement: enemy.movement.clone(),
            attack: enemy.attacks[0].clone(),
            patrol_radius: 2.5,
            gravity: 35.0,
            max_fall_speed: 20.0,
        };
        Ok(EnemyActor::new(
            entity_id,
            Aabb::from_center(position, kind.body_half_extents()),
            enemy.health.round() as u32,
            ai,
            behavior,
        ))
    }

    pub fn contains(&self, id: &Id) -> bool {
        CommonEnemyKind::ALL
            .into_iter()
            .any(|kind| id.0 == kind.id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalog_has_two_mechanically_distinct_reusable_enemies() {
        let catalog = CommonEnemyCatalog::load_embedded().unwrap();
        assert_eq!(catalog.enemies.len(), 2);
        let skitter = catalog.definition(CommonEnemyKind::Skitter).unwrap();
        let needlewing = catalog.definition(CommonEnemyKind::Needlewing).unwrap();
        assert_eq!(skitter.movement.kind, EnemyMovementKind::Ground);
        assert_eq!(needlewing.movement.kind, EnemyMovementKind::Flying);
        assert!(skitter.attacks[0].projectile.is_none());
        assert!(needlewing.attacks[0].projectile.is_some());
        assert!(catalog.contains(&Id("enemy.skitter".to_owned())));
        assert!(!catalog.contains(&Id("enemy.unique".to_owned())));
    }
}
