//! Data-driven musical notes, timed instructions, tracks, and score validation.

use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::FmPreset;

/// Minimum energetic-music tempo in BPM.
pub const ENERGETIC_TEMPO_MIN_BPM: f32 = 120.0;
/// Maximum energetic-music tempo in BPM.
pub const ENERGETIC_TEMPO_MAX_BPM: f32 = 180.0;
/// Maximum polyphonic lanes addressable on one channel or track.
pub const MAX_TRACK_LANES: usize = 8;

/// One note in musical ticks, compiled into note-on and note-off instructions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum MusicInstruction {
    ProgramChange {
        channel: u8,
        preset: FmPreset,
    },
    ProgramSlot {
        channel: u8,
        slot: u8,
    },
    NoteOn {
        channel: u8,
        frequency: f32,
        velocity: f32,
    },
    NoteOff {
        channel: u8,
    },
    NoteOnLane {
        channel: u8,
        lane: u8,
        frequency: f32,
        velocity: f32,
    },
    NoteOffLane {
        channel: u8,
        lane: u8,
    },
    Marker(u16),
    End,
}

impl MusicInstruction {
    pub(crate) fn order(self) -> u8 {
        match self {
            Self::ProgramChange { .. } | Self::ProgramSlot { .. } => 0,
            Self::NoteOff { .. } | Self::NoteOffLane { .. } => 1,
            Self::NoteOn { .. } | Self::NoteOnLane { .. } => 2,
            Self::Marker(_) => 3,
            Self::End => 4,
        }
    }

    fn channel(self) -> Option<u8> {
        match self {
            Self::ProgramChange { channel, .. }
            | Self::ProgramSlot { channel, .. }
            | Self::NoteOn { channel, .. }
            | Self::NoteOff { channel }
            | Self::NoteOnLane { channel, .. }
            | Self::NoteOffLane { channel, .. } => Some(channel),
            Self::Marker(_) | Self::End => None,
        }
    }

    fn lane(self) -> Option<u8> {
        match self {
            Self::NoteOnLane { lane, .. } | Self::NoteOffLane { lane, .. } => Some(lane),
            Self::NoteOn { .. } | Self::NoteOff { .. } => Some(0),
            _ => None,
        }
    }
}

/// Musical instruction and its loop-relative tick.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimedInstruction {
    pub tick: u32,
    pub instruction: MusicInstruction,
}

/// Ordered instructions assigned to one sequencer channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
        Self {
            channel,
            instructions,
        }
        .sorted()
    }

    /// Compiles notes (including chords) onto explicit polyphonic lanes.
    ///
    /// Greedy lane assignment gives every note the first lane free at `start_tick`.
    /// Returns an error when more than `lanes` notes overlap simultaneously.
    pub fn from_polyphonic_notes(
        channel: u8,
        preset: FmPreset,
        notes: &[Note],
        lanes: u8,
    ) -> Result<Self, ScoreError> {
        Self::from_polyphonic_program(
            channel,
            MusicInstruction::ProgramChange { channel, preset },
            notes,
            lanes,
        )
    }

    /// Compiles notes using a patch from the sequencer's patch-slot table.
    pub fn from_patch_slot(
        channel: u8,
        slot: u8,
        notes: &[Note],
        lanes: u8,
    ) -> Result<Self, ScoreError> {
        Self::from_polyphonic_program(
            channel,
            MusicInstruction::ProgramSlot { channel, slot },
            notes,
            lanes,
        )
    }

    fn from_polyphonic_program(
        channel: u8,
        program: MusicInstruction,
        notes: &[Note],
        lanes: u8,
    ) -> Result<Self, ScoreError> {
        let lane_count = usize::from(lanes).min(MAX_TRACK_LANES);
        if lane_count == 0 {
            return Err(ScoreError::new("lanes", "expected 1..=8 lanes"));
        }
        let mut ordered: Vec<(usize, Note)> = notes.iter().copied().enumerate().collect();
        ordered.sort_by_key(|(original, note)| (note.start_tick, *original));
        let mut lane_ends = vec![0_u32; lane_count];
        let mut assignments = Vec::with_capacity(notes.len());
        for (original, note) in ordered {
            if note.duration_ticks == 0 {
                return Err(ScoreError::new(
                    format!("notes[{original}].duration_ticks"),
                    "expected a positive duration",
                ));
            }
            let end_tick = note.start_tick.saturating_add(note.duration_ticks);
            let assigned = (0..lane_count).find(|lane| lane_ends[*lane] <= note.start_tick);
            let Some(lane) = assigned else {
                return Err(ScoreError::new(
                    format!("notes[{original}]"),
                    format!("exceeds {lane_count} simultaneous polyphonic lanes"),
                ));
            };
            lane_ends[lane] = end_tick;
            assignments.push((original, lane as u8, note));
        }
        assignments.sort_by_key(|(original, _, _)| *original);
        let mut instructions = vec![TimedInstruction {
            tick: 0,
            instruction: program,
        }];
        for (_, lane, note) in assignments {
            instructions.push(TimedInstruction {
                tick: note.start_tick,
                instruction: MusicInstruction::NoteOnLane {
                    channel,
                    lane,
                    frequency: note.frequency,
                    velocity: note.velocity,
                },
            });
            instructions.push(TimedInstruction {
                tick: note.start_tick.saturating_add(note.duration_ticks),
                instruction: MusicInstruction::NoteOffLane { channel, lane },
            });
        }
        Ok(Self {
            channel,
            instructions,
        }
        .sorted())
    }

    fn sorted(mut self) -> Self {
        self.instructions.sort_by(|left, right| {
            left.tick
                .cmp(&right.tick)
                .then_with(|| left.instruction.order().cmp(&right.instruction.order()))
        });
        self
    }
}

