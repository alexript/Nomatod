use serde::{Deserialize, Serialize};

use super::{DamageType, Id, TextKey, VectorAppearance};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operator {
    pub id: Id,
    pub name: TextKey,
    pub description: TextKey,
    pub age: u8,
    pub role: OperatorRole,
    pub quotes: Vec<TextKey>,
    pub movement: MovementProfile,
    pub damage_specialization: DamageType,
    pub starting_artifacts: Vec<Id>,
    pub appearance: VectorAppearance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperatorRole {
    Marksman,
    Mage,
    Bombardier,
    Fighter,
    Roboticist,
    General,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementProfile {
    pub run_speed: f32,
    pub ground_acceleration: f32,
    pub air_control: f32,
    pub jump_speed: f32,
    pub gait: GaitStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GaitStyle {
    Precise,
    Graceful,
    Heavy,
    Aggressive,
    Mechanical,
    Balanced,
}
