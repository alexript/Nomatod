//! Bounded-polyphony FM synthesizer and built-in instrument presets.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::telemetry::{EngineTelemetry, SignalSource, VoiceSlotSnapshot, VoiceSnapshot};

use super::{
    Adsr, EffectSends, FmAlgorithm, FmOperator, FmPatch, FmVoice, LfoSettings, PitchEnvelope,
    VoiceKind,
};

const STEAL_FADE_SECONDS: f32 = 0.008;

/// Built-in FM instrument family used by musical tracks and sound effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FmPreset {
    Bass,
    Bell,
    Lead,
    PunchBass,
    SynthBass,
    Brass,
    Reed,
    ElectricPiano,
    Pad,
    Pluck,
    Kick,
    Hat,
    Snare,
    Tom,
}

impl FmPreset {
    /// All built-in presets in stable order.
    pub const ALL: [Self; 14] = [
        Self::Bass,
        Self::Bell,
        Self::Lead,
        Self::PunchBass,
        Self::SynthBass,
        Self::Brass,
        Self::Reed,
        Self::ElectricPiano,
        Self::Pad,
        Self::Pluck,
        Self::Kick,
        Self::Hat,
        Self::Snare,
        Self::Tom,
    ];

    /// Returns a fresh patch value for this preset.
    pub fn patch(self) -> FmPatch {
        match self {
            Self::Bass => FmPatch::bass(),
            Self::Bell => FmPatch::bell(),
            Self::Lead => FmPatch::lead(),
            Self::PunchBass => FmPatch::punch_bass(),
            Self::SynthBass => FmPatch::synth_bass(),
            Self::Brass => FmPatch::brass(),
            Self::Reed => FmPatch::reed(),
            Self::ElectricPiano => FmPatch::electric_piano(),
            Self::Pad => FmPatch::pad(),
            Self::Pluck => FmPatch::pluck(),
            Self::Kick => FmPatch::kick(),
            Self::Hat => FmPatch::hat(),
            Self::Snare => FmPatch::snare(),
            Self::Tom => FmPatch::tom(),
        }
    }
}

/// Handle used to stop or inspect a playing FM note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FmNoteId(pub u16);

#[derive(Debug, Clone)]
struct FmSlot {
    id: FmNoteId,
    role: VoiceKind,
    voice: Option<FmVoice>,
    fading: Option<FmVoice>,
    age: u64,
}

/// Stereo dry and per-effect send buses for [`FmSynth::mix_stereo`].
///
/// All five slices must have the same length; samples are added into them.
#[derive(Debug)]
pub struct FmStereoMix<'a> {
    pub left: &'a mut [f32],
    pub right: &'a mut [f32],
    pub delay: &'a mut [f32],
    pub reverb: &'a mut [f32],
    pub distortion: &'a mut [f32],
}

/// FM synthesizer with preallocated voice slots, smooth stealing, and SFX protection.
#[derive(Debug, Clone)]
pub struct FmSynth {
    slots: Vec<FmSlot>,
    sample_rate: u32,
    polyphony_limit: usize,
    next_id: u16,
    age: u64,
    stealing_count: u64,
    mixing_gain: f32,
    telemetry: Option<Arc<EngineTelemetry>>,
    telemetry_kind: VoiceKind,
}

impl FmSynth {
    /// Allocates at least one voice slot and sets the output sample rate in Hz.
    pub fn new(max_voices: usize, sample_rate: u32) -> Self {
        let count = max_voices.max(1);
        Self {
            slots: (0..count)
                .map(|_| FmSlot {
                    id: FmNoteId(0),
                    role: VoiceKind::Music,
                    voice: None,
                    fading: None,
                    age: 0,
                })
                .collect(),
            sample_rate: sample_rate.max(1),
            polyphony_limit: count,
            next_id: 0,
            age: 0,
            stealing_count: 0,
            mixing_gain: 0.0,
            telemetry: None,
            telemetry_kind: VoiceKind::Music,
        }
    }

    /// Starts a musical note with an automatically assigned handle.
    pub fn note_on(&mut self, patch: FmPatch, frequency: f32, velocity: f32) -> FmNoteId {
        self.note_on_role(patch, frequency, velocity, VoiceKind::Music)
    }

    /// Starts a note with a role; music notes never steal slots occupied by SFX.
    ///
    /// Returns the assigned handle. If all slots allowed by the polyphony limit are
    /// protected SFX and a music note cannot be placed, the note is dropped.
    pub fn note_on_role(
        &mut self,
        patch: FmPatch,
        frequency: f32,
        velocity: f32,
        role: VoiceKind,
    ) -> FmNoteId {
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let id = FmNoteId(self.next_id);
        self.note_on_with_role(id, role, patch, frequency, velocity);
        id
    }

    /// Starts a note with a caller-provided handle, smoothly stealing if full.
    pub fn note_on_with_id(&mut self, id: FmNoteId, patch: FmPatch, frequency: f32, velocity: f32) {
        self.note_on_with_role(id, VoiceKind::Music, patch, frequency, velocity);
    }