/// Complete looped musical composition made from generator instructions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
            let mut active_lanes = [false; MAX_TRACK_LANES];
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
                if let Some(channel) = timed.instruction.channel()
                    && channel != track.channel
                {
                    errors.push(ScoreError::new(
                        instruction_path.clone(),
                        "instruction channel differs from track",
                    ));
                }
                match timed.instruction {
                    MusicInstruction::NoteOn {
                        frequency,
                        velocity,
                        ..
                    }
                    | MusicInstruction::NoteOnLane {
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
                        let lane = usize::from(timed.instruction.lane().unwrap_or(0));
                        if let Some(active) = active_lanes.get_mut(lane) {
                            if *active {
                                errors.push(ScoreError::new(
                                    instruction_path.clone(),
                                    "overlapping note on the same channel lane",
                                ));
                            }
                            *active = true;
                        } else {
                            errors.push(ScoreError::new(
                                format!("{instruction_path}.lane"),
                                format!("expected lane in 0..{}", MAX_TRACK_LANES - 1),
                            ));
                        }
                    }
                    MusicInstruction::NoteOff { .. } | MusicInstruction::NoteOffLane { .. } => {
                        let lane = usize::from(timed.instruction.lane().unwrap_or(0));
                        if let Some(active) = active_lanes.get_mut(lane) {
                            if !*active {
                                errors.push(ScoreError::new(
                                    instruction_path.clone(),
                                    "NoteOff without NoteOn",
                                ));
                            }
                            *active = false;
                        } else {
                            errors.push(ScoreError::new(
                                format!("{instruction_path}.lane"),
                                format!("expected lane in 0..{}", MAX_TRACK_LANES - 1),
                            ));
                        }
                    }
                    MusicInstruction::End => ended = true,
                    MusicInstruction::ProgramChange { .. }
                    | MusicInstruction::ProgramSlot { .. }
                    | MusicInstruction::Marker(_) => {}
                }
            }
            if active_lanes.iter().any(|active| *active) {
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

    /// Returns whether tempo lies in the energetic 120–180 BPM band.
    pub fn is_energetic_tempo(&self) -> bool {
        (ENERGETIC_TEMPO_MIN_BPM..=ENERGETIC_TEMPO_MAX_BPM).contains(&self.tempo_bpm)
    }

    /// Converts a rational beat count (e.g. 3/8 triplet, 3/4 dotted half) to integer ticks.
    pub fn ticks_for_beats(&self, numerator: u32, denominator: u32) -> u32 {
        let product = u64::from(numerator) * u64::from(self.ticks_per_beat);
        (product / u64::from(denominator.max(1))).min(u64::from(u32::MAX)) as u32
    }
}

