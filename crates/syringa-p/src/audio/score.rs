//! Data-driven musical notes, timed instructions, tracks, and score validation.

use std::error::Error;
use std::fmt;

use super::FmPreset;

/// One note in musical ticks, compiled into note-on and note-off instructions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Note {
    /// Start offset from the beginning of the score loop.
    pub start_tick: u32,
    /// Note duration in musical ticks.
    pub duration_ticks: u32,
    /// Base frequency in Hz.
    pub frequency: f32,
    /// Normalized note velocity in `0.0..=1.0`.
    pub velocity: f32,
}

/// Command executed by a sequencer at a musical tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MusicInstruction {
    ProgramChange {
        channel: u8,
        preset: FmPreset,
    },
    NoteOn {
        channel: u8,
        frequency: f32,
        velocity: f32,
    },
    NoteOff {
        channel: u8,
    },
    Marker(u16),
    End,
}

impl MusicInstruction {
    fn order(self) -> u8 {
        match self {
            Self::ProgramChange { .. } => 0,
            Self::NoteOff { .. } => 1,
            Self::NoteOn { .. } => 2,
            Self::Marker(_) => 3,
            Self::End => 4,
        }
    }
}

/// Musical instruction and its loop-relative tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimedInstruction {
    pub tick: u32,
    pub instruction: MusicInstruction,
}

/// Ordered instructions assigned to one sequencer channel.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub channel: u8,
    pub instructions: Vec<TimedInstruction>,
}

impl Track {
    /// Compiles notes into a preset change and ordered note-on/note-off commands.
    pub fn from_notes(channel: u8, preset: FmPreset, notes: &[Note]) -> Self {
        let mut instructions = vec![TimedInstruction {
            tick: 0,
            instruction: MusicInstruction::ProgramChange { channel, preset },
        }];
        for note in notes {
            instructions.push(TimedInstruction {
                tick: note.start_tick,
                instruction: MusicInstruction::NoteOn {
                    channel,
                    frequency: note.frequency,
                    velocity: note.velocity,
                },
            });
            instructions.push(TimedInstruction {
                tick: note.start_tick.saturating_add(note.duration_ticks),
                instruction: MusicInstruction::NoteOff { channel },
            });
        }
        instructions.sort_by(|left, right| {
            left.tick
                .cmp(&right.tick)
                .then_with(|| left.instruction.order().cmp(&right.instruction.order()))
        });
        Self {
            channel,
            instructions,
        }
    }
}

/// Complete looped musical composition made from generator instructions.
#[derive(Debug, Clone, PartialEq)]
pub struct Score {
    /// Playback tempo in beats per minute, from 1 to 400.
    pub tempo_bpm: f32,
    /// Number of musical ticks in one beat.
    pub ticks_per_beat: u32,
    /// Loop length in musical ticks.
    pub loop_ticks: u32,
    /// Independent instrument channels.
    pub tracks: Vec<Track>,
}

