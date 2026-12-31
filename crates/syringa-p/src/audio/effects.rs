use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::telemetry::{EffectsSnapshot, EngineTelemetry, SignalSource};

const MAX_DELAY_SECONDS: f32 = 1.5;
const MAX_DELAY_FEEDBACK: f32 = 0.85;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioBus {
    Music,
    Sfx,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectKind {
    Delay,
    Reverb,
    Distortion,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EffectSends {
    pub delay: f32,
    pub reverb: f32,
    pub distortion: f32,
}

impl Default for EffectSends {
    fn default() -> Self {
        Self {
            delay: 0.0,
            reverb: 0.0,
            distortion: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DelayParameters {
    pub time_seconds: f32,
    pub feedback: f32,
    pub mix: f32,
}

impl Default for DelayParameters {
    fn default() -> Self {
        Self {
            time_seconds: 0.25,
            feedback: 0.3,
            mix: 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ReverbParameters {
    pub room_size: f32,
    pub damping: f32,
    pub mix: f32,
}

impl Default for ReverbParameters {
    fn default() -> Self {
        Self {
            room_size: 0.5,
            damping: 0.3,
            mix: 0.4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DistortionParameters {
    pub drive: f32,
    pub mix: f32,
}

impl Default for DistortionParameters {
    fn default() -> Self {
        Self {
            drive: 4.0,
            mix: 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EffectProfile {
    pub frames: u64,
    pub non_finite_inputs: u64,
    pub clamped_samples: u64,
    pub maximum_absolute: f32,
}

#[derive(Debug, Clone)]
pub struct AudioEffects {
    music: EffectChannel,
    sfx: EffectChannel,
    telemetry: Option<Arc<EngineTelemetry>>,
}

impl AudioEffects {
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = if sample_rate == 0 {
            48_000
        } else {
            sample_rate.clamp(8_000, 192_000)
        };
        Self {
            music: EffectChannel::new(sample_rate),
            sfx: EffectChannel::new(sample_rate),
            telemetry: None,
        }
    }

    pub fn set_send(&mut self, bus: AudioBus, effect: EffectKind, amount: f32) {
        let channel = self.channel_mut(bus);
        let amount = unit(amount, 0.0);
        match effect {
            EffectKind::Delay => channel.sends.delay = amount,
            EffectKind::Reverb => channel.sends.reverb = amount,
            EffectKind::Distortion => channel.sends.distortion = amount,
        }
    }

    pub fn sends(&self, bus: AudioBus) -> EffectSends {
        self.channel(bus).sends
    }

    pub fn set_delay_parameters(&mut self, bus: AudioBus, parameters: DelayParameters) {
        self.channel_mut(bus).delay.parameters = DelayParameters {
            time_seconds: bounded(parameters.time_seconds, 0.25, 0.001, MAX_DELAY_SECONDS),
            feedback: bounded(parameters.feedback, 0.3, 0.0, MAX_DELAY_FEEDBACK),
            mix: unit(parameters.mix, 0.5),
        };
    }

    pub fn delay_parameters(&self, bus: AudioBus) -> DelayParameters {
        self.channel(bus).delay.parameters
    }

    pub fn set_reverb_parameters(&mut self, bus: AudioBus, parameters: ReverbParameters) {
        self.channel_mut(bus).reverb.parameters = ReverbParameters {
            room_size: unit(parameters.room_size, 0.5),
            damping: unit(parameters.damping, 0.3),
            mix: unit(parameters.mix, 0.4),
        };
    }

    pub fn reverb_parameters(&self, bus: AudioBus) -> ReverbParameters {
        self.channel(bus).reverb.parameters
    }

    pub fn set_distortion_parameters(&mut self, bus: AudioBus, parameters: DistortionParameters) {
        self.channel_mut(bus).distortion.parameters = DistortionParameters {
            drive: bounded(parameters.drive, 4.0, 0.01, 32.0),
            mix: unit(parameters.mix, 0.5),
        };
    }

    pub fn distortion_parameters(&self, bus: AudioBus) -> DistortionParameters {
        self.channel(bus).distortion.parameters
    }

    pub fn set_bypass(&mut self, bus: AudioBus, effect: EffectKind, bypass: bool) {
        let channel = self.channel_mut(bus);
        match effect {
            EffectKind::Delay => channel.delay.bypass = bypass,
            EffectKind::Reverb => channel.reverb.bypass = bypass,
            EffectKind::Distortion => channel.distortion.bypass = bypass,
        }
    }

    pub fn bypassed(&self, bus: AudioBus, effect: EffectKind) -> bool {
        let channel = self.channel(bus);
        match effect {
            EffectKind::Delay => channel.delay.bypass,
            EffectKind::Reverb => channel.reverb.bypass,
            EffectKind::Distortion => channel.distortion.bypass,
        }
    }

    /// Attaches a shared telemetry collector for effect input/send/return/output taps.
    pub fn set_telemetry(&mut self, telemetry: Option<Arc<EngineTelemetry>>) {
        self.telemetry = telemetry;
    }

    pub fn telemetry(&self) -> Option<&Arc<EngineTelemetry>> {
        self.telemetry.as_ref()
    }

    pub fn process_bus(&mut self, bus: AudioBus, output: &mut [f32], channels: usize) {
        let telemetry = self.telemetry.as_deref().filter(|tel| tel.is_enabled());
        match bus {
            AudioBus::Music => self.music.process(output, channels, telemetry),
            AudioBus::Sfx => self.sfx.process(output, channels, telemetry),
        }
        if let Some(tel) = telemetry {
            tel.effects.publish(&EffectsSnapshot::capture(self));
        }
    }

    pub fn profile(&self, bus: AudioBus) -> EffectProfile {
        self.channel(bus).profile
    }

    fn channel(&self, bus: AudioBus) -> &EffectChannel {
        match bus {
            AudioBus::Music => &self.music,
            AudioBus::Sfx => &self.sfx,
        }
    }

    fn channel_mut(&mut self, bus: AudioBus) -> &mut EffectChannel {
        match bus {
            AudioBus::Music => &mut self.music,
            AudioBus::Sfx => &mut self.sfx,
        }
    }
}

#[derive(Debug, Clone)]
struct EffectChannel {
    sends: EffectSends,
    delay: StereoDelay,
    reverb: Reverb,
    distortion: Distortion,
    profile: EffectProfile,
    tap_scratch: Vec<f32>,
}

impl EffectChannel {
    fn new(sample_rate: u32) -> Self {
        Self {
            sends: EffectSends::default(),
            delay: StereoDelay::new(sample_rate),
            reverb: Reverb::new(sample_rate),
            distortion: Distortion::default(),
            profile: EffectProfile::default(),
            tap_scratch: vec![0.0; 8192],
        }
    }

    fn process(
        &mut self,
        output: &mut [f32],
        channels: usize,
        telemetry: Option<&EngineTelemetry>,
    ) {
        if channels == 0 {
            return;
        }
        self.profile.frames += (output.len() / channels) as u64;
        for sample in output.iter_mut() {
            if !sample.is_finite() {
                *sample = 0.0;
                self.profile.non_finite_inputs += 1;
            }
        }
        let tap_n = output.len().min(self.tap_scratch.len());
        if let Some(tel) = telemetry {
            tel.taps
                .producer(SignalSource::EffectsInput)
                .push_pcm(&output[..tap_n]);
            self.tap_scratch[..tap_n].copy_from_slice(&output[..tap_n]);
            tel.taps
                .producer(SignalSource::DistortionSend)
                .push_scaled(&output[..tap_n], self.sends.distortion);
        }
        self.distortion
            .process(output, self.sends.distortion, &mut self.profile);
        if let Some(tel) = telemetry {
            let tap = tel.taps.producer(SignalSource::DistortionReturn);
            for index in 0..tap_n {
                tap.push_sample(output[index] - self.tap_scratch[index]);
            }
            self.tap_scratch[..tap_n].copy_from_slice(&output[..tap_n]);
            tel.taps
                .producer(SignalSource::DelaySend)
                .push_scaled(&output[..tap_n], self.sends.delay);
        }
        self.delay
            .process(output, channels, self.sends.delay, &mut self.profile);
        if let Some(tel) = telemetry {
            let tap = tel.taps.producer(SignalSource::DelayReturn);
            for index in 0..tap_n {
                tap.push_sample(output[index] - self.tap_scratch[index]);
            }
            self.tap_scratch[..tap_n].copy_from_slice(&output[..tap_n]);
            tel.taps
                .producer(SignalSource::ReverbSend)
                .push_scaled(&output[..tap_n], self.sends.reverb);
        }
        self.reverb
            .process(output, channels, self.sends.reverb, &mut self.profile);
        if let Some(tel) = telemetry {
            let tap = tel.taps.producer(SignalSource::ReverbReturn);
            for index in 0..tap_n {
                tap.push_sample(output[index] - self.tap_scratch[index]);
            }
            tel.taps
                .producer(SignalSource::EffectOutput)
                .push_pcm(&output[..tap_n]);
        }
        for sample in output {
            if *sample > 1.0 {
                *sample = 1.0;
                self.profile.clamped_samples += 1;
            } else if *sample < -1.0 {
                *sample = -1.0;
                self.profile.clamped_samples += 1;
            }
            self.profile.maximum_absolute = self.profile.maximum_absolute.max(sample.abs());
        }
    }
}

#[derive(Debug, Clone)]
struct StereoDelay {
    buffer: Vec<[f32; 2]>,
    write: usize,
    sample_rate: u32,
    parameters: DelayParameters,
    bypass: bool,
}

impl StereoDelay {
    fn new(sample_rate: u32) -> Self {
        let frames = (sample_rate as f32 * MAX_DELAY_SECONDS) as usize + 1;
        Self {
            buffer: vec![[0.0; 2]; frames],
            write: 0,
            sample_rate,
            parameters: DelayParameters::default(),
            bypass: false,
        }
    }

    fn process(
        &mut self,
        output: &mut [f32],
        channels: usize,
        send: f32,
        profile: &mut EffectProfile,
    ) {
        if self.bypass || channels == 0 || send == 0.0 || self.parameters.mix == 0.0 {
            return;
        }
        let delay_frames = (self.parameters.time_seconds * self.sample_rate as f32)
            .round()
            .clamp(1.0, (self.buffer.len() - 1) as f32) as usize;
        let wet_mix = send * self.parameters.mix;
        for frame in output.chunks_exact_mut(channels) {
            let read = (self.write + self.buffer.len() - delay_frames) % self.buffer.len();
            let delayed = self.buffer[read];
            let left = frame[0];
            let right = if channels > 1 { frame[1] } else { left };
            self.buffer[self.write] = [
                left + delayed[0] * self.parameters.feedback,
                right + delayed[1] * self.parameters.feedback,
            ];
            frame[0] += delayed[0] * wet_mix;
            if channels > 1 {
                frame[1] += delayed[1] * wet_mix;
            }
            self.write = (self.write + 1) % self.buffer.len();
        }
        count_clipping_before_final(output, profile);
    }
}

#[derive(Debug, Clone)]
struct Comb {
    buffer: Vec<f32>,
    index: usize,
    filter: f32,
}

impl Comb {
    fn new(frames: usize) -> Self {
        Self {
            buffer: vec![0.0; frames.max(1)],
            index: 0,
            filter: 0.0,
        }
    }

    fn process(&mut self, input: f32, feedback: f32, damping: f32) -> f32 {
        let output = self.buffer[self.index];
        self.filter = output * (1.0 - damping) + self.filter * damping;
        self.buffer[self.index] = input + self.filter * feedback;
        self.index = (self.index + 1) % self.buffer.len();
        output
    }
}

#[derive(Debug, Clone)]
struct AllPass {
    buffer: Vec<f32>,
    index: usize,
}

impl AllPass {
    fn new(frames: usize) -> Self {
        Self {
            buffer: vec![0.0; frames.max(1)],
            index: 0,
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let buffered = self.buffer[self.index];
        let output = buffered - input;
        self.buffer[self.index] = input + buffered * 0.5;
        self.index = (self.index + 1) % self.buffer.len();
        output
    }
}

#[derive(Debug, Clone)]
struct Reverb {
    combs: [[Comb; 4]; 2],
    all_passes: [[AllPass; 2]; 2],
    parameters: ReverbParameters,
    bypass: bool,
}

impl Reverb {
    fn new(sample_rate: u32) -> Self {
        let scale = sample_rate as f32 / 44_100.0;
        let comb_lengths = [1_116_usize, 1_188, 1_277, 1_356];
        let all_pass_lengths = [556_usize, 441];
        Self {
            combs: std::array::from_fn(|channel| {
                std::array::from_fn(|index| {
                    let stereo_offset = if channel == 1 { 23 } else { 0 };
                    Comb::new(((comb_lengths[index] + stereo_offset) as f32 * scale) as usize)
                })
            }),
            all_passes: std::array::from_fn(|channel| {
                std::array::from_fn(|index| {
                    let stereo_offset = if channel == 1 { 23 } else { 0 };
                    AllPass::new(
                        ((all_pass_lengths[index] + stereo_offset) as f32 * scale) as usize,
                    )
                })
            }),
            parameters: ReverbParameters::default(),
            bypass: false,
        }
    }

    fn process(
        &mut self,
        output: &mut [f32],
        channels: usize,
        send: f32,
        profile: &mut EffectProfile,
    ) {
        if self.bypass || channels == 0 || send == 0.0 || self.parameters.mix == 0.0 {
            return;
        }
        let feedback = 0.7 + self.parameters.room_size * 0.25;
        let damping = self.parameters.damping * 0.95;
        let wet_mix = send * self.parameters.mix;
        for frame in output.chunks_exact_mut(channels) {
            let dry = [frame[0], if channels > 1 { frame[1] } else { frame[0] }];
            let mut wet = [0.0; 2];
            for channel in 0..2 {
                for comb in &mut self.combs[channel] {
                    wet[channel] += comb.process(dry[channel], feedback, damping) * 0.25;
                }
                for all_pass in &mut self.all_passes[channel] {
                    wet[channel] = all_pass.process(wet[channel]);
                }
            }
            frame[0] += wet[0] * wet_mix;
            if channels > 1 {
                frame[1] += wet[1] * wet_mix;
            }
        }
        count_clipping_before_final(output, profile);
    }
}

#[derive(Debug, Clone, Default)]
struct Distortion {
    parameters: DistortionParameters,
    bypass: bool,
}

impl Distortion {
    fn process(&self, output: &mut [f32], send: f32, profile: &mut EffectProfile) {
        if self.bypass || send == 0.0 || self.parameters.mix == 0.0 {
            return;
        }
        let drive = self.parameters.drive;
        let normalization = drive.tanh().max(0.0001);
        let wet_mix = send * self.parameters.mix;
        for sample in output.iter_mut() {
            let dry = *sample;
            let wet = (dry * drive).tanh() / normalization;
            *sample = dry + (wet - dry) * wet_mix;
        }
        count_clipping_before_final(output, profile);
    }
}

fn count_clipping_before_final(output: &[f32], profile: &mut EffectProfile) {
    profile.clamped_samples += output.iter().filter(|sample| sample.abs() > 1.0).count() as u64;
}

fn bounded(value: f32, fallback: f32, minimum: f32, maximum: f32) -> f32 {
    if value.is_finite() {
        value.clamp(minimum, maximum)
    } else {
        fallback
    }
}

fn unit(value: f32, fallback: f32) -> f32 {
    bounded(value, fallback, 0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(frames: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|frame| {
                let envelope = (-(frame as f32) / 900.0).exp();
                let sample = (frame as f32 * 0.071).sin() * envelope * 0.4;
                [sample, sample * 0.75]
            })
            .collect()
    }

    fn difference(first: &[f32], second: &[f32]) -> f32 {
        first
            .iter()
            .zip(second)
            .map(|(left, right)| (left - right).abs())
            .fold(0.0_f32, f32::max)
    }

    fn configured(effect: EffectKind) -> AudioEffects {
        let mut effects = AudioEffects::new(48_000);
        effects.set_send(AudioBus::Music, effect, 1.0);
        effects.set_delay_parameters(
            AudioBus::Music,
            DelayParameters {
                time_seconds: 0.005,
                feedback: 0.4,
                mix: 1.0,
            },
        );
        effects.set_reverb_parameters(
            AudioBus::Music,
            ReverbParameters {
                room_size: 0.8,
                damping: 0.2,
                mix: 1.0,
            },
        );
        effects.set_distortion_parameters(
            AudioBus::Music,
            DistortionParameters {
                drive: 8.0,
                mix: 1.0,
            },
        );
        effects
    }

    #[test]
    fn effects_are_distinct_and_bypass_preserves_dry_audio() {
        let dry = input(4_096);
        let delay = configured(EffectKind::Delay);
        let reverb = configured(EffectKind::Reverb);
        let distortion = configured(EffectKind::Distortion);
        let mut outputs = Vec::new();
        for (mut effects, effect) in [
            (delay, EffectKind::Delay),
            (reverb, EffectKind::Reverb),
            (distortion, EffectKind::Distortion),
        ] {
            let mut processed = dry.clone();
            effects.process_bus(AudioBus::Music, &mut processed, 2);
            assert!(difference(&dry, &processed) > 0.001);
            outputs.push(processed);
            effects.set_bypass(AudioBus::Music, effect, true);
            let mut bypassed = dry.clone();
            effects.process_bus(AudioBus::Music, &mut bypassed, 2);
            assert_eq!(bypassed, dry);
        }
        assert!(difference(&outputs[0], &outputs[1]) > 0.001);
        assert!(difference(&outputs[0], &outputs[2]) > 0.001);
        assert!(difference(&outputs[1], &outputs[2]) > 0.001);
    }

    #[test]
    fn combined_effects_are_callback_chunk_invariant() {
        let source = input(4_801);
        let mut first = configured(EffectKind::Delay);
        first.set_send(AudioBus::Music, EffectKind::Reverb, 0.7);
        first.set_send(AudioBus::Music, EffectKind::Distortion, 0.4);
        let mut second = first.clone();
        let mut small_chunks = source.clone();
        let mut offset = 0;
        let sizes = [32_usize, 64, 98, 14];
        let mut block = 0;
        while offset < small_chunks.len() {
            let length = sizes[block % sizes.len()].min(small_chunks.len() - offset);
            first.process_bus(
                AudioBus::Music,
                &mut small_chunks[offset..offset + length],
                2,
            );
            offset += length;
            block += 1;
        }
        let mut whole = source;
        second.process_bus(AudioBus::Music, &mut whole, 2);
        assert!(difference(&small_chunks, &whole) < 0.0001);
    }

    #[test]
    fn invalid_parameters_and_samples_cannot_escape_bounds() {
        let mut effects = AudioEffects::new(48_000);
        for effect in [
            EffectKind::Delay,
            EffectKind::Reverb,
            EffectKind::Distortion,
        ] {
            effects.set_send(AudioBus::Sfx, effect, f32::INFINITY);
        }
        effects.set_delay_parameters(
            AudioBus::Sfx,
            DelayParameters {
                time_seconds: f32::NAN,
                feedback: 100.0,
                mix: f32::INFINITY,
            },
        );
        assert_eq!(effects.delay_parameters(AudioBus::Sfx).time_seconds, 0.25);
        assert_eq!(
            effects.delay_parameters(AudioBus::Sfx).feedback,
            MAX_DELAY_FEEDBACK
        );
        effects.set_reverb_parameters(
            AudioBus::Sfx,
            ReverbParameters {
                room_size: f32::NAN,
                damping: -10.0,
                mix: 2.0,
            },
        );
        effects.set_distortion_parameters(
            AudioBus::Sfx,
            DistortionParameters {
                drive: f32::INFINITY,
                mix: 1.0,
            },
        );
        let mut output = vec![0.8; 4_096];
        output[0] = f32::NAN;
        output[1] = f32::INFINITY;
        effects.process_bus(AudioBus::Sfx, &mut output, 2);
        assert!(
            output
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
        );
        assert_eq!(effects.profile(AudioBus::Sfx).non_finite_inputs, 2);
        assert!(effects.profile(AudioBus::Sfx).frames > 0);
    }
}
