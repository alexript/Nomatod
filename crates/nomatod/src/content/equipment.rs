use serde::{Deserialize, Serialize};

use super::{Damage, Id, Projectile, TextKey};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weapon {
    pub id: Id,
    pub name: TextKey,
    pub description: TextKey,
    pub damage: Damage,
    pub fire_mode: FireMode,
    pub cooldown_ticks: u32,
    pub energy_per_shot: f32,
    pub projectile: Projectile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FireMode {
    SemiAutomatic,
    Automatic,
    Charge,
    Burst,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub id: Id,
    pub name: TextKey,
    pub description: TextKey,
    pub quality: u8,
    pub effect: ArtifactEffect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ArtifactEffect {
    Weapon { weapon_id: Id },
    Upgrade { modifiers: Vec<StatModifier> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatModifier {
    pub stat: Stat,
    pub operation: ModifierOperation,
    pub value: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stat {
    MaximumHealth,
    MaximumEnergy,
    RunSpeed,
    JumpSpeed,
    Damage,
    FireRate,
    EnergyRecovery,
    DamageResistance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModifierOperation {
    Add,
    Multiply,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Compatibility {
    pub operator_id: Id,
    pub artifact_id: Id,
    pub efficiency: f32,
}
