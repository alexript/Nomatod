use serde::{Deserialize, Serialize};

use super::{Id, Rect, TextKey, Vec2, VectorAppearance};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub id: Id,
    pub order: u32,
    pub title: TextKey,
    pub briefing: Briefing,
    pub music_id: Id,
    pub bounds: Rect,
    #[serde(default = "default_player_spawn")]
    pub player_spawn: Vec2,
    #[serde(default)]
    pub visual_layers: Vec<LevelVisualLayer>,
    pub geometry: Vec<CollisionPolygon>,
    pub spawns: Vec<EnemySpawn>,
    pub extraction: TriggerZone,
    #[serde(default)]
    pub interactives: Vec<InteractiveObject>,
    pub rewards: Vec<Id>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Briefing {
    pub summary: TextKey,
    pub intel: Vec<TextKey>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelVisualLayer {
    pub layer: VisualLayer,
    pub appearance: VectorAppearance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisualLayer {
    Background,
    World,
    Vfx,
}

fn default_player_spawn() -> Vec2 {
    Vec2 { x: 0.0, y: 0.0 }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CollisionPolygon {
    pub points: Vec<Vec2>,
    pub material: SurfaceMaterial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceMaterial {
    Solid,
    OneWay,
    Hazard,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemySpawn {
    pub enemy_id: Id,
    pub position: Vec2,
    pub count: u32,
    pub first_tick: u64,
    pub interval_ticks: u32,
    pub trigger: SpawnTrigger,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SpawnTrigger {
    LevelStart,
    EnterZone { zone: TriggerZone },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriggerZone {
    pub bounds: Rect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InteractiveObject {
    pub id: Id,
    pub zone: TriggerZone,
    pub kind: InteractiveKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InteractiveKind {
    Trigger { message: TextKey, targets: Vec<Id> },
    Pickup { artifact_id: Id },
    Door { initially_open: bool },
    Checkpoint { spawn: Vec2 },
    BossZone { boss_id: Id },
}
