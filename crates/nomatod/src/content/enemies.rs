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
    #[serde(default)]
    pub behavior: EnemyBehavior,
    pub attacks: Vec<Attack>,
    pub appearance: VectorAppearance,
    pub drops: Vec<ArtifactDrop>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyBehavior {
    #[serde(default = "default_patrol_radius")]
    pub patrol_radius: f32,
    #[serde(default = "default_gravity")]
    pub gravity: f32,
    #[serde(default = "default_max_fall_speed")]
    pub max_fall_speed: f32,
    #[serde(default)]
    pub ai: EnemyAiBehavior,
}

impl Default for EnemyBehavior {
    fn default() -> Self {
        Self {
            patrol_radius: default_patrol_radius(),
            gravity: default_gravity(),
            max_fall_speed: default_max_fall_speed(),
            ai: EnemyAiBehavior::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyAiBehavior {
    #[serde(default = "default_detection_range")]
    pub detection_range: f32,
    #[serde(default = "default_field_of_view")]
    pub field_of_view_degrees: f32,
    #[serde(default = "default_memory_ticks")]
    pub memory_ticks: u16,
    #[serde(default = "default_telegraph_ticks")]
    pub telegraph_ticks: u16,
    #[serde(default = "default_attack_ticks")]
    pub attack_ticks: u16,
    #[serde(default = "default_hurt_ticks")]
    pub hurt_ticks: u16,
    #[serde(default = "default_invulnerability_ticks")]
    pub invulnerability_ticks: u32,
}

impl Default for EnemyAiBehavior {
    fn default() -> Self {
        Self {
            detection_range: default_detection_range(),
            field_of_view_degrees: default_field_of_view(),
            memory_ticks: default_memory_ticks(),
            telegraph_ticks: default_telegraph_ticks(),
            attack_ticks: default_attack_ticks(),
            hurt_ticks: default_hurt_ticks(),
            invulnerability_ticks: default_invulnerability_ticks(),
        }
    }
}

fn default_patrol_radius() -> f32 {
    2.0
}
fn default_gravity() -> f32 {
    35.0
}
fn default_max_fall_speed() -> f32 {
    20.0
}
fn default_detection_range() -> f32 {
    12.0
}
fn default_field_of_view() -> f32 {
    140.0
}
fn default_memory_ticks() -> u16 {
    90
}
fn default_telegraph_ticks() -> u16 {
    18
}
fn default_attack_ticks() -> u16 {
    3
}
fn default_hurt_ticks() -> u16 {
    8
}
fn default_invulnerability_ticks() -> u32 {
    4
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentBundle;

    fn old_enemy() -> Enemy {
        serde_json::from_str(
            r#"{
                "id": "enemy.old",
                "name": "enemy.old.name",
                "boss": false,
                "health": 10.0,
                "movement": {
                    "kind": "ground",
                    "speed": 2.0,
                    "acceleration": 12.0,
                    "jump_speed": 8.0
                },
                "attacks": [{
                    "name": "enemy.old.attack",
                    "damage": {"amount": 4.0, "kind": "kinetic"},
                    "cooldown_ticks": 30,
                    "range": 2.0,
                    "projectile": null
                }],
                "appearance": {"shapes": []},
                "drops": []
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn behavior_defaults_read_old_resources_and_new_values_round_trip() {
        let mut enemy = old_enemy();
        assert_eq!(enemy.behavior, EnemyBehavior::default());
        enemy.behavior = EnemyBehavior {
            patrol_radius: 3.5,
            gravity: 28.0,
            max_fall_speed: 16.0,
            ai: EnemyAiBehavior {
                detection_range: 18.0,
                field_of_view_degrees: 270.0,
                memory_ticks: 120,
                telegraph_ticks: 24,
                attack_ticks: 4,
                hurt_ticks: 10,
                invulnerability_ticks: 6,
            },
        };
        let json = serde_json::to_string(&enemy).unwrap();
        assert_eq!(serde_json::from_str::<Enemy>(&json).unwrap(), enemy);
    }

    #[test]
    fn behavior_validation_reports_exact_field_paths() {
        let mut enemy = old_enemy();
        enemy.behavior.gravity = 0.0;
        enemy.behavior.ai.field_of_view_degrees = 361.0;
        enemy.behavior.ai.telegraph_ticks = 0;
        let errors = ContentBundle {
            schema_version: 1,
            operators: Vec::new(),
            weapons: Vec::new(),
            artifacts: Vec::new(),
            compatibility: Vec::new(),
            enemies: vec![enemy],
            levels: Vec::new(),
            localizations: Vec::new(),
            music: Vec::new(),
        }
        .validate()
        .unwrap_err();
        for path in [
            "enemies[0].behavior.gravity",
            "enemies[0].behavior.ai.field_of_view_degrees",
            "enemies[0].behavior.ai.telegraph_ticks",
        ] {
            assert!(errors.errors().iter().any(|error| error.path == path));
        }
    }
}