/// One ordered step of a [`SongForm`]: a section playing a pattern for several passes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormSection {
    /// Human-readable section name, e.g. `intro`, `main`, `chorus`, `bridge`, `solo`.
    pub name: String,
    /// Index into [`SongForm::patterns`] used on the first pass.
    pub pattern_index: usize,
    /// Total number of passes of this section (must be at least 1).
    pub repeats: u32,
    /// Optional alternate pattern used from pass 2 onward (A/A' variation).
    pub variation_pattern_index: Option<usize>,
}

impl FormSection {
    /// Creates a section without variation.
    pub fn new(name: impl Into<String>, pattern_index: usize, repeats: u32) -> Self {
        Self {
            name: name.into(),
            pattern_index,
            repeats,
            variation_pattern_index: None,
        }
    }

    /// Uses `pattern_index` from pass 2 onward while keeping `pattern_index` on pass 1.
    pub fn with_variation(mut self, variation_pattern_index: usize) -> Self {
        self.variation_pattern_index = Some(variation_pattern_index);
        self
    }
}

/// Multi-section musical form with ordered sections, repeat variations, and full-form loop.
///
/// Timing across all sections uses the form's `tempo_bpm` and `ticks_per_beat`; each
/// pattern supplies its own `loop_ticks` and track instructions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SongForm {
    pub tempo_bpm: f32,
    pub ticks_per_beat: u32,
    pub patterns: Vec<Score>,
    pub sections: Vec<FormSection>,
    pub loop_form: bool,
}

impl SongForm {
    /// Builds a single-score loop compatible with legacy score playback.
    pub fn from_score(score: Score) -> Self {
        Self {
            tempo_bpm: score.tempo_bpm,
            ticks_per_beat: score.ticks_per_beat,
            patterns: vec![score],
            sections: vec![FormSection::new("main", 0, 1)],
            loop_form: true,
        }
    }

