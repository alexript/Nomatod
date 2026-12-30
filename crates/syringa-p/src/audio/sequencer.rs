//! Sample-accurate score playback, looping, and loop-boundary score transitions.

use std::error::Error;
use std::fmt;

use super::{FmNoteId, FmPreset, FmSynth, MusicInstruction, Note, Score, ScoreError, Track};

const MAX_TRACKS: usize = 32;

/// Score rejected by sequencer construction or a pending transition.
#[derive(Debug, Clone)]
pub enum SequencerError {
    /// One or more score invariants failed validation.
    InvalidScore(Vec<ScoreError>),
    /// The score exceeds the fixed channel capacity of 32 tracks.
    TooManyTracks(usize),
}

impl fmt::Display for SequencerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidScore(errors) => {
                for error in errors {
                    writeln!(formatter, "{error}")?;
                }
                Ok(())
            }
            Self::TooManyTracks(count) => {
                write!(
                    formatter,
                    "sequencer supports {MAX_TRACKS} tracks, found {count}"
                )
            }
        }
    }
}

impl Error for SequencerError {}

/// FM score player with integer musical timing and bounded polyphony.
#[derive(Debug, Clone)]
pub struct Sequencer {
    scores: [Score; 2],
    active_score: usize,
    pending_switch: bool,
    track_indices: [[usize; MAX_TRACKS]; 2],
    track_counts: [usize; 2],
    synth: FmSynth,
    sample_rate: u32,
    tick: u32,
    sample_position: u64,
    total_samples: u64,
    loops: u64,
    switches: u64,
    active_notes: [Option<FmNoteId>; 256],
    programs: [FmPreset; 256],
    playing: bool,
    last_marker: Option<u16>,
}

impl Sequencer {
    /// Validates `score` and starts playback at tick zero and sample zero.
    pub fn new(score: Score, max_voices: usize, sample_rate: u32) -> Result<Self, SequencerError> {
        validate_score(&score)?;
        let count = score.tracks.len();
        Ok(Self {
            scores: [score.clone(), score],
            active_score: 0,
            pending_switch: false,
            track_indices: [[0; MAX_TRACKS]; 2],
            track_counts: [count, count],
            synth: FmSynth::new(max_voices, sample_rate),
            sample_rate,
            tick: 0,
            sample_position: 0,
            total_samples: 0,
            loops: 0,
            switches: 0,
            active_notes: [None; 256],
            programs: [FmPreset::Lead; 256],
            playing: true,
            last_marker: None,
        })
    }

    /// Queues a validated score to replace the current one at the next loop boundary.
    pub fn switch_at_loop(&mut self, score: Score) -> Result<(), SequencerError> {
        validate_score(&score)?;
        let next = 1 - self.active_score;
        self.scores[next] = score;
        self.track_counts[next] = self.scores[next].tracks.len();
        self.track_indices[next] = [0; MAX_TRACKS];
        self.pending_switch = true;
        Ok(())
    }

    /// Replaces `output` with mono samples and advances sample-accurate playback.
    pub fn render(&mut self, output: &mut [f32]) {
        output.fill(0.0);
        for sample in output {
            if self.playing {
                self.process_due_instructions();
            }
            self.synth.mix_into(std::slice::from_mut(sample));
            self.sample_position += 1;
            self.total_samples += 1;
        }
    }

    /// Returns the currently playing score, excluding any pending score.
    pub fn score(&self) -> &Score {
        &self.scores[self.active_score]
    }

    /// Converts a musical tick to its integer sample offset at the configured tempo.
    pub fn sample_for_tick(&self, tick: u32) -> u64 {
        let score = self.score();
        let tempo_milli = (score.tempo_bpm * 1000.0).round().max(1.0) as u128;
        let numerator = u128::from(tick) * u128::from(self.sample_rate) * 60_000;
        let denominator = tempo_milli * u128::from(score.ticks_per_beat.max(1));
        (numerator / denominator) as u64
    }

    /// Returns the number of completed loop boundaries.
    pub fn loop_count(&self) -> u64 {
        self.loops
    }

    /// Returns the number of applied score transitions.
    pub fn switch_count(&self) -> u64 {
        self.switches
    }

    /// Returns the total number of rendered samples since construction.
    pub fn total_samples(&self) -> u64 {
        self.total_samples
    }

    /// Returns the sample offset within the current loop.
    pub fn sample_position(&self) -> u64 {
        self.sample_position
    }

    /// Returns the next musical tick scheduled for processing.
    pub fn current_tick(&self) -> u32 {
        self.tick
    }

    /// Returns the most recent application-defined musical marker.
    pub fn last_marker(&self) -> Option<u16> {
        self.last_marker
    }

    /// Reports whether an `End` instruction has stopped playback.
    pub fn is_playing(&self) -> bool {
        self.playing
    }

    fn process_due_instructions(&mut self) {
        while self.playing {
            if self.sample_for_tick(self.tick) > self.sample_position {
                break;
            }
            let track_count = self.track_counts[self.active_score];
            for track in 0..track_count {
                loop {
                    let index = self.track_indices[self.active_score][track];
                    let timed = self.scores[self.active_score].tracks[track]
                        .instructions
                        .get(index)
                        .copied();
                    let Some(timed) = timed else {
                        break;
                    };
                    if timed.tick != self.tick {
                        break;
                    }
                    self.apply_instruction(timed.instruction);
                    self.track_indices[self.active_score][track] += 1;
                }
            }
            if self.tick == self.score().loop_ticks {
                if self.pending_switch {
                    self.active_score = 1 - self.active_score;
                    self.pending_switch = false;
                    self.switches += 1;
                }
                self.tick = 0;
                self.sample_position = 0;
                self.loops += 1;
                let active = self.active_score;
                self.track_indices[active] = [0; MAX_TRACKS];
            } else {
                self.tick += 1;
            }
        }
    }

