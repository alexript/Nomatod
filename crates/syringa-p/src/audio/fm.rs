//! Four-operator FM patches, envelopes, and sample-by-sample voices.

use std::f32::consts::TAU;

/// Attack, decay, sustain, and release envelope parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Adsr {
    /// Time in seconds from zero to full level.
    pub attack: f32,
    /// Time in seconds from full level to the sustain level.
    pub decay: f32,
    /// Held level in the range `0.0..=1.0`.
    pub sustain: f32,
    /// Time in seconds from the current level to silence after note-off.
    pub release: f32,
}

impl Default for Adsr {
    fn default() -> Self {
        Self {
            attack: 0.005,
            decay: 0.1,
            sustain: 0.7,
            release: 0.2,
        }
    }
}

/// Current phase of an [`Envelope`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeStage {
    Attack,
    Decay,
    Sustain,
    Release,
    Idle,
}

/// Sample-driven ADSR state starting in the attack phase.
#[derive(Debug, Clone, Copy)]
pub struct Envelope {
    /// Current envelope phase.
    pub stage: EnvelopeStage,
    /// Current normalized amplitude.
    pub value: f32,
    settings: Adsr,
}

impl Envelope {
    /// Creates an envelope at zero amplitude in the attack phase.
    pub fn new(settings: Adsr) -> Self {
        Self {
            stage: EnvelopeStage::Attack,
            value: 0.0,
            settings,
        }
    }

    /// Advances the envelope by one sample at `sample_rate` Hz.
    pub fn next(&mut self, sample_rate: u32) {
        let rate = sample_rate.max(1) as f32;
        match self.stage {
            EnvelopeStage::Attack => {
                self.value += duration_step(self.settings.attack, rate);
                if self.value >= 1.0 {
                    self.value = 1.0;
                    self.stage = EnvelopeStage::Decay;
                }
            }
            EnvelopeStage::Decay => {
                self.value -= duration_step(self.settings.decay, rate);
                let sustain = unit(self.settings.sustain);
                if self.value <= sustain {
                    self.value = sustain;
                    self.stage = EnvelopeStage::Sustain;
                }
            }
            EnvelopeStage::Sustain => {}
            EnvelopeStage::Release => {
                self.value -= duration_step(self.settings.release, rate);
                if self.value <= 0.0 {
                    self.value = 0.0;
                    self.stage = EnvelopeStage::Idle;
                }
            }
            EnvelopeStage::Idle => self.value = 0.0,
        }
    }

    /// Starts the release phase unless the envelope is already idle.
    pub fn release(&mut self) {
        if self.stage != EnvelopeStage::Idle {
            self.stage = EnvelopeStage::Release;
        }
    }
}

/// Configuration of one oscillator in a four-operator FM patch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FmOperator {
    /// Frequency multiplier relative to the played note.
    pub ratio: f32,
    /// Additional tuning offset in cents.
    pub detune_cents: f32,
    /// Normalized oscillator output level.
    pub level: f32,
    /// Self-modulation amount from the previous sample.
    pub feedback: f32,
    /// Oscillator amplitude envelope.
    pub envelope: Adsr,
}

impl Default for FmOperator {
    fn default() -> Self {
        Self {
            ratio: 1.0,
            detune_cents: 0.0,
            level: 0.0,
            feedback: 0.0,
            envelope: Adsr::default(),
        }
    }
}

/// Built-in modulation routing or a caller-defined matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FmAlgorithm {
    Cascade,
    Parallel,
    Split,
    Matrix,
}

/// Complete four-operator FM instrument definition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FmPatch {
    /// Oscillators participating in modulation and output routing.
    pub operators: [FmOperator; 4],
    /// Modulation topology.
    pub algorithm: FmAlgorithm,
    /// Destination-to-source modulation weights used by `Matrix`.
    pub modulation: [[f32; 4]; 4],
    /// Output weights for each operator used by `Matrix`.
    pub carriers: [f32; 4],
    /// Normalized instrument output level.
    pub master_level: f32,
}

impl FmPatch {
    /// Creates a single-carrier patch suitable for further customization.
    pub fn simple() -> Self {
        let carrier = FmOperator {
            level: 1.0,
            ..FmOperator::default()
        };
        Self {
            operators: [
                carrier,
                FmOperator::default(),
                FmOperator::default(),
                FmOperator::default(),
            ],
            algorithm: FmAlgorithm::Cascade,
            modulation: [[0.0; 4]; 4],
            carriers: [1.0, 0.0, 0.0, 0.0],
            master_level: 0.8,
        }
    }

