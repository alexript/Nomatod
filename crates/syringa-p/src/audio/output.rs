use std::error::Error;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ringbuf::traits::{Consumer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

use super::{FmNoteId, FmPreset, FmSynth, StereoMixer, VoiceId, VoiceSpec};

const SCRATCH_SAMPLES: usize = 8192;

#[derive(Debug, Clone, Copy)]
enum AudioCommand {
    Start {
        id: VoiceId,
        spec: VoiceSpec,
    },
    Stop {
        id: VoiceId,
    },
    StartFm {
        id: FmNoteId,
        preset: FmPreset,
        frequency: f32,
        velocity: f32,
    },
    StopFm {
        id: FmNoteId,
    },
    MusicVolume(f32),
    SfxVolume(f32),
    Muted(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioStreamInfo {
    pub device_name: String,
    pub sample_rate: u32,
    pub channels: u16,
}

#[derive(Debug)]
pub enum AudioError {
    NoOutputDevice,
    DefaultConfig(cpal::DefaultStreamConfigError),
    BuildStream(cpal::BuildStreamError),
    PlayStream(cpal::PlayStreamError),
    PauseStream(cpal::PauseStreamError),
    UnsupportedSampleFormat,
    QueueFull,
}

impl fmt::Display for AudioError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoOutputDevice => write!(formatter, "no default audio output device"),
            Self::DefaultConfig(error) => {
                write!(formatter, "audio output configuration failed: {error}")
            }
            Self::BuildStream(error) => write!(formatter, "audio stream creation failed: {error}"),
            Self::PlayStream(error) => write!(formatter, "audio stream play failed: {error}"),
            Self::PauseStream(error) => write!(formatter, "audio stream pause failed: {error}"),
            Self::UnsupportedSampleFormat => write!(formatter, "unsupported audio sample format"),
            Self::QueueFull => write!(formatter, "audio command queue is full"),
        }
    }
}

impl Error for AudioError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::DefaultConfig(error) => Some(error),
            Self::BuildStream(error) => Some(error),
            Self::PlayStream(error) => Some(error),
            Self::PauseStream(error) => Some(error),
            _ => None,
        }
    }
}

pub struct AudioOutput {
    stream: cpal::Stream,
    producer: HeapProd<AudioCommand>,
    info: AudioStreamInfo,
    errors: Arc<AtomicU64>,
    next_voice_id: u16,
    next_fm_id: u16,
    paused: bool,
}

impl AudioOutput {
    pub fn new(max_voices: usize, queue_capacity: usize) -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or(AudioError::NoOutputDevice)?;
        let device_name = device
            .name()
            .unwrap_or_else(|_| "unknown output".to_owned());
        let supported = device
            .default_output_config()
            .map_err(AudioError::DefaultConfig)?;
        let sample_format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let sample_rate = config.sample_rate.0;
        let channels = config.channels;
        let ring = HeapRb::new(queue_capacity.max(2));
        let (producer, consumer) = ring.split();
        let errors = Arc::new(AtomicU64::new(0));
        let mixer = StereoMixer::new(max_voices, 64);
        let stream = match sample_format {
            cpal::SampleFormat::F32 => build_stream(
                &device,
                &config,
                consumer,
                mixer,
                max_voices,
                errors.clone(),
                |sample| sample,
            )?,
            cpal::SampleFormat::I16 => build_stream(
                &device,
                &config,
                consumer,
                mixer,
                max_voices,
                errors.clone(),
                to_i16,
            )?,
            cpal::SampleFormat::U16 => build_stream(
                &device,
                &config,
                consumer,
                mixer,
                max_voices,
                errors.clone(),
                to_u16,
            )?,
            _ => return Err(AudioError::UnsupportedSampleFormat),
        };
        stream.play().map_err(AudioError::PlayStream)?;
        Ok(Self {
            stream,
            producer,
            info: AudioStreamInfo {
                device_name,
                sample_rate,
                channels,
            },
            errors,
            next_voice_id: 0,
            next_fm_id: 0,
            paused: false,
        })
    }

    pub fn start_voice(&mut self, spec: VoiceSpec) -> Result<VoiceId, AudioError> {
        self.next_voice_id = self.next_voice_id.wrapping_add(1).max(1);
        let id = VoiceId(self.next_voice_id);
        self.send(AudioCommand::Start { id, spec })?;
        Ok(id)
    }

    pub fn stop_voice(&mut self, id: VoiceId) -> Result<(), AudioError> {
        self.send(AudioCommand::Stop { id })
    }

    pub fn start_fm(
        &mut self,
        preset: FmPreset,
        frequency: f32,
        velocity: f32,
    ) -> Result<FmNoteId, AudioError> {
        self.next_fm_id = self.next_fm_id.wrapping_add(1).max(1);
        let id = FmNoteId(self.next_fm_id);
        self.send(AudioCommand::StartFm {
            id,
            preset,
            frequency,
            velocity,
        })?;
        Ok(id)
    }

    pub fn stop_fm(&mut self, id: FmNoteId) -> Result<(), AudioError> {
        self.send(AudioCommand::StopFm { id })
    }

    pub fn set_music_volume(&mut self, volume: f32) -> Result<(), AudioError> {
        self.send(AudioCommand::MusicVolume(volume))
    }

    pub fn set_sfx_volume(&mut self, volume: f32) -> Result<(), AudioError> {
        self.send(AudioCommand::SfxVolume(volume))
    }

    pub fn set_muted(&mut self, muted: bool) -> Result<(), AudioError> {
        self.send(AudioCommand::Muted(muted))
    }

    pub fn pause(&mut self) -> Result<(), AudioError> {
        self.stream.pause().map_err(AudioError::PauseStream)?;
        self.paused = true;
        Ok(())
    }

    pub fn resume(&mut self) -> Result<(), AudioError> {
        self.stream.play().map_err(AudioError::PlayStream)?;
        self.paused = false;
        Ok(())
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn info(&self) -> &AudioStreamInfo {
        &self.info
    }

    pub fn stream_errors(&self) -> u64 {
        self.errors.load(Ordering::Relaxed)
    }

    fn send(&mut self, command: AudioCommand) -> Result<(), AudioError> {
        self.producer
            .try_push(command)
            .map_err(|_| AudioError::QueueFull)
    }
}

