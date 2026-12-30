//! Bounded-polyphony FM synthesizer and built-in instrument presets.

use super::{Adsr, FmAlgorithm, FmOperator, FmPatch, FmVoice};

/// Built-in FM instrument family used by musical tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FmPreset {
    Bass,
    Bell,
    Lead,
}

impl FmPreset {
    /// Returns a fresh patch value for this preset.
    pub fn patch(self) -> FmPatch {
        match self {
            Self::Bass => FmPatch::bass(),
            Self::Bell => FmPatch::bell(),
            Self::Lead => FmPatch::lead(),
        }
    }
}

/// Handle used to stop or inspect a playing FM note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FmNoteId(pub u16);

#[derive(Debug, Clone)]
struct FmSlot {
    id: FmNoteId,
    voice: Option<FmVoice>,
    age: u64,
}

/// FM synthesizer with preallocated voice slots and oldest-note stealing.
#[derive(Debug, Clone)]
pub struct FmSynth {
    slots: Vec<FmSlot>,
    sample_rate: u32,
    next_id: u16,
    age: u64,
}

impl FmSynth {
    /// Allocates at least one voice slot and sets the output sample rate in Hz.
    pub fn new(max_voices: usize, sample_rate: u32) -> Self {
        Self {
            slots: (0..max_voices.max(1))
                .map(|_| FmSlot {
                    id: FmNoteId(0),
                    voice: None,
                    age: 0,
                })
                .collect(),
            sample_rate: sample_rate.max(1),
            next_id: 0,
            age: 0,
        }
    }

    /// Starts a note with an automatically assigned handle.
    pub fn note_on(&mut self, patch: FmPatch, frequency: f32, velocity: f32) -> FmNoteId {
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let id = FmNoteId(self.next_id);
        self.note_on_with_id(id, patch, frequency, velocity);
        id
    }

    /// Starts a note with a caller-provided handle, stealing the oldest slot if full.
    pub fn note_on_with_id(&mut self, id: FmNoteId, patch: FmPatch, frequency: f32, velocity: f32) {
        let index = self
            .slots
            .iter()
            .position(|slot| slot.voice.as_ref().is_none_or(|voice| !voice.is_active()))
            .unwrap_or_else(|| {
                self.slots
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, slot)| slot.age)
                    .map(|(index, _)| index)
                    .unwrap_or(0)
            });
        self.next_id = self.next_id.max(id.0);
        self.age += 1;
        self.slots[index] = FmSlot {
            id,
            voice: Some(FmVoice::new(patch, frequency, velocity, self.sample_rate)),
            age: self.age,
        };
    }

    /// Starts the release phase for a note if its handle is still active.
    pub fn note_off(&mut self, id: FmNoteId) {
        if let Some(voice) = self
            .slots
            .iter_mut()
            .find(|slot| slot.id == id)
            .and_then(|slot| slot.voice.as_mut())
        {
            voice.note_off();
        }
    }

    /// Replaces `output` with synthesized mono samples.
    pub fn render(&mut self, output: &mut [f32]) {
        output.fill(0.0);
        self.mix_into(output);
    }

    /// Mixes synthesized samples into `output`, clamping every result to `[-1, 1]`.
    pub fn mix_into(&mut self, output: &mut [f32]) {
        let scale = 1.0 / (self.slots.len() as f32).sqrt();
        for sample in output {
            for slot in &mut self.slots {
                if let Some(voice) = &mut slot.voice {
                    *sample += voice.next_sample() * scale;
                }
            }
            *sample = if sample.is_finite() {
                sample.clamp(-1.0, 1.0)
            } else {
                0.0
            };
        }
        for slot in &mut self.slots {
            if slot.voice.as_ref().is_some_and(|voice| !voice.is_active()) {
                slot.voice = None;
            }
        }
    }

    /// Returns the number of currently active voice slots.
    pub fn active_voices(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.voice.as_ref().is_some_and(|voice| voice.is_active()))
            .count()
    }

    /// Returns a playing note's base frequency, or `None` if its slot was released.
    pub fn note_frequency(&self, id: FmNoteId) -> Option<f32> {
        self.slots
            .iter()
            .find(|slot| slot.id == id)
            .and_then(|slot| slot.voice.as_ref())
            .map(|voice| voice.frequency())
    }
}

