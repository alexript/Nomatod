//! Four-operator FM patches, envelopes, and sample-by-sample voices.

use std::error::Error;
use std::f32::consts::TAU;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::EffectSends;

/// Attack, decay, sustain, and release envelope parameters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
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

    /// Starts release with an overridden release duration in seconds.
    pub fn release_in(&mut self, seconds: f32) {
        if self.stage != EnvelopeStage::Idle {
            self.settings.release = seconds;
            self.release();
        }
    }

    /// Reports whether the envelope is in release or already idle.
    pub fn is_releasing(&self) -> bool {
        matches!(self.stage, EnvelopeStage::Release | EnvelopeStage::Idle)
    }
}

/// Configuration of one oscillator in a four-operator FM patch.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FmOperator {
    /// Frequency multiplier relative to the played note.
    pub ratio: f32,
    /// Additional tuning offset in cents.
    #[serde(default)]
    pub detune_cents: f32,
    /// Normalized oscillator output level.
    pub level: f32,
    /// Self-modulation amount from the previous sample.
    #[serde(default)]
    pub feedback: f32,
    /// Share of deterministic white noise mixed into this operator's output (`0..=1`).
    #[serde(default)]
    pub noise_level: f32,
    /// Oscillator amplitude envelope.
    #[serde(default)]
    pub envelope: Adsr,
}

impl Default for FmOperator {
    fn default() -> Self {
        Self {
            ratio: 1.0,
            detune_cents: 0.0,
            level: 0.0,
            feedback: 0.0,
            noise_level: 0.0,
            envelope: Adsr::default(),
        }
    }
}

/// Built-in modulation routing or a caller-defined matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FmAlgorithm {
    Cascade,
    Parallel,
    Split,
    Matrix,
}

/// Low-frequency oscillator for delayed vibrato and tremolo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LfoSettings {
    /// Modulation frequency in Hz.
    pub rate_hz: f32,
    /// Peak pitch modulation depth in cents.
    pub vibrato_cents: f32,
    /// Peak amplitude modulation depth (`0..=1`).
    pub tremolo_depth: f32,
    /// Silence-free onset delay before modulation fades in, in seconds.
    pub delay_seconds: f32,
}

impl Default for LfoSettings {
    fn default() -> Self {
        Self {
            rate_hz: 0.0,
            vibrato_cents: 0.0,
            tremolo_depth: 0.0,
            delay_seconds: 0.0,
        }
    }
}

/// Pitch offset in cents at note-on that decays linearly to zero, for drops and glissando.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PitchEnvelope {
    /// Initial pitch offset relative to the base note in cents (positive raises pitch).
    pub start_cents: f32,
    /// Time in seconds over which the offset returns to zero.
    pub decay_seconds: f32,
}

impl Default for PitchEnvelope {
    fn default() -> Self {
        Self {
            start_cents: 0.0,
            decay_seconds: 0.0,
        }
    }
}

/// Complete four-operator FM instrument definition.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
    /// Stereo pan position in `-1.0..=1.0` (left to right).
    #[serde(default)]
    pub pan: f32,
    /// Per-voice send levels to delay, reverb, and distortion buses.
    #[serde(default)]
    pub sends: EffectSends,
    /// Delayed vibrato and tremolo modulation.
    #[serde(default)]
    pub lfo: LfoSettings,
    /// Note-on pitch envelope for percussion sweeps and glissando.
    #[serde(default)]
    pub pitch_envelope: PitchEnvelope,
    /// Velocity response exponent: `0` ignores velocity, `1` is linear, `2` is quadratic.
    #[serde(default = "default_velocity_sensitivity")]
    pub velocity_sensitivity: f32,
}

/// Patch validation diagnostic with a stable field path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FmPatchError {
    /// JSON-like path to the invalid patch field.
    pub path: String,
    /// Human-readable rule violation.
    pub message: String,
}

impl FmPatchError {
    fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for FmPatchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path, self.message)
    }
}