    fn routing(&self) -> ([[f32; 4]; 4], [f32; 4]) {
        let mut modulation = [[0.0; 4]; 4];
        let carriers = match self.algorithm {
            FmAlgorithm::Cascade => {
                modulation[0][1] = 1.6;
                modulation[1][2] = 1.2;
                modulation[2][3] = 0.8;
                [1.0, 0.0, 0.0, 0.0]
            }
            FmAlgorithm::Parallel => {
                modulation[0][2] = 1.2;
                modulation[1][3] = 1.2;
                [0.5, 0.5, 0.0, 0.0]
            }
            FmAlgorithm::Split => {
                modulation[0][1] = 1.5;
                modulation[2][3] = 0.8;
                [0.6, 0.0, 0.4, 0.0]
            }
            FmAlgorithm::Matrix => {
                modulation = self.modulation;
                self.carriers
            }
        };
        (modulation, carriers)
    }
}

#[derive(Debug, Clone, Copy)]
struct OperatorState {
    phase: f32,
    previous: f32,
    envelope: Envelope,
}

/// Stateful FM voice producing one finite sample at a time.
#[derive(Debug, Clone)]
pub struct FmVoice {
    patch: FmPatch,
    operators: [OperatorState; 4],
    frequency: f32,
    velocity: f32,
    sample_rate: u32,
    modulation: [[f32; 4]; 4],
    carriers: [f32; 4],
    carrier_sum: f32,
    phase_increments: [f32; 4],
    master_level: f32,
    active: bool,
}

impl FmVoice {
    /// Starts a voice with frequency in Hz and velocity normalized to `0.0..=1.0`.
    pub fn new(patch: FmPatch, frequency: f32, velocity: f32, sample_rate: u32) -> Self {
        let sample_rate = sample_rate.max(1);
        let maximum_frequency = sample_rate as f32 * 0.45;
        let frequency = if frequency.is_finite() {
            frequency.abs().clamp(0.01, maximum_frequency)
        } else {
            0.01
        };
        let (modulation, carriers) = patch.routing();
        let carrier_sum = carriers
            .iter()
            .map(|weight| finite_or(*weight, 0.0).abs())
            .sum::<f32>()
            .max(0.001);
        let phase_increments = patch.operators.map(|operator| {
            let ratio = finite_or(operator.ratio, 1.0).abs().clamp(0.0, 32.0);
            let detune = finite_or(operator.detune_cents, 0.0).clamp(-1200.0, 1200.0);
            frequency * ratio * 2.0_f32.powf(detune / 1200.0) * TAU / sample_rate as f32
        });
        Self {
            operators: patch.operators.map(|operator| OperatorState {
                phase: 0.0,
                previous: 0.0,
                envelope: Envelope::new(operator.envelope),
            }),
            patch,
            frequency,
            velocity: unit(velocity),
            sample_rate,
            modulation,
            carriers,
            carrier_sum,
            phase_increments,
            master_level: unit(patch.master_level),
            active: true,
        }
    }

    /// Produces the next sample in `[-1.0, 1.0]`, or silence after the release ends.
    pub fn next_sample(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let mut outputs = [0.0_f32; 4];
        for index in (0..4).rev() {
            let operator = self.patch.operators[index];
            let state = &mut self.operators[index];
            let mut modulation = 0.0;
            for source in 0..4 {
                let amount = finite_or(self.modulation[index][source], 0.0);
                modulation += amount * outputs[source];
            }
            let feedback = finite_or(operator.feedback, 0.0).clamp(-4.0, 4.0) * state.previous;
            let phase = state.phase + modulation + feedback;
            let envelope = state.envelope.value;
            outputs[index] = phase.sin() * unit(operator.level) * envelope;
            state.previous = outputs[index];
            state.phase += self.phase_increments[index];
            if state.phase >= TAU {
                state.phase %= TAU;
            }
            state.envelope.next(self.sample_rate);
        }
        let mixed = outputs
            .iter()
            .zip(self.carriers)
            .map(|(sample, carrier)| sample * finite_or(carrier, 0.0))
            .sum::<f32>()
            / self.carrier_sum;
        if self
            .operators
            .iter()
            .all(|state| state.envelope.stage == EnvelopeStage::Idle)
        {
            self.active = false;
        }
        let output = mixed * self.master_level * self.velocity * self.velocity;
        if output.is_finite() {
            output.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }

    /// Starts release on every operator in the voice.
    pub fn note_off(&mut self) {
        for operator in &mut self.operators {
            operator.envelope.release();
        }
    }

    /// Reports whether at least one operator envelope has not become idle.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Returns the clamped base frequency in Hz.
    pub fn frequency(&self) -> f32 {
        self.frequency
    }

    /// Returns the normalized note velocity.
    pub fn velocity(&self) -> f32 {
        self.velocity
    }
}

fn duration_step(duration: f32, sample_rate: f32) -> f32 {
    if !duration.is_finite() || duration <= 0.0 {
        1.0
    } else {
        (1.0 / (duration * sample_rate)).clamp(0.0000001, 1.0)
    }
}

fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loud_patch(algorithm: FmAlgorithm) -> FmPatch {
        let operators = [FmOperator {
            ratio: 1.0,
            level: 0.8,
            envelope: Adsr {
                attack: 0.0,
                decay: 0.0,
                sustain: 0.8,
                release: 0.02,
            },
            ..FmOperator::default()
        }; 4];
        FmPatch {
            operators,
            algorithm,
            master_level: 0.8,
            ..FmPatch::simple()
        }
    }