impl Score {
    /// Validates timing, channels, notes, velocities, and loop boundaries.
    pub fn validate(&self) -> Result<(), Vec<ScoreError>> {
        let mut errors = Vec::new();
        if !self.tempo_bpm.is_finite() || !(1.0..=400.0).contains(&self.tempo_bpm) {
            errors.push(ScoreError::new("tempo_bpm", "expected 1..=400 BPM"));
        }
        if self.ticks_per_beat == 0 {
            errors.push(ScoreError::new(
                "ticks_per_beat",
                "expected a positive value",
            ));
        }
        if self.loop_ticks == 0 {
            errors.push(ScoreError::new("loop_ticks", "expected a positive value"));
        }
        if self.tracks.is_empty() {
            errors.push(ScoreError::new("tracks", "expected at least one track"));
        }
        let mut channels = std::collections::BTreeSet::new();
        for (track_index, track) in self.tracks.iter().enumerate() {
            let path = format!("tracks[{track_index}]");
            if !channels.insert(track.channel) {
                errors.push(ScoreError::new(
                    format!("{path}.channel"),
                    "duplicate channel",
                ));
            }
            let mut previous_tick = 0;
            let mut active = false;
            let mut ended = false;
            for (instruction_index, timed) in track.instructions.iter().enumerate() {
                let instruction_path = format!("{path}.instructions[{instruction_index}]");
                if ended {
                    errors.push(ScoreError::new(instruction_path, "instruction after End"));
                    continue;
                }
                if instruction_index > 0 && timed.tick < previous_tick {
                    errors.push(ScoreError::new(
                        format!("{instruction_path}.tick"),
                        "instructions are not ordered",
                    ));
                }
                previous_tick = timed.tick;
                if timed.tick > self.loop_ticks {
                    errors.push(ScoreError::new(
                        format!("{instruction_path}.tick"),
                        "instruction exceeds loop length",
                    ));
                }
                match timed.instruction {
                    MusicInstruction::ProgramChange { channel, .. }
                    | MusicInstruction::NoteOn { channel, .. }
                    | MusicInstruction::NoteOff { channel } => {
                        if channel != track.channel {
                            errors.push(ScoreError::new(
                                instruction_path.clone(),
                                "instruction channel differs from track",
                            ));
                        }
                    }
                    MusicInstruction::Marker(_) | MusicInstruction::End => {}
                }
                match timed.instruction {
                    MusicInstruction::NoteOn {
                        frequency,
                        velocity,
                        ..
                    } => {
                        if !frequency.is_finite() || frequency <= 0.0 {
                            errors.push(ScoreError::new(
                                format!("{instruction_path}.frequency"),
                                "expected a finite positive value",
                            ));
                        }
                        if !velocity.is_finite() || !(0.0..=1.0).contains(&velocity) {
                            errors.push(ScoreError::new(
                                format!("{instruction_path}.velocity"),
                                "expected 0..=1",
                            ));
                        }
                        if active {
                            errors.push(ScoreError::new(
                                instruction_path.clone(),
                                "overlapping note on the same channel",
                            ));
                        }
                        active = true;
                    }
                    MusicInstruction::NoteOff { .. } => {
                        if !active {
                            errors.push(ScoreError::new(
                                instruction_path.clone(),
                                "NoteOff without NoteOn",
                            ));
                        }
                        active = false;
                    }
                    MusicInstruction::End => ended = true,
                    MusicInstruction::ProgramChange { .. } | MusicInstruction::Marker(_) => {}
                }
            }
            if active {
                errors.push(ScoreError::new(
                    path,
                    "note remains active at the loop boundary",
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// Score validation diagnostic with a stable field path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreError {
    /// JSON-like path to the invalid score field or instruction.
    pub path: String,
    /// Human-readable validation rule violation.
    pub message: String,
}

impl ScoreError {
    fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for ScoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path, self.message)
    }
}

impl Error for ScoreError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn score() -> Score {
        Score {
            tempo_bpm: 120.0,
            ticks_per_beat: 4,
            loop_ticks: 16,
            tracks: vec![Track::from_notes(
                0,
                FmPreset::Bass,
                &[
                    Note {
                        start_tick: 0,
                        duration_ticks: 4,
                        frequency: 110.0,
                        velocity: 0.8,
                    },
                    Note {
                        start_tick: 4,
                        duration_ticks: 4,
                        frequency: 130.0,
                        velocity: 0.7,
                    },
                ],
            )],
        }
    }

    #[test]
    fn notes_compile_to_ordered_program_and_note_instructions() {
        let score = score();
        score.validate().unwrap();
        let instructions = &score.tracks[0].instructions;
        assert!(matches!(
            instructions[0].instruction,
            MusicInstruction::ProgramChange { .. }
        ));
        assert_eq!(instructions[1].tick, 0);
        assert_eq!(instructions[2].tick, 4);
        assert!(matches!(
            instructions[2].instruction,
            MusicInstruction::NoteOff { .. }
        ));
        assert_eq!(instructions[3].tick, 4);
    }

    #[test]
    fn overlapping_notes_are_rejected_but_back_to_back_notes_are_valid() {
        let mut score = score();
        score.tracks[0] = Track::from_notes(
            0,
            FmPreset::Lead,
            &[
                Note {
                    start_tick: 0,
                    duration_ticks: 6,
                    frequency: 220.0,
                    velocity: 1.0,
                },
                Note {
                    start_tick: 4,
                    duration_ticks: 4,
                    frequency: 330.0,
                    velocity: 1.0,
                },
            ],
        );
        let errors = score.validate().unwrap_err();
        assert!(
            errors
                .iter()
                .any(|error| error.message.contains("overlapping"))
        );
        score.tracks[0] = Track::from_notes(
            0,
            FmPreset::Lead,
            &[
                Note {
                    start_tick: 0,
                    duration_ticks: 4,
                    frequency: 220.0,
                    velocity: 1.0,
                },
                Note {
                    start_tick: 4,
                    duration_ticks: 4,
                    frequency: 330.0,
                    velocity: 1.0,
                },
            ],
        );
        score.validate().unwrap();
    }

    #[test]
    fn invalid_tempo_frequency_velocity_and_loop_are_reported() {
        let mut score = score();
        score.tempo_bpm = f32::NAN;
        score.loop_ticks = 0;
        score.tracks[0].instructions[1].instruction = MusicInstruction::NoteOn {
            channel: 0,
            frequency: -1.0,
            velocity: 2.0,
        };
        let errors = score.validate().unwrap_err();
        assert!(errors.iter().any(|error| error.path == "tempo_bpm"));
        assert!(errors.iter().any(|error| error.path == "loop_ticks"));
        assert!(errors.iter().any(|error| error.path.ends_with("frequency")));
        assert!(errors.iter().any(|error| error.path.ends_with("velocity")));
    }

    #[test]
    fn unsorted_and_dangling_instructions_are_rejected() {
        let mut score = score();
        score.tracks[0].instructions.swap(1, 2);
        assert!(score.validate().is_err());
        let mut dangling = score.clone();
        dangling.tracks[0].instructions.pop();
        assert!(
            dangling
                .validate()
                .unwrap_err()
                .iter()
                .any(|error| error.message.contains("active"))
        );
    }
}