    /// Validates tempo, patterns, section indices, and repeat counts.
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
        if self.patterns.is_empty() {
            errors.push(ScoreError::new("patterns", "expected at least one pattern"));
        }
        for (index, pattern) in self.patterns.iter().enumerate() {
            if let Err(pattern_errors) = pattern.validate() {
                for error in pattern_errors {
                    errors.push(ScoreError::new(
                        format!("patterns[{index}].{}", error.path),
                        error.message,
                    ));
                }
            }
        }
        if self.sections.is_empty() {
            errors.push(ScoreError::new("sections", "expected at least one section"));
        }
        for (index, section) in self.sections.iter().enumerate() {
            if section.repeats == 0 {
                errors.push(ScoreError::new(
                    format!("sections[{index}].repeats"),
                    "expected at least one repeat",
                ));
            }
            if section.pattern_index >= self.patterns.len() {
                errors.push(ScoreError::new(
                    format!("sections[{index}].pattern_index"),
                    "pattern index out of bounds",
                ));
            }
            if let Some(variation) = section.variation_pattern_index
                && variation >= self.patterns.len()
            {
                errors.push(ScoreError::new(
                    format!("sections[{index}].variation_pattern_index"),
                    "variation pattern index out of bounds",
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Returns whether tempo lies in the energetic 120–180 BPM band.
    pub fn is_energetic_tempo(&self) -> bool {
        (ENERGETIC_TEMPO_MIN_BPM..=ENERGETIC_TEMPO_MAX_BPM).contains(&self.tempo_bpm)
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
    pub(crate) fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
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

    #[test]
    fn polyphonic_lanes_allow_chords_and_bound_simultaneous_notes() {
        let chord = [
            Note {
                start_tick: 0,
                duration_ticks: 12,
                frequency: 261.63,
                velocity: 0.8,
            },
            Note {
                start_tick: 0,
                duration_ticks: 12,
                frequency: 329.63,
                velocity: 0.8,
            },
            Note {
                start_tick: 0,
                duration_ticks: 12,
                frequency: 392.0,
                velocity: 0.8,
            },
            Note {
                start_tick: 0,
                duration_ticks: 12,
                frequency: 493.88,
                velocity: 0.8,
            },
            Note {
                start_tick: 6,
                duration_ticks: 6,
                frequency: 587.33,
                velocity: 0.7,
            },
        ];
        let track = Track::from_polyphonic_notes(0, FmPreset::ElectricPiano, &chord, 5).unwrap();
        let score = Score {
            tempo_bpm: 140.0,
            ticks_per_beat: 12,
            loop_ticks: 24,
            tracks: vec![track],
        };
        score.validate().unwrap();

        let too_narrow = Track::from_polyphonic_notes(0, FmPreset::Lead, &chord, 2).unwrap_err();
        assert!(too_narrow.message.contains("2 simultaneous"));
        assert!(Track::from_polyphonic_notes(0, FmPreset::Lead, &chord, 0).is_err());

        let mut bad = score.clone();
        bad.tracks[0].instructions.push(TimedInstruction {
            tick: 2,
            instruction: MusicInstruction::NoteOnLane {
                channel: 0,
                lane: 0,
                frequency: 999.0,
                velocity: 0.5,
            },
        });
        bad.tracks[0].instructions.push(TimedInstruction {
            tick: 20,
            instruction: MusicInstruction::NoteOffLane {
                channel: 0,
                lane: 0,
            },
        });
        bad.tracks[0].instructions.sort_by_key(|item| item.tick);
        assert!(bad.validate().is_err());
    }

    #[test]
    fn rhythms_tempo_band_and_score_json_roundtrip() {
        let score = Score {
            tempo_bpm: 150.0,
            ticks_per_beat: 24,
            loop_ticks: 96,
            tracks: vec![Track::from_notes(
                0,
                FmPreset::Brass,
                &[
                    Note {
                        start_tick: 0,
                        duration_ticks: 8,
                        frequency: 220.0,
                        velocity: 0.7,
                    },
                    Note {
                        start_tick: 8,
                        duration_ticks: 8,
                        frequency: 247.0,
                        velocity: 0.7,
                    },
                    Note {
                        start_tick: 16,
                        duration_ticks: 8,
                        frequency: 262.0,
                        velocity: 0.7,
                    },
                    Note {
                        start_tick: 30,
                        duration_ticks: 18,
                        frequency: 330.0,
                        velocity: 0.6,
                    },
                    Note {
                        start_tick: 54,
                        duration_ticks: 6,
                        frequency: 392.0,
                        velocity: 0.6,
                    },
                ],
            )],
        };
        assert!(score.validate().is_ok());
        assert!(score.is_energetic_tempo());
        assert_eq!(score.ticks_for_beats(1, 2), 12);
        assert_eq!(score.ticks_for_beats(1, 4), 6);
        assert_eq!(score.ticks_for_beats(1, 3), 8);
        assert_eq!(score.ticks_for_beats(3, 4), 18);
        assert_eq!(score.ticks_for_beats(3, 2), 36);

        let mut slow = score.clone();
        slow.tempo_bpm = 110.0;
        assert!(!slow.is_energetic_tempo());
        let mut fast = score.clone();
        fast.tempo_bpm = 181.0;
        assert!(!fast.is_energetic_tempo());

        let json = serde_json::to_string(&score).unwrap();
        let restored: Score = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, score);
    }

    #[test]
    fn song_form_validation_catches_bad_indices_and_repeats() {
        let pattern = score();
        let mut form = SongForm {
            tempo_bpm: 132.0,
            ticks_per_beat: 4,
            patterns: vec![pattern],
            sections: vec![
                FormSection::new("intro", 0, 1),
                FormSection::new("chorus", 0, 2).with_variation(0),
            ],
            loop_form: true,
        };
        assert!(form.validate().is_ok());
        form.sections[1].repeats = 0;
        form.sections[0].variation_pattern_index = Some(7);
        let errors = form.validate().unwrap_err();
        assert!(errors.iter().any(|e| e.path.ends_with("repeats")));
        assert!(
            errors
                .iter()
                .any(|e| e.path.contains("variation_pattern_index"))
        );
    }
}