impl Error for FmPatchError {}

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
            pan: 0.0,
            sends: EffectSends::default(),
            lfo: LfoSettings::default(),
            pitch_envelope: PitchEnvelope::default(),
            velocity_sensitivity: default_velocity_sensitivity(),
        }
    }

    /// Validates parameter ranges and finiteness without mutating the patch.
    pub fn validate(&self) -> Result<(), Vec<FmPatchError>> {
        let mut errors = Vec::new();
        check_range(&mut errors, "master_level", self.master_level, 0.0, 1.0);
        check_range(
            &mut errors,
            "velocity_sensitivity",
            self.velocity_sensitivity,
            0.0,
            8.0,
        );
        check_range(&mut errors, "pan", self.pan, -1.0, 1.0);
        check_range(&mut errors, "sends.delay", self.sends.delay, 0.0, 1.0);
        check_range(&mut errors, "sends.reverb", self.sends.reverb, 0.0, 1.0);
        check_range(
            &mut errors,
            "sends.distortion",
            self.sends.distortion,
            0.0,
            1.0,
        );
        check_range(&mut errors, "lfo.rate_hz", self.lfo.rate_hz, 0.0, 40.0);
        check_range(
            &mut errors,
            "lfo.vibrato_cents",
            self.lfo.vibrato_cents,
            0.0,
            1200.0,
        );
        check_range(
            &mut errors,
            "lfo.tremolo_depth",
            self.lfo.tremolo_depth,
            0.0,
            1.0,
        );
        check_range(
            &mut errors,
            "lfo.delay_seconds",
            self.lfo.delay_seconds,
            0.0,
            30.0,
        );
        check_range(
            &mut errors,
            "pitch_envelope.start_cents",
            self.pitch_envelope.start_cents,
            -4800.0,
            4800.0,
        );
        check_range(
            &mut errors,
            "pitch_envelope.decay_seconds",
            self.pitch_envelope.decay_seconds,
            0.0,
            30.0,
        );
        if self.pitch_envelope.start_cents.is_finite()
            && self.pitch_envelope.start_cents != 0.0
            && (!self.pitch_envelope.decay_seconds.is_finite()
                || self.pitch_envelope.decay_seconds <= 0.0)
        {
            errors.push(FmPatchError::new(
                "pitch_envelope.decay_seconds",
                "must be positive when start_cents is non-zero",
            ));
        }
        for (index, operator) in self.operators.iter().enumerate() {
            let prefix = format!("operators[{index}]");
            check_range(
                &mut errors,
                &format!("{prefix}.ratio"),
                operator.ratio,
                0.01,
                32.0,
            );
            check_range(
                &mut errors,
                &format!("{prefix}.detune_cents"),
                operator.detune_cents,
                -1200.0,
                1200.0,
            );
            check_range(
                &mut errors,
                &format!("{prefix}.level"),
                operator.level,
                0.0,
                1.0,
            );
            check_range(
                &mut errors,
                &format!("{prefix}.feedback"),
                operator.feedback,
                -4.0,
                4.0,
            );
            check_range(
                &mut errors,
                &format!("{prefix}.noise_level"),
                operator.noise_level,
                0.0,
                1.0,
            );
            check_range(
                &mut errors,
                &format!("{prefix}.envelope.attack"),
                operator.envelope.attack,
                0.0,
                30.0,
            );
            check_range(
                &mut errors,
                &format!("{prefix}.envelope.decay"),
                operator.envelope.decay,
                0.0,
                30.0,
            );
            check_range(
                &mut errors,
                &format!("{prefix}.envelope.sustain"),
                operator.envelope.sustain,
                0.0,
                1.0,
            );
            check_range(
                &mut errors,
                &format!("{prefix}.envelope.release"),
                operator.envelope.release,
                0.0,
                30.0,
            );
        }
        for (destination, row) in self.modulation.iter().enumerate() {
            for (source, amount) in row.iter().enumerate() {
                check_range(
                    &mut errors,
                    &format!("modulation[{destination}][{source}]"),
                    *amount,
                    -8.0,
                    8.0,
                );
            }
        }
        let mut carrier_magnitude = 0.0;
        for (index, carrier) in self.carriers.iter().enumerate() {
            check_range(
                &mut errors,
                &format!("carriers[{index}]"),
                *carrier,
                -2.0,
                2.0,
            );
            if carrier.is_finite() {
                carrier_magnitude += carrier.abs();
            }
        }
        if carrier_magnitude <= 0.0 {
            errors.push(FmPatchError::new(
                "carriers",
                "at least one carrier weight must be non-zero",
            ));
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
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
    noise_state: u32,
    envelope: Envelope,
}

impl OperatorState {
    fn next_noise(&mut self) -> f32 {
        let mut value = self.noise_state;
        value ^= value << 13;
        value ^= value >> 17;
        value ^= value << 5;
        self.noise_state = value.max(1);
        (value >> 8) as f32 / 16_777_215.0 * 2.0 - 1.0
    }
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
    velocity_gain: f32,
    pan: f32,
    left_gain: f32,
    right_gain: f32,
    sends: EffectSends,
    lfo: LfoSettings,
    lfo_phase: f32,
    pitch_envelope: PitchEnvelope,
    elapsed_samples: u64,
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
        let lfo = LfoSettings {
            rate_hz: finite_or(patch.lfo.rate_hz, 0.0).clamp(0.0, 100.0),
            vibrato_cents: finite_or(patch.lfo.vibrato_cents, 0.0).clamp(0.0, 2400.0),
            tremolo_depth: unit(patch.lfo.tremolo_depth),
            delay_seconds: finite_or(patch.lfo.delay_seconds, 0.0).clamp(0.0, 60.0),
        };
        let pitch_envelope = PitchEnvelope {
            start_cents: finite_or(patch.pitch_envelope.start_cents, 0.0).clamp(-9600.0, 9600.0),
            decay_seconds: finite_or(patch.pitch_envelope.decay_seconds, 0.0).clamp(0.0, 60.0),
        };
        let pan = finite_or(patch.pan, 0.0).clamp(-1.0, 1.0);
        let (left_gain, right_gain) = pan_gains(pan);
        let velocity = unit(velocity);
        let sensitivity = finite_or(patch.velocity_sensitivity, 2.0).clamp(0.0, 16.0);
        let velocity_gain = if sensitivity == 2.0 {
            velocity * velocity
        } else {
            velocity.powf(sensitivity)
        };
        Self {
            operators: patch.operators.map(|operator| OperatorState {
                phase: 0.0,
                previous: 0.0,
                noise_state: 0x9e37_79b9_u32
                    .wrapping_mul((operator.ratio.to_bits() | 1) ^ 0x85eb_ca6b),
                envelope: Envelope::new(operator.envelope),
            }),
            patch,
            frequency,
            velocity,
            sample_rate,
            modulation,
            carriers,
            carrier_sum,
            phase_increments,
            master_level: unit(patch.master_level),
            velocity_gain,
            pan,
            left_gain,
            right_gain,
            sends: EffectSends {
                delay: unit(patch.sends.delay),
                reverb: unit(patch.sends.reverb),
                distortion: unit(patch.sends.distortion),
            },
            lfo,
            lfo_phase: 0.0,
            pitch_envelope,
            elapsed_samples: 0,
            active: true,
        }
    }

    /// Produces the next sample in `[-1.0, 1.0]`, or silence after the release ends.
    pub fn next_sample(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let elapsed = self.elapsed_samples as f32 / self.sample_rate as f32;
        self.elapsed_samples += 1;
        let lfo_envelope = if self.lfo.rate_hz <= 0.0 || elapsed < self.lfo.delay_seconds {
            0.0
        } else {
            ((elapsed - self.lfo.delay_seconds) / 0.02).clamp(0.0, 1.0)
        };
        let lfo_wave = if lfo_envelope > 0.0 {
            self.lfo_phase.sin()
        } else {
            0.0
        };
        self.lfo_phase += TAU * self.lfo.rate_hz / self.sample_rate as f32;
        if self.lfo_phase >= TAU {
            self.lfo_phase %= TAU;
        }
        let pitch_offset =
            self.pitch_offset_cents(elapsed) + self.lfo.vibrato_cents * lfo_envelope * lfo_wave;
        let pitch_ratio = if pitch_offset.abs() < 0.000_001 {
            1.0
        } else {
            2.0_f32.powf(pitch_offset.clamp(-9600.0, 9600.0) / 1200.0)
        };
        let tremolo =
            (1.0 - self.lfo.tremolo_depth * lfo_envelope * 0.5 * (1.0 + lfo_wave)).clamp(0.0, 1.0);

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
            let noise_level = unit(operator.noise_level);
            let oscillator = if noise_level > 0.0 {
                let noise = state.next_noise();
                phase.sin() * (1.0 - noise_level) + noise * noise_level
            } else {
                phase.sin()
            };
            outputs[index] = oscillator * unit(operator.level) * envelope;
            state.previous = outputs[index];
            state.phase += self.phase_increments[index] * pitch_ratio;
            if state.phase >= TAU {
                state.phase %= TAU;
            } else if state.phase < 0.0 {
                state.phase += TAU;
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
        let output = mixed * self.master_level * self.velocity_gain * tremolo;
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

    /// Starts a short release from the current level to avoid clicks when stealing.
    pub fn fade_out(&mut self, seconds: f32) {
        let seconds = finite_or(seconds, 0.005).max(0.000_5);
        for operator in &mut self.operators {
            operator.envelope.release_in(seconds);
        }
    }

    /// Reports whether release has started on every operator envelope.
    pub fn is_releasing(&self) -> bool {
        self.operators
            .iter()
            .all(|state| state.envelope.is_releasing())
    }

    /// Reports whether at least one operator envelope has not become idle.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Updates the stereo pan position in `-1.0..=1.0`.
    pub fn set_pan(&mut self, pan: f32) {
        self.pan = finite_or(pan, 0.0).clamp(-1.0, 1.0);
        (self.left_gain, self.right_gain) = pan_gains(self.pan);
    }

    /// Returns the current stereo pan position.
    pub fn pan(&self) -> f32 {
        self.pan
    }

    /// Returns equal-power `(left, right)` gains for this voice.
    pub fn pan_gains(&self) -> (f32, f32) {
        (self.left_gain, self.right_gain)
    }

    /// Returns the per-voice delay, reverb, and distortion send levels.
    pub fn sends(&self) -> EffectSends {
        self.sends
    }

    /// Returns the clamped base frequency in Hz.
    pub fn frequency(&self) -> f32 {
        self.frequency
    }

    /// Returns the normalized note velocity.
    pub fn velocity(&self) -> f32 {
        self.velocity
    }

    fn pitch_offset_cents(&self, elapsed: f32) -> f32 {
        if self.pitch_envelope.decay_seconds <= 0.0 || elapsed >= self.pitch_envelope.decay_seconds
        {
            0.0
        } else {
            self.pitch_envelope.start_cents * (1.0 - elapsed / self.pitch_envelope.decay_seconds)
        }
    }
}

fn default_velocity_sensitivity() -> f32 {
    2.0
}

fn pan_gains(pan: f32) -> (f32, f32) {
    let angle = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
    (angle.cos(), angle.sin())
}

fn check_range(errors: &mut Vec<FmPatchError>, path: &str, value: f32, min: f32, max: f32) {
    if !value.is_finite() || !(min..=max).contains(&value) {
        errors.push(FmPatchError::new(
            path,
            format!("expected finite value in {min}..={max}"),
        ));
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
        patch.pan = f32::NAN;
        patch.sends.delay = f32::INFINITY;
        patch.lfo.rate_hz = f32::NAN;
        patch.lfo.vibrato_cents = f32::INFINITY;
        patch.lfo.tremolo_depth = f32::NAN;
        patch.pitch_envelope.start_cents = f32::INFINITY;
        patch.pitch_envelope.decay_seconds = f32::NAN;
        patch.operators[0].noise_level = f32::NAN;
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

    #[test]
    fn patch_validation_reports_field_paths_and_defaults_deserialize() {
        let mut patch = FmPatch::simple();
        assert!(patch.validate().is_ok());
        patch.pan = 1.5;
        patch.lfo.rate_hz = -2.0;
        patch.lfo.tremolo_depth = f32::NAN;
        patch.pitch_envelope.start_cents = 200.0;
        patch.pitch_envelope.decay_seconds = 0.0;
        patch.operators[0].noise_level = 1.5;
        patch.operators[1].envelope.sustain = 2.0;
        patch.carriers = [0.0; 4];
        let errors = patch.validate().expect_err("invalid patch must fail");
        let paths: Vec<&str> = errors.iter().map(|error| error.path.as_str()).collect();
        for expected in [
            "pan",
            "lfo.rate_hz",
            "lfo.tremolo_depth",
            "pitch_envelope.decay_seconds",
            "operators[0].noise_level",
            "operators[1].envelope.sustain",
            "carriers",
        ] {
            assert!(paths.contains(&expected), "missing {expected} in {paths:?}");
        }

        let mut value = serde_json::to_value(FmPatch::simple()).unwrap();
        let object = value.as_object_mut().unwrap();
        for key in [
            "pan",
            "sends",
            "lfo",
            "pitch_envelope",
            "velocity_sensitivity",
        ] {
            object.remove(key);
        }
        for operator in object["operators"].as_array_mut().unwrap() {
            operator.as_object_mut().unwrap().remove("noise_level");
        }
        let restored: FmPatch = serde_json::from_value(value).unwrap();
        assert_eq!(restored, FmPatch::simple());

        let mut with_unknown = serde_json::to_value(FmPatch::simple()).unwrap();
        with_unknown
            .as_object_mut()
            .unwrap()
            .insert("unknown".to_owned(), serde_json::json!(1));
        assert!(serde_json::from_value::<FmPatch>(with_unknown).is_err());
    }

    #[test]
    fn patch_json_roundtrip_preserves_expressive_parameters() {
        let mut patch = FmPatch::electric_piano();
        patch.pan = -0.35;
        patch.sends.distortion = 0.4;
        patch.lfo = LfoSettings {
            rate_hz: 6.25,
            vibrato_cents: 32.0,
            tremolo_depth: 0.3,
            delay_seconds: 0.12,
        };
        patch.pitch_envelope = PitchEnvelope {
            start_cents: -150.0,
            decay_seconds: 0.18,
        };
        patch.operators[1].noise_level = 0.2;
        let json = serde_json::to_string_pretty(&patch).unwrap();
        let restored: FmPatch = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, patch);
        assert!(restored.validate().is_ok());
    }

    #[test]
    fn lfo_respects_delay_and_modulates_vibrato_and_tremolo() {
        let mut sustained = FmPatch::simple();
        sustained.operators[0].envelope = Adsr {
            attack: 0.0,
            decay: 0.0,
            sustain: 1.0,
            release: 0.05,
        };
        sustained.operators[0].level = 0.7;
        let mut modulated_patch = sustained;
        modulated_patch.lfo = LfoSettings {
            rate_hz: 5.0,
            vibrato_cents: 120.0,
            tremolo_depth: 0.0,
            delay_seconds: 0.05,
        };
        let mut plain = FmVoice::new(sustained, 220.0, 1.0, 48_000);
        let mut modulated = FmVoice::new(modulated_patch, 220.0, 1.0, 48_000);
        let mut early_difference = 0.0;
        for _ in 0..2_400 {
            early_difference += (plain.next_sample() - modulated.next_sample()).abs();
        }
        assert_eq!(early_difference, 0.0);
        let mut late_difference = 0.0;
        for _ in 0..2_400 {
            late_difference += (plain.next_sample() - modulated.next_sample()).abs();
        }
        assert!(late_difference > 1.0, "late difference {late_difference}");

        let mut tremolo_patch = sustained;
        tremolo_patch.lfo = LfoSettings {
            rate_hz: 4.0,
            tremolo_depth: 0.9,
            ..LfoSettings::default()
        };
        let mut tremolo = FmVoice::new(tremolo_patch, 220.0, 1.0, 48_000);
        let mut window_rms = Vec::new();
        for _ in 0..8 {
            let mut energy = 0.0;
            for _ in 0..3_000 {
                let sample = tremolo.next_sample();
                assert!(sample.is_finite());
                energy += sample * sample;
            }
            window_rms.push((energy / 3_000.0).sqrt());
        }
        let max_rms = window_rms.iter().copied().fold(0.0_f32, f32::max);
        let min_rms = window_rms.iter().copied().fold(f32::INFINITY, f32::min);
        assert!(max_rms > min_rms * 1.8, "{max_rms} vs {min_rms}");
    }

    #[test]
    fn pitch_envelope_produces_initial_octave_drop() {
        let mut patch = FmPatch::simple();
        patch.operators[0].envelope = Adsr {
            attack: 0.0,
            decay: 0.0,
            sustain: 1.0,
            release: 0.05,
        };
        patch.pitch_envelope = PitchEnvelope {
            start_cents: 1200.0,
            decay_seconds: 0.08,
        };
        let mut voice = FmVoice::new(patch, 220.0, 1.0, 48_000);
        let crossings = |voice: &mut FmVoice, samples: usize| {
            let mut previous = voice.next_sample();
            let mut count = 0;
            for _ in 1..samples {
                let current = voice.next_sample();
                if (previous < 0.0 && current >= 0.0) || (previous > 0.0 && current <= 0.0) {
                    count += 1;
                }
                previous = current;
            }
            count
        };
        let initial = crossings(&mut voice, 480);
        for _ in 0..3_360 {
            voice.next_sample();
        }
        let late = crossings(&mut voice, 480);
        assert!(initial >= 8, "initial crossings {initial}");
        assert!(late <= 5, "late crossings {late}");
    }

    #[test]
    fn noise_operators_are_deterministic_and_finite() {
        let mut first = FmVoice::new(FmPatch::snare(), 180.0, 1.0, 48_000);
        let mut second = first.clone();
        let mut energy = 0.0;
        for _ in 0..4_096 {
            let a = first.next_sample();
            let b = second.next_sample();
            assert_eq!(a, b);
            assert!(a.is_finite() && a.abs() <= 1.0);
            energy += a * a;
        }
        assert!(energy > 1.0);
    }
}
