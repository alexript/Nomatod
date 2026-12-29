use serde::{Deserialize, Serialize};

use super::Id;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicScore {
    pub id: Id,
    pub tempo_bpm: f32,
    pub loop_ticks: Option<u64>,
    pub patches: Vec<FmPatch>,
    pub instructions: Vec<MusicInstruction>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FmPatch {
    pub id: Id,
    pub operators: Vec<FmOperator>,
    pub modulation: Vec<ModulationRoute>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FmOperator {
    pub envelope: Envelope,
    pub frequency_ratio: f32,
    pub detune_cents: f32,
    pub level: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub attack_seconds: f32,
    pub decay_seconds: f32,
    pub sustain_level: f32,
    pub release_seconds: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModulationRoute {
    pub source: u8,
    pub destination: u8,
    pub amount: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicInstruction {
    pub tick: u64,
    pub command: MusicCommand,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MusicCommand {
    NoteOn {
        channel: u8,
        patch_id: Id,
        frequency: f32,
        velocity: f32,
    },
    NoteOff {
        channel: u8,
    },
    SetDelay {
        delay_seconds: f32,
        feedback: f32,
        mix: f32,
    },
    SetReverb {
        room_size: f32,
        damping: f32,
        mix: f32,
    },
    SetDistortion {
        drive: f32,
        mix: f32,
    },
    End,
}