    fn apply_instruction(&mut self, instruction: MusicInstruction) {
        match instruction {
            MusicInstruction::ProgramChange { channel, preset } => {
                self.programs[usize::from(channel)] = preset;
            }
            MusicInstruction::NoteOn {
                channel,
                frequency,
                velocity,
            } => {
                let index = usize::from(channel);
                if let Some(previous) = self.active_notes[index].take() {
                    self.synth.note_off(previous);
                }
                let id = self
                    .synth
                    .note_on(self.programs[index].patch(), frequency, velocity);
                self.active_notes[index] = Some(id);
            }
            MusicInstruction::NoteOff { channel } => {
                if let Some(id) = self.active_notes[usize::from(channel)].take() {
                    self.synth.note_off(id);
                }
            }
            MusicInstruction::Marker(marker) => self.last_marker = Some(marker),
            MusicInstruction::End => self.playing = false,
        }
    }
}

fn validate_score(score: &Score) -> Result<(), SequencerError> {
    score.validate().map_err(SequencerError::InvalidScore)?;
    if score.tracks.len() > MAX_TRACKS {
        return Err(SequencerError::TooManyTracks(score.tracks.len()));
    }
    Ok(())
}

pub mod compiled {
    use super::{FmPreset, Note, Score, Track};

    pub const RELAY_BASS: [Note; 4] = [
        Note {
            start_tick: 0,
            duration_ticks: 4,
            frequency: 110.0,
            velocity: 0.7,
        },
        Note {
            start_tick: 4,
            duration_ticks: 4,
            frequency: 130.81,
            velocity: 0.7,
        },
        Note {
            start_tick: 8,
            duration_ticks: 4,
            frequency: 146.83,
            velocity: 0.7,
        },
        Note {
            start_tick: 12,
            duration_ticks: 4,
            frequency: 98.0,
            velocity: 0.7,
        },
    ];

    pub const RELAY_BELL: [Note; 2] = [
        Note {
            start_tick: 0,
            duration_ticks: 8,
            frequency: 440.0,
            velocity: 0.35,
        },
        Note {
            start_tick: 8,
            duration_ticks: 8,
            frequency: 523.25,
            velocity: 0.35,
        },
    ];

    pub const TUNDRA_LEAD: [Note; 4] = [
        Note {
            start_tick: 0,
            duration_ticks: 4,
            frequency: 329.63,
            velocity: 0.5,
        },
        Note {
            start_tick: 4,
            duration_ticks: 4,
            frequency: 392.0,
            velocity: 0.5,
        },
        Note {
            start_tick: 8,
            duration_ticks: 4,
            frequency: 493.88,
            velocity: 0.5,
        },
        Note {
            start_tick: 12,
            duration_ticks: 2,
            frequency: 587.33,
            velocity: 0.5,
        },
    ];

    pub fn relay() -> Score {
        Score {
            tempo_bpm: 120.0,
            ticks_per_beat: 4,
            loop_ticks: 16,
            tracks: vec![
                Track::from_notes(0, FmPreset::Bass, &RELAY_BASS),
                Track::from_notes(1, FmPreset::Bell, &RELAY_BELL),
            ],
        }
    }

    pub fn tundra() -> Score {
        Score {
            tempo_bpm: 140.0,
            ticks_per_beat: 4,
            loop_ticks: 14,
            tracks: vec![Track::from_notes(0, FmPreset::Lead, &TUNDRA_LEAD)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_timing_has_exact_tick_and_loop_offsets() {
        let sequencer = Sequencer::new(compiled::relay(), 8, 48_000).unwrap();
        assert_eq!(sequencer.sample_for_tick(1), 6000);
        assert_eq!(sequencer.sample_for_tick(16), 96_000);
    }

    #[test]
    fn two_loops_have_no_sample_drift() {
        let mut sequencer = Sequencer::new(compiled::relay(), 8, 48_000).unwrap();
        let mut output = vec![0.0; 192_001];
        for chunk in output.chunks_mut(997) {
            sequencer.render(chunk);
        }
        assert_eq!(sequencer.loop_count(), 2);
        assert_eq!(sequencer.total_samples(), 192_001);
        assert_eq!(sequencer.sample_position(), 1);
        assert!(output.iter().any(|sample| sample.abs() > 0.0));
    }

    #[test]
    fn pending_score_switches_exactly_at_loop_boundary() {
        let mut sequencer = Sequencer::new(compiled::relay(), 8, 48_000).unwrap();
        sequencer.switch_at_loop(compiled::tundra()).unwrap();
        let mut first_loop = vec![0.0; 96_001];
        sequencer.render(&mut first_loop);
        assert_eq!(sequencer.switch_count(), 1);
        assert_eq!(sequencer.score().tempo_bpm, 140.0);
        assert_eq!(sequencer.sample_for_tick(14), 72_000);
        let mut second_loop = vec![0.0; 72_001];
        sequencer.render(&mut second_loop);
        assert_eq!(sequencer.loop_count(), 2);
        assert_eq!(sequencer.total_samples(), 168_002);
        assert_eq!(sequencer.sample_position(), 2);
    }
}