    /// Starts a note with a caller-provided handle and voice role.
    pub fn note_on_with_role(
        &mut self,
        id: FmNoteId,
        role: VoiceKind,
        patch: FmPatch,
        frequency: f32,
        velocity: f32,
    ) {
        let limit = self.polyphony_limit.min(self.slots.len()).max(1);
        self.next_id = self.next_id.max(id.0);
        self.age += 1;
        let age = self.age;
        if let Some(index) = self.slots[..limit]
            .iter()
            .position(|slot| slot.voice.as_ref().is_none_or(|voice| !voice.is_active()))
        {
            self.slots[index] = FmSlot {
                id,
                role,
                voice: Some(FmVoice::new(patch, frequency, velocity, self.sample_rate)),
                fading: None,
                age,
            };
            return;
        }
        let victim = self.slots[..limit]
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                let voice = slot.voice.as_ref()?;
                if !voice.is_active() {
                    return None;
                }
                let category = match (role, slot.role) {
                    (VoiceKind::Sfx, VoiceKind::Music) => 0,
                    (VoiceKind::Music, VoiceKind::Music) => 0,
                    (VoiceKind::Sfx, VoiceKind::Sfx) => 1,
                    (VoiceKind::Music, VoiceKind::Sfx) => return None,
                };
                let releasing = u8::from(!voice.is_releasing());
                Some(((category, releasing, slot.age), index))
            })
            .min_by_key(|(key, _)| *key)
            .map(|(_, index)| index);
        if let Some(index) = victim {
            if let Some(mut old) = self.slots[index].voice.take() {
                self.stealing_count += 1;
                old.fade_out(STEAL_FADE_SECONDS);
                self.slots[index].fading = Some(old);
            }
            self.slots[index].id = id;
            self.slots[index].role = role;
            self.slots[index].age = age;
            self.slots[index].voice =
                Some(FmVoice::new(patch, frequency, velocity, self.sample_rate));
        }
    }

    /// Sets the maximum number of simultaneously allocated voices (`1..=max_voices`).
    pub fn set_polyphony_limit(&mut self, limit: usize) {
        self.polyphony_limit = limit.clamp(1, self.slots.len());
    }

    /// Returns the configured polyphony limit.
    pub fn polyphony_limit(&self) -> usize {
        self.polyphony_limit
    }

    /// Total number of voice steals performed since construction.
    pub fn voice_stealing_count(&self) -> u64 {
        self.stealing_count
    }

    /// Sample-free snapshot of voice pool state, limit, and stealing count.
    pub fn voice_snapshot(&self) -> VoiceSnapshot {
        let active_voices = self.active_voices() as u32;
        let slot_count = self.slots.len().min(super::MAX_SNAPSHOT_VOICES);
        let mut snapshot = VoiceSnapshot {
            kind: self.telemetry_kind,
            active_voices,
            polyphony_limit: self.polyphony_limit as u32,
            voice_stealing_count: self.stealing_count,
            slot_count: slot_count as u8,
            ..VoiceSnapshot::default()
        };
        for (index, slot) in self.slots.iter().take(slot_count).enumerate() {
            let voice = slot.voice.as_ref();
            snapshot.slots[index] = VoiceSlotSnapshot {
                kind: slot.role,
                active: voice.is_some_and(|voice| voice.is_active()),
                releasing: voice.is_some_and(|voice| voice.is_releasing()),
                age: slot.age.min(u64::from(u32::MAX)) as u32,
                priority: if slot.role == VoiceKind::Sfx { 1 } else { 0 },
            };
        }
        snapshot
    }

    /// Attaches a shared telemetry collector; publishes under `kind` voice group.
    pub fn set_telemetry(&mut self, kind: VoiceKind, telemetry: Option<Arc<EngineTelemetry>>) {
        self.telemetry_kind = kind;
        self.telemetry = telemetry;
    }

    pub fn telemetry(&self) -> Option<&Arc<EngineTelemetry>> {
        self.telemetry.as_ref()
    }

    fn emit_mono_telemetry(&self, samples: &[f32]) {
        if let Some(tel) = self.telemetry.as_deref().filter(|tel| tel.is_enabled()) {
            let source = if self.telemetry_kind == VoiceKind::Sfx {
                SignalSource::FmSfxGroup
            } else {
                SignalSource::FmMusicGroup
            };
            tel.taps.producer(source).push_pcm(samples);
            self.publish_voice_snapshot(tel);
        }
    }

    fn emit_stereo_telemetry(&self, left: &[f32], right: &[f32]) {
        if let Some(tel) = self.telemetry.as_deref().filter(|tel| tel.is_enabled()) {
            let source = if self.telemetry_kind == VoiceKind::Sfx {
                SignalSource::FmSfxGroup
            } else {
                SignalSource::FmMusicGroup
            };
            tel.taps.producer(source).push_stereo_block(left, right);
            self.publish_voice_snapshot(tel);
        }
    }

    fn emit_interleaved_telemetry(&self, samples: &[f32], channels: usize) {
        if let Some(tel) = self.telemetry.as_deref().filter(|tel| tel.is_enabled()) {
            let source = if self.telemetry_kind == VoiceKind::Sfx {
                SignalSource::FmSfxGroup
            } else {
                SignalSource::FmMusicGroup
            };
            let producer = tel.taps.producer(source);
            if channels <= 2 {
                producer.push_pcm(samples);
            } else {
                for frame in samples.chunks_exact(channels) {
                    producer.push_sample(frame[0]);
                    producer.push_sample(frame[1]);
                }
            }
            self.publish_voice_snapshot(tel);
        }
    }

    fn publish_voice_snapshot(&self, tel: &EngineTelemetry) {
        let snapshot = self.voice_snapshot();
        if self.telemetry_kind == VoiceKind::Sfx {
            tel.sfx_voices.publish(&snapshot);
        } else {
            tel.music_voices.publish(&snapshot);
        }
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

    /// Overrides stereo pan for a playing note in `-1.0..=1.0`.
    pub fn set_note_pan(&mut self, id: FmNoteId, pan: f32) -> bool {
        if let Some(voice) = self
            .slots
            .iter_mut()
            .filter(|slot| slot.id == id)
            .find_map(|slot| slot.voice.as_mut().filter(|voice| voice.is_active()))
        {
            voice.set_pan(pan);
            true
        } else {
            false
        }
    }

    fn target_mixing_scale(&self) -> f32 {
        let active = self
            .slots
            .iter()
            .map(|slot| {
                slot.voice
                    .iter()
                    .chain(slot.fading.iter())
                    .filter(|voice| voice.is_active())
                    .count()
            })
            .sum::<usize>()
            .max(1);
        let active = active as f32;
        if active <= 4.0 {
            1.0 / active.sqrt()
        } else {
            1.0 / active
        }
    }

    fn next_mixing_gain(&mut self, target: f32, step: f32) -> f32 {
        let gain = self.mixing_gain;
        self.mixing_gain += (target - gain).clamp(-step, step);
        gain
    }

    /// Replaces `output` with synthesized mono samples.
    pub fn render(&mut self, output: &mut [f32]) {
        output.fill(0.0);
        self.mix_into(output);
    }

    /// Mixes synthesized mono samples into `output`, clamping to `[-1, 1]`.
    pub fn mix_into(&mut self, output: &mut [f32]) {
        let target_scale = self.target_mixing_scale();
        let gain_step = 1.0 / (self.sample_rate as f32 * 0.01).max(1.0);
        for sample in output.iter_mut() {
            let scale = self.next_mixing_gain(target_scale, gain_step);
            for slot in &mut self.slots {
                for voice in slot.voice.iter_mut().chain(slot.fading.iter_mut()) {
                    *sample += voice.next_sample() * scale;
                }
            }
            *sample = sanitize(*sample);
        }
        self.prune_inactive();
        self.emit_mono_telemetry(output);
    }

    /// Mixes FM voices into interleaved output, advancing each voice once per frame.
    pub fn mix_into_interleaved(&mut self, output: &mut [f32], channels: usize) {
        let channels = channels.max(1);
        let frames = output.len() / channels;
        let target_scale = self.target_mixing_scale();
        let gain_step = 1.0 / (self.sample_rate as f32 * 0.01).max(1.0);
        for frame in 0..frames {
            let offset = frame * channels;
            let scale = self.next_mixing_gain(target_scale, gain_step);
            for slot in &mut self.slots {
                for voice in slot.voice.iter_mut().chain(slot.fading.iter_mut()) {
                    let sample = voice.next_sample() * scale;
                    if channels == 1 {
                        output[offset] += sample;
                    } else {
                        let (left_gain, right_gain) = voice.pan_gains();
                        output[offset] += sample * left_gain;
                        output[offset + 1] += sample * right_gain;
                    }
                }
            }
            for channel in 0..channels {
                let sample = &mut output[offset + channel];
                *sample = sanitize(*sample);
            }
        }
        self.prune_inactive();
        self.emit_interleaved_telemetry(output, channels);
    }

    /// Replaces `left` and `right` with stereo samples using equal-power panning.
    pub fn render_stereo(&mut self, left: &mut [f32], right: &mut [f32]) {
        left.fill(0.0);
        right.fill(0.0);
        if left.len() != right.len() {
            return;
        }
        let target_scale = self.target_mixing_scale();
        let gain_step = 1.0 / (self.sample_rate as f32 * 0.01).max(1.0);
        for (left_sample, right_sample) in left.iter_mut().zip(right.iter_mut()) {
            let scale = self.next_mixing_gain(target_scale, gain_step);
            for slot in &mut self.slots {
                for voice in slot.voice.iter_mut().chain(slot.fading.iter_mut()) {
                    let sample = voice.next_sample();
                    let (left_gain, right_gain) = voice.pan_gains();
                    *left_sample += sample * left_gain * scale;
                    *right_sample += sample * right_gain * scale;
                }
            }
            *left_sample = sanitize(*left_sample);
            *right_sample = sanitize(*right_sample);
        }
        self.prune_inactive();
        self.emit_stereo_telemetry(left, right);
    }

    /// Adds stereo dry output and per-voice delay/reverb/distortion send buses.
    pub fn mix_stereo(&mut self, buffers: &mut FmStereoMix<'_>) {
        let length = buffers.left.len();
        if buffers.right.len() != length
            || buffers.delay.len() != length
            || buffers.reverb.len() != length
            || buffers.distortion.len() != length
        {
            buffers.left.fill(0.0);
            buffers.right.fill(0.0);
            buffers.delay.fill(0.0);
            buffers.reverb.fill(0.0);
            buffers.distortion.fill(0.0);
            return;
        }
        let FmStereoMix {
            left,
            right,
            delay,
            reverb,
            distortion,
        } = buffers;
        let target_scale = self.target_mixing_scale();
        let gain_step = 1.0 / (self.sample_rate as f32 * 0.01).max(1.0);
        for index in 0..length {
            let scale = self.next_mixing_gain(target_scale, gain_step);
            for slot in &mut self.slots {
                for voice in slot.voice.iter_mut().chain(slot.fading.iter_mut()) {
                    let sample = voice.next_sample() * scale;
                    let (left_gain, right_gain) = voice.pan_gains();
                    let sends: EffectSends = voice.sends();
                    left[index] += sample * left_gain;
                    right[index] += sample * right_gain;
                    delay[index] += sample * sends.delay;
                    reverb[index] += sample * sends.reverb;
                    distortion[index] += sample * sends.distortion;
                }
            }
            left[index] = sanitize(left[index]);
            right[index] = sanitize(right[index]);
            delay[index] = sanitize(delay[index]);
            reverb[index] = sanitize(reverb[index]);
            distortion[index] = sanitize(distortion[index]);
        }
        self.prune_inactive();
        self.emit_stereo_telemetry(buffers.left, buffers.right);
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

    fn prune_inactive(&mut self) {
        for slot in &mut self.slots {
            if slot.voice.as_ref().is_some_and(|voice| !voice.is_active()) {
                slot.voice = None;
            }
            if slot.fading.as_ref().is_some_and(|voice| !voice.is_active()) {
                slot.fading = None;
            }
        }
    }
}

fn sanitize(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-1.0, 1.0)
    } else {
        0.0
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
            master_level: 1.0,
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
            ..Self::simple()
        }
    }

    /// Punchy bass with a fast pitch snap and snappy modulator decay.
    pub fn punch_bass() -> Self {
        let mut modulation = [[0.0; 4]; 4];
        modulation[0][1] = 1.4;
        modulation[0][2] = 0.9;
        Self {
            operators: [
                operator(1.0, 1.0, 0.001, 0.18, 0.45, 0.06),
                FmOperator {
                    feedback: 0.25,
                    ..operator(1.0, 0.85, 0.001, 0.09, 0.15, 0.04)
                },
                operator(2.0, 0.35, 0.001, 0.05, 0.0, 0.03),
                FmOperator::default(),
            ],
            algorithm: FmAlgorithm::Matrix,
            modulation,
            carriers: [1.0, 0.0, 0.0, 0.0],
            master_level: 0.85,
            pitch_envelope: PitchEnvelope {
                start_cents: 300.0,
                decay_seconds: 0.02,
            },
            ..Self::simple()
        }
    }

    /// Sub-heavy synth bass with sustained FM grit.
    pub fn synth_bass() -> Self {
        let mut modulation = [[0.0; 4]; 4];
        modulation[0][1] = 1.8;
        modulation[0][3] = 0.6;
        Self {
            operators: [
                operator(1.0, 0.8, 0.004, 0.2, 0.75, 0.1),
                FmOperator {
                    feedback: 0.4,
                    ..operator(1.0, 0.9, 0.003, 0.25, 0.6, 0.1)
                },
                operator(0.5, 0.55, 0.005, 0.2, 0.8, 0.12),
                operator(3.0, 0.25, 0.002, 0.07, 0.1, 0.05),
            ],
            algorithm: FmAlgorithm::Matrix,
            modulation,
            carriers: [1.0, 0.0, 0.8, 0.0],
            master_level: 1.0,
            lfo: LfoSettings {
                rate_hz: 4.5,
                tremolo_depth: 0.08,
                ..LfoSettings::default()
            },
            ..Self::simple()
        }
    }

    /// Brass-like lead with a bright swelling attack and delayed vibrato.
    pub fn brass() -> Self {
        let mut modulation = [[0.0; 4]; 4];
        modulation[0][1] = 1.5;
        modulation[1][2] = 0.5;
        Self {
            operators: [
                operator(1.0, 0.85, 0.03, 0.14, 0.7, 0.14),
                FmOperator {
                    feedback: 0.15,
                    ..operator(1.0, 0.7, 0.025, 0.15, 0.5, 0.12)
                },
                operator(2.0, 0.4, 0.04, 0.12, 0.4, 0.1),
                FmOperator::default(),
            ],
            algorithm: FmAlgorithm::Matrix,
            modulation,
            carriers: [0.85, 0.0, 0.15, 0.0],
            master_level: 0.7,
            lfo: LfoSettings {
                rate_hz: 5.0,
                vibrato_cents: 20.0,
                delay_seconds: 0.15,
                ..LfoSettings::default()
            },
            sends: EffectSends {
                reverb: 0.22,
                delay: 0.08,
                ..EffectSends::default()
            },
            ..Self::simple()
        }
    }

    /// Hollow reed solo voice with odd-harmonic modulation and vibrato.
    pub fn reed() -> Self {
        let mut modulation = [[0.0; 4]; 4];
        modulation[0][1] = 1.1;
        modulation[0][2] = 0.8;
        Self {
            operators: [
                operator(1.0, 0.8, 0.012, 0.08, 0.8, 0.12),
                operator(3.0, 0.55, 0.01, 0.1, 0.6, 0.1),
                FmOperator {
                    feedback: 0.1,
                    ..operator(1.0, 0.25, 0.01, 0.1, 0.5, 0.1)
                },
                FmOperator::default(),
            ],
            algorithm: FmAlgorithm::Matrix,
            modulation,
            carriers: [1.0, 0.0, 0.0, 0.0],
            master_level: 0.62,
            lfo: LfoSettings {
                rate_hz: 5.6,
                vibrato_cents: 28.0,
                delay_seconds: 0.2,
                ..LfoSettings::default()
            },
            sends: EffectSends {
                reverb: 0.18,
                ..EffectSends::default()
            },
            ..Self::simple()
        }
    }

    /// Electric piano with bell-like tines and gentle tremolo.
    pub fn electric_piano() -> Self {
        let mut modulation = [[0.0; 4]; 4];
        modulation[0][1] = 1.0;
        modulation[0][2] = 0.55;
        modulation[0][3] = 0.5;
        Self {
            operators: [
                operator(1.0, 0.85, 0.002, 0.35, 0.35, 0.3),
                FmOperator {
                    feedback: 0.1,
                    ..operator(1.0, 0.65, 0.001, 0.18, 0.2, 0.2)
                },
                operator(7.0, 0.35, 0.001, 0.045, 0.0, 0.05),
                operator(2.0, 0.3, 0.002, 0.3, 0.2, 0.2),
            ],
            algorithm: FmAlgorithm::Matrix,
            modulation,
            carriers: [1.0, 0.0, 0.0, 0.0],
            master_level: 0.65,
            lfo: LfoSettings {
                rate_hz: 4.8,
                tremolo_depth: 0.22,
                ..LfoSettings::default()
            },
            sends: EffectSends {
                reverb: 0.32,
                delay: 0.18,
                ..EffectSends::default()
            },
            ..Self::simple()
        }
    }

    /// Warm slow-attack string pad with detuned carriers.
    pub fn pad() -> Self {
        let mut modulation = [[0.0; 4]; 4];
        modulation[0][1] = 0.7;
        modulation[2][3] = 0.7;
        modulation[2][1] = 0.3;
        Self {
            operators: [
                operator(1.0, 0.6, 0.3, 0.4, 0.8, 0.5),
                operator(1.0, 0.3, 0.25, 0.4, 0.6, 0.4),
                FmOperator {
                    detune_cents: 6.0,
                    ..operator(1.0, 0.6, 0.3, 0.4, 0.8, 0.5)
                },
                operator(2.0, 0.2, 0.3, 0.4, 0.5, 0.4),
            ],
            algorithm: FmAlgorithm::Matrix,
            modulation,
            carriers: [0.6, 0.0, 0.6, 0.0],
            master_level: 0.55,
            lfo: LfoSettings {
                rate_hz: 4.2,
                vibrato_cents: 18.0,
                delay_seconds: 0.4,
                ..LfoSettings::default()
            },
            sends: EffectSends {
                reverb: 0.5,
                delay: 0.2,
                ..EffectSends::default()
            },
            ..Self::simple()
        }
    }

    /// Bright decaying arpeggio pluck with a dedicated delay send.
    pub fn pluck() -> Self {
        let mut modulation = [[0.0; 4]; 4];
        modulation[0][1] = 1.6;
        modulation[0][2] = 0.7;
        Self {
            operators: [
                operator(1.0, 0.9, 0.001, 0.12, 0.08, 0.16),
                FmOperator {
                    feedback: 0.2,
                    ..operator(2.0, 0.8, 0.001, 0.06, 0.05, 0.08)
                },
                operator(4.0, 0.35, 0.001, 0.035, 0.0, 0.04),
                FmOperator::default(),
            ],
            algorithm: FmAlgorithm::Matrix,
            modulation,
            carriers: [1.0, 0.0, 0.0, 0.0],
            master_level: 0.65,
            pan: 0.12,
            sends: EffectSends {
                delay: 0.4,
                reverb: 0.15,
                ..EffectSends::default()
            },
            ..Self::simple()
        }
    }

    /// FM kick drum with a steep pitch drop and short body decay.
    pub fn kick() -> Self {
        let mut modulation = [[0.0; 4]; 4];
        modulation[0][1] = 2.0;
        Self {
            operators: [
                operator(1.0, 1.0, 0.001, 0.22, 0.0, 0.06),
                FmOperator {
                    feedback: 0.3,
                    ..operator(1.0, 0.6, 0.001, 0.04, 0.0, 0.02)
                },
                FmOperator::default(),
                FmOperator::default(),
            ],
            algorithm: FmAlgorithm::Matrix,
            modulation,
            carriers: [1.0, 0.0, 0.0, 0.0],
            master_level: 0.95,
            pitch_envelope: PitchEnvelope {
                start_cents: 2400.0,
                decay_seconds: 0.055,
            },
            ..Self::simple()
        }
    }

    /// Metallic closed hi-hat driven by high-ratio FM and white noise.
    pub fn hat() -> Self {
        let mut modulation = [[0.0; 4]; 4];
        modulation[0][1] = 2.4;
        modulation[0][2] = 1.8;
        Self {
            operators: [
                FmOperator {
                    noise_level: 0.7,
                    ..operator(3.7, 0.7, 0.0005, 0.035, 0.0, 0.02)
                },
                operator(7.3, 0.6, 0.0005, 0.025, 0.0, 0.015),
                operator(11.7, 0.4, 0.0005, 0.02, 0.0, 0.01),
                FmOperator::default(),
            ],
            algorithm: FmAlgorithm::Matrix,
            modulation,
            carriers: [1.0, 0.0, 0.0, 0.0],
            master_level: 0.42,
            pan: -0.2,
            sends: EffectSends {
                reverb: 0.08,
                ..EffectSends::default()
            },
            ..Self::simple()
        }
    }

    /// Snare drum combining pitched FM body with modulated noise.
    pub fn snare() -> Self {
        let mut modulation = [[0.0; 4]; 4];
        modulation[0][1] = 1.8;
        modulation[0][2] = 0.9;
        Self {
            operators: [
                FmOperator {
                    noise_level: 0.55,
                    ..operator(1.2, 0.85, 0.001, 0.13, 0.0, 0.05)
                },
                operator(1.7, 0.75, 0.001, 0.07, 0.0, 0.03),
                FmOperator {
                    noise_level: 0.3,
                    ..operator(3.1, 0.3, 0.001, 0.09, 0.0, 0.04)
                },
                FmOperator::default(),
            ],
            algorithm: FmAlgorithm::Matrix,
            modulation,
            carriers: [0.8, 0.0, 0.2, 0.0],
            master_level: 0.75,
            pan: 0.05,
            pitch_envelope: PitchEnvelope {
                start_cents: 600.0,
                decay_seconds: 0.025,
            },
            sends: EffectSends {
                reverb: 0.2,
                ..EffectSends::default()
            },
            ..Self::simple()
        }
    }

    /// Tuned tom drum with medium pitch sweep and resonant tail.
    pub fn tom() -> Self {
        let mut modulation = [[0.0; 4]; 4];
        modulation[0][1] = 1.5;
        Self {
            operators: [
                operator(1.0, 0.95, 0.001, 0.24, 0.0, 0.07),
                FmOperator {
                    feedback: 0.2,
                    ..operator(1.4, 0.5, 0.001, 0.09, 0.0, 0.04)
                },
                FmOperator::default(),
                FmOperator::default(),
            ],
            algorithm: FmAlgorithm::Matrix,
            modulation,
            carriers: [1.0, 0.0, 0.0, 0.0],
            master_level: 0.8,
            pan: 0.2,
            pitch_envelope: PitchEnvelope {
                start_cents: 900.0,
                decay_seconds: 0.08,
            },
            sends: EffectSends {
                reverb: 0.18,
                ..EffectSends::default()
            },
            ..Self::simple()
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
    use crate::audio::{SpectrumAnalyzer, WindowFunction};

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

    #[test]
    fn all_presets_validate_serialize_and_have_distinct_spectra() {
        let mut spectra = Vec::new();
        for preset in FmPreset::ALL {
            let patch = preset.patch();
            assert!(patch.validate().is_ok(), "invalid preset {preset:?}");
            let json = serde_json::to_string(&patch).unwrap();
            let restored: FmPatch = serde_json::from_str(&json).unwrap();
            assert_eq!(restored, patch);
            assert_eq!(
                serde_json::from_str::<FmPreset>(&serde_json::to_string(&preset).unwrap()).unwrap(),
                preset
            );

            let mut synth = FmSynth::new(1, 48_000);
            synth.note_on(patch, 220.0, 0.9);
            let mut samples = vec![0.0; 4_096];
            synth.render(&mut samples);
            spectra.push(normalized_spectrum(&samples, 48_000));
        }
        let mut minimum_distance = f32::INFINITY;
        for left in 0..spectra.len() {
            for right in left + 1..spectra.len() {
                let distance: f32 = spectra[left]
                    .iter()
                    .zip(&spectra[right])
                    .map(|(a, b)| (a - b).abs())
                    .sum();
                minimum_distance = minimum_distance.min(distance);
                assert!(
                    distance > 0.2,
                    "spectra too similar: {:?} vs {:?} (L1 {distance:.3})",
                    FmPreset::ALL[left],
                    FmPreset::ALL[right]
                );
            }
        }
    }

    fn normalized_spectrum(samples: &[f32], sample_rate: u32) -> Vec<f32> {
        let mut magnitudes = Vec::new();
        for index in 0..48 {
            let frequency = 50.0 * (12_000.0_f32 / 50.0).powf(index as f32 / 47.0);
            let step = std::f32::consts::TAU * frequency / sample_rate as f32;
            let (step_cos, step_sin) = (step.cos(), step.sin());
            let (mut cos, mut sin) = (1.0_f32, 0.0_f32);
            let (mut re, mut im) = (0.0_f32, 0.0_f32);
            for sample in samples {
                re += sample * cos;
                im += sample * sin;
                let next_cos = cos * step_cos - sin * step_sin;
                sin = cos * step_sin + sin * step_cos;
                cos = next_cos;
            }
            magnitudes.push((re * re + im * im).sqrt());
        }
        let norm = magnitudes
            .iter()
            .map(|value| value * value)
            .sum::<f32>()
            .sqrt()
            .max(1e-6);
        magnitudes.into_iter().map(|value| value / norm).collect()
    }

    fn dominant_interleaved_frequency(samples: &[f32], channels: usize, channel: usize) -> f32 {
        let mono: Vec<f32> = samples
            .chunks_exact(channels)
            .map(|frame| frame[channel])
            .collect();
        let mut analyzer = SpectrumAnalyzer::new(16_384, WindowFunction::Hann, 48_000, -120.0);
        analyzer.spectrum_db(&mono).peak_frequency_hz
    }

    #[test]
    fn interleaved_mixing_preserves_440_hz_on_mono_and_stereo() {
        for channels in [1, 2] {
            let mut synth = FmSynth::new(1, 48_000);
            synth.note_on(FmPatch::simple(), 440.0, 0.8);
            let mut output = vec![0.0; (4_096 + 16_384) * channels];
            synth.mix_into_interleaved(&mut output, channels);
            let steady = &output[4_096 * channels..];
            let left_hz = dominant_interleaved_frequency(steady, channels, 0);
            assert!((left_hz - 440.0).abs() <= 3.0, "left was {left_hz} Hz");
            if channels == 2 {
                let right_hz = dominant_interleaved_frequency(steady, channels, 1);
                assert!((right_hz - 440.0).abs() <= 3.0, "right was {right_hz} Hz");
                println!("interleaved pitch: left={left_hz:.6} Hz, right={right_hz:.6} Hz");
            } else {
                println!("interleaved pitch: mono={left_hz:.6} Hz");
            }
        }
    }

    #[test]
    fn interleaved_mixing_adds_to_existing_audio_and_accepts_partial_frames() {
        let frames = 16_384;
        let mut output = vec![0.0; frames * 2];
        for (frame, samples) in output.chunks_exact_mut(2).enumerate() {
            let sample = 0.2 * (std::f32::consts::TAU * 220.0 * frame as f32 / 48_000.0).sin();
            samples.fill(sample);
        }
        let mut synth = FmSynth::new(1, 48_000);
        synth.note_on(FmPatch::simple(), 440.0, 0.8);
        synth.mix_into_interleaved(&mut output, 2);

        let left: Vec<f32> = output.chunks_exact(2).map(|frame| frame[0]).collect();
        let mut analyzer = SpectrumAnalyzer::new(frames, WindowFunction::Hann, 48_000, -120.0);
        let curve = analyzer.spectrum_db(&left);
        let bin_220 = (220.0 / curve.bin_hz).round() as usize;
        let bin_440 = (440.0 / curve.bin_hz).round() as usize;
        assert!(
            curve.level_at(bin_220) > -40.0,
            "220 Hz mixer tone was erased"
        );
        assert!(curve.level_at(bin_440) > -40.0, "440 Hz FM tone is missing");

        let mut four_channels = vec![0.125; 1_023];
        synth.mix_into_interleaved(&mut four_channels, 4);
        assert!(
            four_channels
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
        );
    }

    #[test]
    fn stereo_pan_positions_voice_between_channels() {
        let mut left_panned = FmPatch::lead();
        left_panned.pan = -1.0;
        let mut synth = FmSynth::new(2, 48_000);
        synth.note_on(left_panned, 220.0, 1.0);
        let mut left = [0.0; 1024];
        let mut right = [0.0; 1024];
        synth.render_stereo(&mut left, &mut right);
        let left_energy: f32 = left.iter().map(|s| s * s).sum();
        let right_energy: f32 = right.iter().map(|s| s * s).sum();
        assert!(left_energy > 1.0);
        assert!(right_energy < 1e-6, "right energy {right_energy}");

        let id = synth.note_on(FmPatch::lead(), 330.0, 1.0);
        assert!(synth.set_note_pan(id, 1.0));
        let mut stereo = [0.0; 1024];
        let mut right_only = [0.0; 1024];
        synth.render_stereo(&mut stereo, &mut right_only);
        let mut center = FmSynth::new(1, 48_000);
        center.note_on(FmPatch::lead(), 220.0, 1.0);
        let mut center_left = [0.0; 1024];
        let mut center_right = [0.0; 1024];
        center.render_stereo(&mut center_left, &mut center_right);
        for (a, b) in center_left.iter().zip(center_right.iter()) {
            assert!((a - b).abs() < 1e-6);
        }
    }

    #[test]
    fn voice_sends_fill_effect_buses_proportionally() {
        let mut dry_patch = FmPatch::simple();
        dry_patch.operators[0].level = 0.8;
        dry_patch.master_level = 0.8;
        dry_patch.pan = 0.0;
        let mut send_patch = dry_patch;
        send_patch.sends = EffectSends {
            delay: 0.5,
            reverb: 0.25,
            distortion: 0.75,
        };
        let mut synth = FmSynth::new(2, 48_000);
        synth.note_on(send_patch, 220.0, 1.0);
        let mut left = [0.0; 512];
        let mut right = [0.0; 512];
        let mut delay = [0.0; 512];
        let mut reverb = [0.0; 512];
        let mut distortion = [0.0; 512];
        {
            let mut mix = FmStereoMix {
                left: &mut left,
                right: &mut right,
                delay: &mut delay,
                reverb: &mut reverb,
                distortion: &mut distortion,
            };
            synth.mix_stereo(&mut mix);
        }
        let rms = |buffer: &[f32]| {
            (buffer.iter().map(|s| s * s).sum::<f32>() / buffer.len() as f32).sqrt()
        };
        let dry_center_gain = std::f32::consts::FRAC_1_SQRT_2;
        let voice_rms = rms(&left) / dry_center_gain;
        assert!(voice_rms > 0.01);
        assert!((rms(&right) - rms(&left)).abs() < 1e-4);
        assert!((rms(&delay) / voice_rms - 0.5).abs() < 0.02);
        assert!((rms(&reverb) / voice_rms - 0.25).abs() < 0.02);
        assert!((rms(&distortion) / voice_rms - 0.75).abs() < 0.02);

        let mut effects = crate::audio::AudioEffects::new(48_000);
        effects.set_delay_parameters(
            crate::audio::AudioBus::Music,
            crate::audio::DelayParameters {
                feedback: 0.99,
                ..crate::audio::DelayParameters::default()
            },
        );
        assert!(
            effects
                .delay_parameters(crate::audio::AudioBus::Music)
                .feedback
                <= 0.85
        );
        effects.set_bypass(
            crate::audio::AudioBus::Music,
            crate::audio::EffectKind::Delay,
            true,
        );
        assert!(effects.bypassed(
            crate::audio::AudioBus::Music,
            crate::audio::EffectKind::Delay
        ));

        let mut mismatch_right = [1.0; 15];
        let mut bus_a = [1.0; 16];
        let mut bus_b = [1.0; 16];
        let mut bus_c = [1.0; 16];
        synth.mix_stereo(&mut FmStereoMix {
            left: &mut bus_a,
            right: &mut mismatch_right,
            delay: &mut bus_b,
            reverb: &mut bus_c,
            distortion: &mut left[..16],
        });
        assert_eq!(bus_a, [0.0; 16]);
        assert_eq!(mismatch_right, [0.0; 15]);
    }

    #[test]
    fn polyphony_limit_and_smooth_sfx_safe_stealing() {
        let mut synth = FmSynth::new(4, 48_000);
        synth.set_polyphony_limit(2);
        assert_eq!(synth.polyphony_limit(), 2);
        let sfx = synth.note_on_role(FmPatch::lead(), 880.0, 1.0, VoiceKind::Sfx);
        for index in 0..8 {
            synth.note_on_role(
                FmPatch::lead(),
                220.0 + index as f32 * 50.0,
                1.0,
                VoiceKind::Music,
            );
            let mut block = [0.0; 64];
            synth.render(&mut block);
            assert!(synth.active_voices() <= 2);
            assert_eq!(synth.note_frequency(sfx), Some(880.0));
        }

        let mut continuous = FmPatch::simple();
        continuous.operators[0].level = 0.9;
        continuous.operators[0].envelope = Adsr {
            attack: 0.0,
            decay: 0.0,
            sustain: 1.0,
            release: 10.0,
        };
        let mut single = FmSynth::new(1, 48_000);
        single.note_on(continuous, 220.0, 1.0);
        let mut warmup = [0.0; 1024];
        single.render(&mut warmup);
        let mut before = [0.0; 512];
        single.render(&mut before);
        single.note_on(continuous, 277.0, 1.0);
        let mut around_steal = [0.0; 512];
        single.render(&mut around_steal);
        let max_step = |samples: &[f32]| {
            samples
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).abs())
                .fold(0.0_f32, f32::max)
        };
        let steady_step = max_step(&before);
        let steal_step = (around_steal[0] - before[before.len() - 1])
            .abs()
            .max(max_step(&around_steal));
        assert!(
            steal_step < steady_step * 1.8 + 0.01,
            "steal click step {steal_step} vs steady {steady_step}"
        );
        assert_eq!(single.active_voices(), 1);
    }

    #[test]
    fn eight_distinct_voices_sound_simultaneously() {
        let mut synth = FmSynth::new(8, 48_000);
        for (index, preset) in FmPreset::ALL[..8].iter().enumerate() {
            let mut patch = preset.patch();
            patch.lfo.vibrato_cents = 15.0;
            patch.lfo.rate_hz = 5.0;
            patch.pan = -0.7 + index as f32 * 0.2;
            synth.note_on(patch, 110.0 * 1.25_f32.powi(index as i32), 0.8);
        }
        assert_eq!(synth.active_voices(), 8);
        let mut left = [0.0; 4096];
        let mut right = [0.0; 4096];
        synth.render_stereo(&mut left, &mut right);
        let difference: f32 = left
            .iter()
            .zip(right.iter())
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(left.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert!(right.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert!(difference > 1.0, "stereo image collapsed: {difference}");
    }

    #[test]
    fn all_sfx_only_slots_reject_music_stealing() {
        let mut synth = FmSynth::new(2, 48_000);
        let first = synth.note_on_role(FmPatch::bass(), 110.0, 1.0, VoiceKind::Sfx);
        let second = synth.note_on_role(FmPatch::bell(), 660.0, 1.0, VoiceKind::Sfx);
        synth.note_on_role(FmPatch::lead(), 330.0, 1.0, VoiceKind::Music);
        assert_eq!(synth.note_frequency(first), Some(110.0));
        assert_eq!(synth.note_frequency(second), Some(660.0));
        assert_eq!(synth.active_voices(), 2);
    }
}