impl FmPatch {
    /// Creates the built-in low-frequency instrument patch.
    pub fn bass() -> Self {
        Self {
            operators: [
                operator(1.0, 0.9, 0.002, 0.08, 0.65, 0.08),
                operator(0.5, 0.7, 0.001, 0.05, 0.5, 0.06),
                operator(2.0, 0.25, 0.003, 0.12, 0.3, 0.08),
                operator(1.0, 0.3, 0.001, 0.08, 0.2, 0.06),
            ],
            algorithm: FmAlgorithm::Split,
            master_level: 0.75,
            ..Self::simple()
        }
    }

    /// Creates the built-in decaying metallic instrument patch.
    pub fn bell() -> Self {
        Self {
            operators: [
                operator(1.0, 0.8, 0.001, 0.5, 0.15, 0.3),
                operator(2.01, 0.55, 0.001, 0.35, 0.1, 0.25),
                operator(3.99, 0.35, 0.001, 0.25, 0.05, 0.2),
                operator(7.0, 0.2, 0.001, 0.15, 0.0, 0.15),
            ],
            algorithm: FmAlgorithm::Cascade,
            master_level: 0.6,
            ..Self::simple()
        }
    }

    /// Creates the built-in sustained melodic instrument patch.
    pub fn lead() -> Self {
        let mut modulation = [[0.0; 4]; 4];
        modulation[0][1] = 0.9;
        modulation[0][3] = 0.35;
        modulation[2][3] = 1.1;
        Self {
            operators: [
                operator(1.0, 0.75, 0.01, 0.08, 0.7, 0.1),
                operator(1.5, 0.4, 0.006, 0.1, 0.4, 0.08),
                operator(2.0, 0.45, 0.01, 0.08, 0.5, 0.1),
                operator(3.0, 0.25, 0.004, 0.06, 0.3, 0.08),
            ],
            algorithm: FmAlgorithm::Matrix,
            modulation,
            carriers: [0.65, 0.0, 0.35, 0.0],
            master_level: 0.65,
        }
    }
}

fn operator(
    ratio: f32,
    level: f32,
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
) -> FmOperator {
    FmOperator {
        ratio,
        level,
        envelope: Adsr {
            attack,
            decay,
            sustain,
            release,
        },
        ..FmOperator::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polyphony_allocates_and_steals_fixed_slots() {
        let mut synth = FmSynth::new(2, 48_000);
        let first = synth.note_on(FmPatch::bass(), 110.0, 1.0);
        synth.note_on(FmPatch::bell(), 440.0, 1.0);
        let third = synth.note_on(FmPatch::lead(), 660.0, 1.0);
        assert_eq!(synth.active_voices(), 2);
        assert_eq!(synth.note_frequency(first), None);
        assert_eq!(synth.note_frequency(third), Some(660.0));
    }

    #[test]
    fn cloned_synths_render_identical_finite_samples() {
        let mut first = FmSynth::new(4, 48_000);
        first.note_on(FmPatch::bass(), 110.0, 0.8);
        first.note_on(FmPatch::bell(), 440.0, 0.7);
        let mut second = first.clone();
        let mut left = vec![0.0; 1024];
        let mut right = vec![0.0; 1024];
        first.render(&mut left);
        second.render(&mut right);
        assert_eq!(left, right);
        assert!(left.iter().any(|sample| sample.abs() > 0.0));
        assert!(
            left.iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
        );
    }

    #[test]
    fn note_off_releases_polyphonic_voices() {
        let mut synth = FmSynth::new(1, 48_000);
        let id = synth.note_on(FmPatch::bass(), 110.0, 1.0);
        synth.note_off(id);
        let mut output = vec![0.0; 4096];
        synth.render(&mut output);
        assert_eq!(synth.active_voices(), 0);
    }

    #[test]
    fn factory_patches_have_distinct_timbres() {
        let mut bass = FmSynth::new(1, 48_000);
        let mut bell = FmSynth::new(1, 48_000);
        bass.note_on(FmPatch::bass(), 220.0, 1.0);
        bell.note_on(FmPatch::bell(), 220.0, 1.0);
        let mut bass_output = [0.0; 256];
        let mut bell_output = [0.0; 256];
        bass.render(&mut bass_output);
        bell.render(&mut bell_output);
        let difference = bass_output
            .iter()
            .zip(bell_output)
            .map(|(left, right)| (left - right).abs())
            .sum::<f32>();
        assert!(difference > 1.0);
    }
}
