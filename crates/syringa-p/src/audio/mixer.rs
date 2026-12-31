use std::f32::consts::TAU;
use std::sync::Arc;

use super::telemetry::{EngineTelemetry, SignalSource};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceKind {
    Music,
    Sfx,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceSpec {
    pub kind: VoiceKind,
    pub frequency: f32,
    pub amplitude: f32,
    pub pan: f32,
}

impl VoiceSpec {
    pub fn new(kind: VoiceKind, frequency: f32, amplitude: f32, pan: f32) -> Self {
        Self {
            kind,
            frequency,
            amplitude,
            pan,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Voice {
    id: VoiceId,
    kind: VoiceKind,
    frequency: f32,
    amplitude: f32,
    pan: f32,
    phase: f32,
    envelope: f32,
    active: bool,
    stopping: bool,
    age: u64,
}

impl Voice {
    const INACTIVE: Self = Self {
        id: VoiceId(0),
        kind: VoiceKind::Music,
        frequency: 0.0,
        amplitude: 0.0,
        pan: 0.0,
        phase: 0.0,
        envelope: 0.0,
        active: false,
        stopping: false,
        age: 0,
    };
}

#[derive(Debug, Clone)]
pub struct StereoMixer {
    voices: Vec<Voice>,
    fade_samples: u32,
    music_volume: f32,
    sfx_volume: f32,
    muted: bool,
    underruns: u64,
    next_voice_id: u16,
    age: u64,
    telemetry: Option<Arc<EngineTelemetry>>,
}

impl StereoMixer {
    pub fn new(max_voices: usize, fade_samples: u32) -> Self {
        Self {
            voices: vec![Voice::INACTIVE; max_voices.max(1)],
            fade_samples: fade_samples.max(1),
            music_volume: 0.8,
            sfx_volume: 0.9,
            muted: false,
            underruns: 0,
            next_voice_id: 0,
            age: 0,
            telemetry: None,
        }
    }

    pub fn start_voice(&mut self, spec: VoiceSpec) -> VoiceId {
        self.next_voice_id = self.next_voice_id.wrapping_add(1).max(1);
        let id = VoiceId(self.next_voice_id);
        self.start_voice_with_id(id, spec);
        id
    }

    pub fn start_voice_with_id(&mut self, id: VoiceId, spec: VoiceSpec) {
        let index = self
            .voices
            .iter()
            .position(|voice| !voice.active)
            .unwrap_or_else(|| self.steal_voice(spec.kind));
        self.next_voice_id = self.next_voice_id.max(id.0);
        self.age += 1;
        self.voices[index] = Voice {
            id,
            kind: spec.kind,
            frequency: if spec.frequency.is_finite() {
                spec.frequency.abs().min(20_000.0)
            } else {
                0.0
            },
            amplitude: sanitize_unit(spec.amplitude),
            pan: if spec.pan.is_finite() {
                spec.pan.clamp(-1.0, 1.0)
            } else {
                0.0
            },
            phase: 0.0,
            envelope: 0.0,
            active: true,
            stopping: false,
            age: self.age,
        };
    }

    pub fn stop_voice(&mut self, id: VoiceId) {
        if let Some(voice) = self
            .voices
            .iter_mut()
            .find(|voice| voice.active && voice.id == id)
        {
            voice.stopping = true;
        }
    }

    pub fn set_music_volume(&mut self, volume: f32) {
        self.music_volume = sanitize_unit(volume);
    }

    pub fn set_sfx_volume(&mut self, volume: f32) {
        self.sfx_volume = sanitize_unit(volume);
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    /// Attaches a shared telemetry collector for Music/SFX bus taps.
    pub fn set_telemetry(&mut self, telemetry: Option<Arc<EngineTelemetry>>) {
        self.telemetry = telemetry;
    }

    pub fn telemetry(&self) -> Option<&Arc<EngineTelemetry>> {
        self.telemetry.as_ref()
    }

    pub fn mix(&mut self, output: &mut [f32], channels: usize, sample_rate: u32) {
        self.mix_internal(output, None, channels, sample_rate);
    }

    pub fn mix_buses(
        &mut self,
        music: &mut [f32],
        sfx: &mut [f32],
        channels: usize,
        sample_rate: u32,
    ) {
        if music.len() != sfx.len() {
            music.fill(0.0);
            sfx.fill(0.0);
            self.underruns += 1;
            return;
        }
        self.mix_internal(music, Some(sfx), channels, sample_rate);
    }

    fn mix_internal(
        &mut self,
        output: &mut [f32],
        mut sfx_output: Option<&mut [f32]>,
        channels: usize,
        sample_rate: u32,
    ) {
        output.fill(0.0);
        if let Some(sfx) = sfx_output.as_deref_mut() {
            sfx.fill(0.0);
        }
        if channels == 0 || sample_rate == 0 {
            self.underruns += 1;
            return;
        }
        let had_active = self.voices.iter().any(|voice| voice.active);
        if !had_active {
            self.underruns += 1;
            return;
        }
        let fade_step = 1.0 / self.fade_samples as f32;
        for frame_index in 0..output.len() / channels {
            let start = frame_index * channels;
            let end = start + channels;
            for voice in &mut self.voices {
                if !voice.active {
                    continue;
                }
                let volume = match voice.kind {
                    VoiceKind::Music => self.music_volume,
                    VoiceKind::Sfx => self.sfx_volume,
                };
                let envelope = if self.muted { 0.0 } else { voice.envelope };
                let sample = voice.phase.sin() * voice.amplitude * volume * envelope;
                let left = sample * (1.0 - voice.pan) * 0.5;
                let right = sample * (1.0 + voice.pan) * 0.5;
                let frame = if voice.kind == VoiceKind::Sfx {
                    if let Some(sfx) = sfx_output.as_deref_mut() {
                        &mut sfx[start..end]
                    } else {
                        &mut output[start..end]
                    }
                } else {
                    &mut output[start..end]
                };
                frame[0] += left;
                if channels > 1 {
                    frame[1] += right;
                }
                voice.phase += voice.frequency * TAU / sample_rate as f32;
                if voice.phase >= TAU {
                    voice.phase -= TAU;
                }
                if voice.stopping {
                    voice.envelope = (voice.envelope - fade_step).max(0.0);
                    if voice.envelope == 0.0 {
                        voice.active = false;
                    }
                } else {
                    voice.envelope = (voice.envelope + fade_step).min(1.0);
                }
            }
        }
        sanitize_output(output);
        if let Some(sfx) = sfx_output.as_deref_mut() {
            sanitize_output(sfx);
        }
        if let Some(tel) = self.telemetry.as_deref().filter(|tel| tel.is_enabled()) {
            tel.taps.producer(SignalSource::MusicBus).push_pcm(output);
            if let Some(sfx) = sfx_output.as_deref() {
                tel.taps.producer(SignalSource::SfxBus).push_pcm(sfx);
            }
        }
    }

    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|voice| voice.active).count()
    }

    pub fn underruns(&self) -> u64 {
        self.underruns
    }

    pub fn phase(&self, id: VoiceId) -> Option<f32> {
        self.voices
            .iter()
            .find(|voice| voice.active && voice.id == id)
            .map(|voice| voice.phase)
    }

    fn steal_voice(&self, kind: VoiceKind) -> usize {
        let preferred = if kind == VoiceKind::Sfx {
            VoiceKind::Music
        } else {
            kind
        };
        self.voices
            .iter()
            .enumerate()
            .filter(|(_, voice)| voice.kind == preferred)
            .min_by_key(|(_, voice)| voice.age)
            .or_else(|| {
                self.voices
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, voice)| voice.age)
            })
            .map(|(index, _)| index)
            .unwrap_or(0)
    }
}

fn sanitize_output(output: &mut [f32]) {
    for sample in output {
        *sample = if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        };
    }
}

fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(kind: VoiceKind, pan: f32) -> VoiceSpec {
        VoiceSpec::new(kind, 220.0, 0.8, pan)
    }

    #[test]
    fn stereo_pan_routes_signal_to_the_expected_channel() {
        let mut mixer = StereoMixer::new(2, 1);
        mixer.start_voice(spec(VoiceKind::Sfx, -1.0));
        let mut output = vec![0.0; 32];
        mixer.mix(&mut output, 2, 48_000);
        assert!(output.chunks_exact(2).any(|frame| frame[0].abs() > 0.0));
        assert!(output.chunks_exact(2).all(|frame| frame[1] == 0.0));
    }

    #[test]
    fn phase_uses_sample_rate_not_callback_chunking() {
        let mut first = StereoMixer::new(1, 1);
        let mut second = StereoMixer::new(1, 1);
        let id = first.start_voice(VoiceSpec::new(VoiceKind::Music, 1.0, 0.5, 0.0));
        second.start_voice(VoiceSpec::new(VoiceKind::Music, 1.0, 0.5, 0.0));
        let mut small = vec![0.0; 128];
        let mut large = vec![0.0; 2048];
        for _ in 0..750 {
            first.mix(&mut small, 2, 48_000);
        }
        for _ in 0..750 {
            second.mix(&mut large[..128], 2, 48_000);
        }
        let first_phase = first.phase(id).unwrap();
        let second_phase = second.phase(VoiceId(1)).unwrap();
        assert!((first_phase - second_phase).abs() < 0.00001);
        assert!(
            first_phase < 0.01 || first_phase > TAU - 0.01,
            "unexpected phase after one second: {first_phase}"
        );
    }

    #[test]
    fn split_buses_match_combined_mix_and_preserve_pan_routing() {
        let mut combined = StereoMixer::new(2, 1);
        combined.start_voice(spec(VoiceKind::Music, -1.0));
        combined.start_voice(spec(VoiceKind::Sfx, 1.0));
        let mut split = combined.clone();
        let mut expected = vec![0.0; 128];
        let mut music = vec![0.0; 128];
        let mut sfx = vec![0.0; 128];
        combined.mix(&mut expected, 2, 48_000);
        split.mix_buses(&mut music, &mut sfx, 2, 48_000);
        for index in 0..expected.len() {
            assert!((expected[index] - (music[index] + sfx[index])).abs() < 0.00001);
        }
        assert!(music.chunks_exact(2).any(|frame| frame[0].abs() > 0.0));
        assert!(music.chunks_exact(2).all(|frame| frame[1] == 0.0));
        assert!(sfx.chunks_exact(2).any(|frame| frame[1].abs() > 0.0));
        assert!(sfx.chunks_exact(2).all(|frame| frame[0] == 0.0));
    }

    #[test]
    fn voice_limit_steals_oldest_music_for_sfx() {
        let mut mixer = StereoMixer::new(2, 4);
        mixer.start_voice(spec(VoiceKind::Music, 0.0));
        mixer.start_voice(spec(VoiceKind::Music, 0.0));
        let sfx = mixer.start_voice(spec(VoiceKind::Sfx, 0.0));
        assert_eq!(mixer.active_voices(), 2);
        assert_eq!(mixer.phase(sfx), Some(0.0));
        assert_eq!(mixer.phase(VoiceId(1)), None);
    }

    #[test]
    fn mute_and_stop_fade_to_silence_without_clipping() {
        let mut mixer = StereoMixer::new(1, 4);
        let id = mixer.start_voice(spec(VoiceKind::Sfx, 0.0));
        let mut output = vec![0.0; 64];
        mixer.mix(&mut output, 2, 48_000);
        mixer.set_muted(true);
        mixer.mix(&mut output, 2, 48_000);
        assert!(output.iter().all(|sample| *sample == 0.0));
        mixer.set_muted(false);
        mixer.stop_voice(id);
        for _ in 0..8 {
            mixer.mix(&mut output, 2, 48_000);
        }
        assert_eq!(mixer.active_voices(), 0);
        assert!(output.iter().all(|sample| sample.abs() <= 1.0));
    }

    #[test]
    fn underrun_is_silent_and_counted() {
        let mut mixer = StereoMixer::new(1, 4);
        let mut output = vec![1.0; 16];
        mixer.mix(&mut output, 2, 48_000);
        assert!(output.iter().all(|sample| *sample == 0.0));
        assert_eq!(mixer.underruns(), 1);
    }
}
