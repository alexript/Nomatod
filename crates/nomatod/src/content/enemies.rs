use serde::{Deserialize, Serialize};

use super::{Damage, Id, Projectile, TextKey, VectorAppearance};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enemy {
    pub id: Id,
    pub name: TextKey,
    pub boss: bool,
    pub health: f32,
    pub movement: EnemyMovement,
    pub attacks: Vec<Attack>,
    pub appearance: VectorAppearance,
    pub drops: Vec<ArtifactDrop>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyMovement {
    pub kind: EnemyMovementKind,
    pub speed: f32,
    pub acceleration: f32,
    pub jump_speed: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnemyMovementKind {
    Ground,
    Flying,
    Stationary,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attack {
    pub name: TextKey,
    pub damage: Damage,
    pub cooldown_ticks: u32,
    pub range: f32,
    pub projectile: Option<Projectile>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArtifactDrop {
    pub artifact_id: Id,
    pub weight: f32,
}