fn build_stream<T, F>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut consumer: HeapCons<AudioCommand>,
    mut mixer: StereoMixer,
    max_voices: usize,
    errors: Arc<AtomicU64>,
    convert: F,
) -> Result<cpal::Stream, AudioError>
where
    T: cpal::SizedSample + Send + 'static,
    F: Fn(f32) -> T + Send + 'static,
{
    let sample_rate = config.sample_rate.0;
    let channels = usize::from(config.channels);
    let mut synth = FmSynth::new(max_voices, sample_rate);
    let mut scratch = vec![0.0_f32; SCRATCH_SAMPLES];
    let stream_errors = errors.clone();
    device
        .build_output_stream(
            config,
            move |output: &mut [T], _| {
                drain_commands(&mut mixer, &mut synth, &mut consumer);
                for chunk in output.chunks_mut(SCRATCH_SAMPLES) {
                    let length = chunk.len();
                    mixer.mix(&mut scratch[..length], channels, sample_rate);
                    synth.mix_into(&mut scratch[..length]);
                    for (destination, sample) in chunk.iter_mut().zip(scratch[..length].iter()) {
                        *destination = convert(*sample);
                    }
                }
            },
            move |_| {
                stream_errors.fetch_add(1, Ordering::Relaxed);
            },
            None,
        )
        .map_err(AudioError::BuildStream)
}

fn drain_commands(
    mixer: &mut StereoMixer,
    synth: &mut FmSynth,
    consumer: &mut HeapCons<AudioCommand>,
) {
    while let Some(command) = consumer.try_pop() {
        match command {
            AudioCommand::Start { id, spec } => mixer.start_voice_with_id(id, spec),
            AudioCommand::Stop { id } => mixer.stop_voice(id),
            AudioCommand::StartFm {
                id,
                preset,
                frequency,
                velocity,
            } => {
                synth.note_on_with_id(id, preset.patch(), frequency, velocity);
            }
            AudioCommand::StopFm { id } => synth.note_off(id),
            AudioCommand::MusicVolume(volume) => mixer.set_music_volume(volume),
            AudioCommand::SfxVolume(volume) => mixer.set_sfx_volume(volume),
            AudioCommand::Muted(muted) => mixer.set_muted(muted),
        }
    }
}

fn to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16
}

fn to_u16(sample: f32) -> u16 {
    ((sample.clamp(-1.0, 1.0) * 0.5 + 0.5) * f32::from(u16::MAX)).round() as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::VoiceKind;

    #[test]
    fn commands_are_applied_without_allocating_mixer_storage() {
        let ring = HeapRb::new(4);
        let (mut producer, mut consumer) = ring.split();
        let mut mixer = StereoMixer::new(2, 2);
        let mut synth = FmSynth::new(2, 48_000);
        let id = VoiceId(42);
        producer
            .try_push(AudioCommand::Start {
                id,
                spec: VoiceSpec::new(VoiceKind::Music, 220.0, 0.5, 0.0),
            })
            .unwrap();
        drain_commands(&mut mixer, &mut synth, &mut consumer);
        assert_eq!(mixer.phase(id), Some(0.0));
        producer.try_push(AudioCommand::Stop { id }).unwrap();
        drain_commands(&mut mixer, &mut synth, &mut consumer);
        let mut output = [0.0; 32];
        for _ in 0..4 {
            mixer.mix(&mut output, 2, 48_000);
        }
        assert_eq!(mixer.active_voices(), 0);
    }

    #[test]
    fn integer_conversion_is_bounded() {
        assert_eq!(to_i16(2.0), i16::MAX);
        assert_eq!(to_i16(-2.0), -i16::MAX);
        assert_eq!(to_u16(2.0), u16::MAX);
        assert_eq!(to_u16(-2.0), 0);
    }
}