    #[test]
    fn adsr_moves_through_attack_decay_sustain_and_release() {
        let mut envelope = Envelope::new(Adsr {
            attack: 0.001,
            decay: 0.001,
            sustain: 0.6,
            release: 0.001,
        });
        for _ in 0..49 {
            envelope.next(48_000);
        }
        assert_eq!(envelope.stage, EnvelopeStage::Decay);
        assert_eq!(envelope.value, 1.0);
        for _ in 0..48 {
            envelope.next(48_000);
        }
        assert_eq!(envelope.stage, EnvelopeStage::Sustain);
        assert!(envelope.value <= 0.61);
        envelope.release();
        for _ in 0..60 {
            envelope.next(48_000);
        }
        assert_eq!(envelope.stage, EnvelopeStage::Idle);
        assert_eq!(envelope.value, 0.0);
    }

    #[test]
    fn identical_voices_render_identical_samples() {
        let mut first = FmVoice::new(loud_patch(FmAlgorithm::Cascade), 220.0, 0.8, 48_000);
        let mut second = first.clone();
        for _ in 0..1024 {
            assert_eq!(first.next_sample(), second.next_sample());
        }
    }

    #[test]
    fn routing_algorithms_produce_different_timbres() {
        let mut cascade = FmVoice::new(loud_patch(FmAlgorithm::Cascade), 220.0, 1.0, 48_000);
        let mut parallel = FmVoice::new(loud_patch(FmAlgorithm::Parallel), 220.0, 1.0, 48_000);
        let mut difference = 0.0;
        for _ in 0..256 {
            difference += (cascade.next_sample() - parallel.next_sample()).abs();
        }
        assert!(difference > 1.0);
    }

    #[test]
    fn velocity_scales_output_energy() {
        let mut loud = FmVoice::new(loud_patch(FmAlgorithm::Cascade), 220.0, 1.0, 48_000);
        let mut quiet = FmVoice::new(loud_patch(FmAlgorithm::Cascade), 220.0, 0.5, 48_000);
        let mut loud_energy = 0.0;
        let mut quiet_energy = 0.0;
        for _ in 0..256 {
            loud_energy += loud.next_sample().abs();
            quiet_energy += quiet.next_sample().abs();
        }
        assert!(quiet_energy < loud_energy);
        assert!(quiet_energy > 0.0);
    }

    #[test]
    fn non_finite_parameters_never_escape_the_output() {
        let mut patch = loud_patch(FmAlgorithm::Matrix);
        patch.operators[0].ratio = f32::NAN;
        patch.operators[0].level = f32::INFINITY;
        patch.operators[0].feedback = f32::NAN;
        patch.modulation[0][3] = f32::NAN;
        patch.carriers = [1.0, f32::NAN, 0.0, 0.0];
        patch.master_level = f32::INFINITY;
        let mut voice = FmVoice::new(patch, f32::NAN, f32::NAN, 48_000);
        for _ in 0..512 {
            let sample = voice.next_sample();
            assert!(sample.is_finite());
            assert!(sample.abs() <= 1.0);
        }
    }

    #[test]
    fn note_off_releases_the_voice_to_idle() {
        let mut voice = FmVoice::new(loud_patch(FmAlgorithm::Split), 220.0, 1.0, 48_000);
        voice.next_sample();
        voice.note_off();
        for _ in 0..2048 {
            voice.next_sample();
        }
        assert!(!voice.is_active());
        assert_eq!(voice.next_sample(), 0.0);
    }
}
