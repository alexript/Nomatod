//! Native CPAL output driven by bounded lock-free commands from the game thread.

use std::error::Error;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

use super::pcm_stream::{PcmConsumeOutcome, PcmFade, PcmStreamControl};
use super::recording::{
    DEFAULT_TAP_CAPACITY_SAMPLES, LiveTapRecorder, RecordedAudio, TapConsumers, TapProducers,
    TapSource, WavFormat, tap_rings,
};
use super::telemetry::{EngineTelemetry, OutputMetricsSnapshot, SignalSource};
use super::{
    AudioBus, AudioEffects, DelayParameters, DistortionParameters, EffectKind, FmNoteId, FmPatch,
    FmPreset, FmSynth, ReverbParameters, StereoMixer, VoiceId, VoiceSpec,
};

pub(crate) const SCRATCH_SAMPLES: usize = 8192;

#[doc(hidden)]
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum AudioCommand {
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
    StartFmPatch {
        id: FmNoteId,
        patch: FmPatch,
        frequency: f32,
        velocity: f32,
    },
    StopFm {
        id: FmNoteId,
    },
    MusicVolume(f32),
    SfxVolume(f32),
    Muted(bool),
    EffectSend {
        bus: AudioBus,
        effect: EffectKind,
        amount: f32,
    },
    EffectBypass {
        bus: AudioBus,
        effect: EffectKind,
        bypass: bool,
    },
    DelayParameters {
        bus: AudioBus,
        parameters: DelayParameters,
    },
    ReverbParameters {
        bus: AudioBus,
        parameters: ReverbParameters,
    },
    DistortionParameters {
        bus: AudioBus,
        parameters: DistortionParameters,
    },
    ClearPcm,
}

/// Active native output device configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioStreamInfo {
    /// Platform-reported device name.
    pub device_name: String,
    /// Stream sample rate in Hz.
    pub sample_rate: u32,
    /// Number of interleaved output channels.
    pub channels: u16,
    /// Requested fixed OS buffer size in frames, or zero when the default was requested.
    pub requested_buffer_size_frames: u32,
    /// Selected fixed OS buffer size in frames, or zero when the platform default is used.
    pub buffer_size_frames: u32,
}

/// Native stream, command queue, or device configuration failure.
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
            Self::QueueFull => write!(formatter, "audio queue is full"),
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

#[derive(Default)]
struct CallbackMetrics {
    budget_overruns: AtomicU64,
    max_block_ns: AtomicU64,
    last_block_ns: AtomicU64,
    last_budget_ns: AtomicU64,
    os_callbacks: AtomicU64,
    callback_samples_total: AtomicU64,
    callback_min_samples: AtomicU64,
    callback_max_samples: AtomicU64,
    callback_last_samples: AtomicU64,
    pcm_consumed_samples: AtomicU64,
    pcm_underrun_samples: AtomicU64,
    pcm_underrun_chunks: AtomicU64,
}

impl CallbackMetrics {
    fn snapshot(&self, stream_errors: u64) -> OutputMetricsSnapshot {
        OutputMetricsSnapshot {
            underrun_count: self.pcm_underrun_chunks.load(Ordering::Relaxed),
            stream_errors,
            render_block_ns: self.last_block_ns.load(Ordering::Relaxed),
            budget_ns: self.last_budget_ns.load(Ordering::Relaxed),
            budget_overruns: self.budget_overruns.load(Ordering::Relaxed),
        }
    }
}

/// Read-only OS callback block sizes, consumed PCM totals, and underrun zeros.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CallbackBlockStats {
    pub os_callbacks: u64,
    pub total_interleaved_samples: u64,
    pub min_samples: usize,
    pub max_samples: usize,
    pub last_samples: usize,
    pub mean_samples: f64,
    pub min_frames: usize,
    pub max_frames: usize,
    pub last_frames: usize,
    pub mean_frames: f64,
    pub min_block_ms: f64,
    pub max_block_ms: f64,
    pub mean_block_ms: f64,
    #[serde(default)]
    pub pcm_consumed_samples: u64,
    #[serde(default)]
    pub pcm_consumed_frames: u64,
    pub pcm_underrun_samples: u64,
    pub pcm_underrun_frames: u64,
    pub pcm_underrun_chunks: u64,
    pub pcm_rebuffer_count: u64,
}

/// Read-only summary of the default output device's supported and default buffer settings.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DefaultOutputConfigProbe {
    pub device_name: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub sample_format: String,
    pub supported_buffer_size_debug: String,
    pub default_stream_buffer_size_debug: String,
    pub supported_min_frames: Option<u32>,
    pub supported_max_frames: Option<u32>,
}

/// Queries the default output configuration without opening or starting a stream.
pub fn probe_default_output_config() -> Result<DefaultOutputConfigProbe, AudioError> {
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
    let config: cpal::StreamConfig = supported.clone().into();
    let (supported_min_frames, supported_max_frames) = match supported.buffer_size() {
        cpal::SupportedBufferSize::Range { min, max } => (Some(*min), Some(*max)),
        cpal::SupportedBufferSize::Unknown => (None, None),
    };
    Ok(DefaultOutputConfigProbe {
        device_name,
        sample_rate: config.sample_rate.0,
        channels: config.channels,
        sample_format: format!("{:?}", supported.sample_format()),
        supported_buffer_size_debug: format!("{:?}", supported.buffer_size()),
        default_stream_buffer_size_debug: format!("{:?}", config.buffer_size),
        supported_min_frames,
        supported_max_frames,
    })
}

/// Bounded queue and native device settings for an audio output stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioStreamOptions {
    pub max_voices: usize,
    pub command_capacity: usize,
    /// PCM ring capacity in interleaved samples.
    pub pcm_capacity_samples: usize,
    /// Requested prebuffer duration in frames at the active device sample rate.
    pub prebuffer_frames: usize,
    /// Requested steady-state fill level in frames at the active device sample rate.
    pub target_fill_frames: usize,
    /// Preferred fixed OS buffer size in frames; `None` uses the platform default.
    pub preferred_os_buffer_frames: Option<u32>,
    /// Keep the stream paused until the host explicitly resumes it.
    pub start_paused: bool,
}

impl Default for AudioStreamOptions {
    fn default() -> Self {
        Self {
            max_voices: 8,
            command_capacity: 64,
            pcm_capacity_samples: 65_536,
            prebuffer_frames: 7_200,
            target_fill_frames: 9_600,
            preferred_os_buffer_frames: Some(512),
            start_paused: false,
        }
    }
}

struct BuiltAudioStream {
    stream: cpal::Stream,
    producer: HeapProd<AudioCommand>,
    pcm_producer: HeapProd<f32>,
    tap_consumers: TapConsumers,
    callback_metrics: Arc<CallbackMetrics>,
    buffer_size_frames: u32,
}

/// Running native audio stream and its game-thread command producer.
pub struct AudioOutput {
    stream: cpal::Stream,
    producer: HeapProd<AudioCommand>,
    pcm_producer: HeapProd<f32>,
    info: AudioStreamInfo,
    errors: Arc<AtomicU64>,
    tap_consumers: Box<TapConsumers>,
    callback_metrics: Arc<CallbackMetrics>,
    telemetry: Option<Arc<EngineTelemetry>>,
    pcm_control: Arc<PcmStreamControl>,
    pcm_prebuffer_target_samples: usize,
    pcm_target_fill_samples: usize,
    next_voice_id: u16,
    next_fm_id: u16,
    paused: bool,
}

impl AudioOutput {
    /// Opens the default output device and starts its real-time mixing stream.
    pub fn new(max_voices: usize, queue_capacity: usize) -> Result<Self, AudioError> {
        Self::new_with_telemetry(max_voices, queue_capacity, None)
    }

    /// Opens native output with an optional shared telemetry collector attached to the callback.
    pub fn new_with_telemetry(
        max_voices: usize,
        queue_capacity: usize,
        telemetry: Option<Arc<EngineTelemetry>>,
    ) -> Result<Self, AudioError> {
        Self::new_with_options(
            AudioStreamOptions {
                max_voices,
                command_capacity: queue_capacity,
                ..AudioStreamOptions::default()
            },
            telemetry,
        )
    }

    /// Opens native output with bounded command/PCM queues and a preferred OS buffer size.
    pub fn new_with_options(
        options: AudioStreamOptions,
        telemetry: Option<Arc<EngineTelemetry>>,
    ) -> Result<Self, AudioError> {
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
        let channel_count = usize::from(channels.max(1));
        let pcm_capacity = options.pcm_capacity_samples.max(2);
        let pcm_prebuffer_target_samples =
            prebuffer_target_samples(options.prebuffer_frames, channel_count, pcm_capacity);
        let pcm_target_fill_samples =
            target_fill_samples(options.target_fill_frames, channel_count, pcm_capacity);
        let pcm_control = Arc::new(PcmStreamControl::new(
            pcm_capacity,
            channel_count,
            pcm_prebuffer_target_samples,
        ));
        let errors = Arc::new(AtomicU64::new(0));
        let built = match sample_format {
            cpal::SampleFormat::F32 => build_stream_with_fallback(
                &device,
                &config,
                &options,
                pcm_control.clone(),
                errors.clone(),
                telemetry.clone(),
                |sample| sample,
            )?,
            cpal::SampleFormat::I16 => build_stream_with_fallback(
                &device,
                &config,
                &options,
                pcm_control.clone(),
                errors.clone(),
                telemetry.clone(),
                to_i16,
            )?,
            cpal::SampleFormat::U16 => build_stream_with_fallback(
                &device,
                &config,
                &options,
                pcm_control.clone(),
                errors.clone(),
                telemetry.clone(),
                to_u16,
            )?,
            _ => return Err(AudioError::UnsupportedSampleFormat),
        };
        let BuiltAudioStream {
            stream,
            producer,
            pcm_producer,
            tap_consumers,
            callback_metrics,
            buffer_size_frames,
        } = built;
        if !options.start_paused {
            stream.play().map_err(AudioError::PlayStream)?;
        }
        Ok(Self {
            stream,
            producer,
            pcm_producer,
            info: AudioStreamInfo {
                device_name,
                sample_rate,
                channels,
                requested_buffer_size_frames: options.preferred_os_buffer_frames.unwrap_or(0),
                buffer_size_frames,
            },
            errors,
            tap_consumers: Box::new(tap_consumers),
            callback_metrics,
            telemetry,
            pcm_control,
            pcm_prebuffer_target_samples,
            pcm_target_fill_samples,
            next_voice_id: 0,
            next_fm_id: 0,
            paused: options.start_paused,
        })
    }

    /// Queues a simple oscillator voice and returns its generated handle.
    pub fn start_voice(&mut self, spec: VoiceSpec) -> Result<VoiceId, AudioError> {
        self.next_voice_id = self.next_voice_id.wrapping_add(1).max(1);
        let id = VoiceId(self.next_voice_id);
        self.send(AudioCommand::Start { id, spec })?;
        Ok(id)
    }

    /// Queues a fade-out and stop for a simple oscillator voice.
    pub fn stop_voice(&mut self, id: VoiceId) -> Result<(), AudioError> {
        self.send(AudioCommand::Stop { id })
    }

    /// Queues an FM note using a built-in preset and returns its generated handle.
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

    /// Queues an FM note using a custom patch and returns its generated handle.
    pub fn start_fm_patch(
        &mut self,
        patch: FmPatch,
        frequency: f32,
        velocity: f32,
    ) -> Result<FmNoteId, AudioError> {
        self.next_fm_id = self.next_fm_id.wrapping_add(1).max(1);
        let id = FmNoteId(self.next_fm_id);
        self.start_fm_patch_with_id(id, patch, frequency, velocity)?;
        Ok(id)
    }

    /// Queues a custom-patch FM note with a caller-provided handle.
    pub fn start_fm_patch_with_id(
        &mut self,
        id: FmNoteId,
        patch: FmPatch,
        frequency: f32,
        velocity: f32,
    ) -> Result<(), AudioError> {
        self.next_fm_id = self.next_fm_id.max(id.0);
        self.send(AudioCommand::StartFmPatch {
            id,
            patch,
            frequency,
            velocity,
        })
    }

    /// Queues note-off for an FM voice.
    pub fn stop_fm(&mut self, id: FmNoteId) -> Result<(), AudioError> {
        self.send(AudioCommand::StopFm { id })
    }

    /// Queues a normalized music-bus volume change.
    pub fn set_music_volume(&mut self, volume: f32) -> Result<(), AudioError> {
        self.send(AudioCommand::MusicVolume(volume))
    }

    /// Queues a normalized sound-effects-bus volume change.
    pub fn set_sfx_volume(&mut self, volume: f32) -> Result<(), AudioError> {
        self.send(AudioCommand::SfxVolume(volume))
    }

    /// Queues a global mute state change.
    pub fn set_muted(&mut self, muted: bool) -> Result<(), AudioError> {
        self.send(AudioCommand::Muted(muted))
    }

    /// Queues a delay, reverb, or distortion send-level change for a bus.
    pub fn set_effect_send(
        &mut self,
        bus: AudioBus,
        effect: EffectKind,
        amount: f32,
    ) -> Result<(), AudioError> {
        self.send(AudioCommand::EffectSend {
            bus,
            effect,
            amount,
        })
    }

    /// Queues an effect bypass state for a bus.
    pub fn set_effect_bypass(
        &mut self,
        bus: AudioBus,
        effect: EffectKind,
        bypass: bool,
    ) -> Result<(), AudioError> {
        self.send(AudioCommand::EffectBypass {
            bus,
            effect,
            bypass,
        })
    }

    /// Queues new delay parameters for a bus.
    pub fn set_delay_parameters(
        &mut self,
        bus: AudioBus,
        parameters: DelayParameters,
    ) -> Result<(), AudioError> {
        self.send(AudioCommand::DelayParameters { bus, parameters })
    }

    /// Queues new reverb parameters for a bus.
    pub fn set_reverb_parameters(
        &mut self,
        bus: AudioBus,
        parameters: ReverbParameters,
    ) -> Result<(), AudioError> {
        self.send(AudioCommand::ReverbParameters { bus, parameters })
    }

    /// Queues new distortion parameters for a bus.
    pub fn set_distortion_parameters(
        &mut self,
        bus: AudioBus,
        parameters: DistortionParameters,
    ) -> Result<(), AudioError> {
        self.send(AudioCommand::DistortionParameters { bus, parameters })
    }

    /// Queues the complete interleaved PCM slice or leaves the queue unchanged.
    pub fn queue_samples(&mut self, samples: &[f32]) -> Result<(), AudioError> {
        push_all_or_nothing(&mut self.pcm_producer, samples)
    }

    /// Requests an explicit PCM queue reset on the audio callback thread.
    pub fn clear_pcm_queue(&mut self) -> Result<(), AudioError> {
        self.send(AudioCommand::ClearPcm)
    }

    /// Returns PCM samples currently queued in the producer ring buffer.
    pub fn queued_samples(&self) -> usize {
        self.pcm_producer.occupied_len()
    }

    /// Returns free PCM queue space in interleaved samples.
    pub fn queue_vacant_samples(&self) -> usize {
        self.pcm_producer.vacant_len()
    }

    /// Capacity of the PCM producer queue in interleaved samples.
    pub fn queue_capacity_samples(&self) -> usize {
        self.pcm_producer.capacity().get()
    }

    /// Required start/resume fill level in interleaved samples, capped at one third of the ring.
    pub fn pcm_prebuffer_target_samples(&self) -> usize {
        self.pcm_prebuffer_target_samples
    }

    /// Requested steady-state fill level in interleaved samples, capped at ring capacity.
    pub fn pcm_target_fill_samples(&self) -> usize {
        self.pcm_target_fill_samples
    }

    /// Ratio of queued PCM samples to queue capacity in `0.0..=1.0`.
    pub fn queue_fill_ratio(&self) -> f32 {
        let capacity = self.queue_capacity_samples().max(1);
        (self.queued_samples() as f32 / capacity as f32).clamp(0.0, 1.0)
    }

    /// Pauses the native stream without discarding mixer state or queued PCM.
    pub fn pause(&mut self) -> Result<(), AudioError> {
        self.stream.pause().map_err(AudioError::PauseStream)?;
        self.pcm_control.request_resume_fade();
        self.paused = true;
        Ok(())
    }

    /// Resumes the native stream after a pause.
    pub fn resume(&mut self) -> Result<(), AudioError> {
        self.stream.play().map_err(AudioError::PlayStream)?;
        self.paused = false;
        Ok(())
    }

    /// Reports whether the native stream is paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Returns the active native device configuration.
    pub fn info(&self) -> &AudioStreamInfo {
        &self.info
    }

    /// Returns the number of errors reported by the real-time stream.
    pub fn stream_errors(&self) -> u64 {
        self.errors.load(Ordering::Relaxed)
    }

    /// Enables or disables lock-free live tap capture, clearing stale ring contents on toggle.
    pub fn set_tap_enabled(&mut self, enabled: bool) {
        self.tap_consumers.set_enabled(enabled);
    }

    pub fn is_tap_enabled(&self) -> bool {
        self.tap_consumers.is_enabled()
    }

    pub fn telemetry(&self) -> Option<&Arc<EngineTelemetry>> {
        self.telemetry.as_ref()
    }

    /// Enables or disables the attached engine telemetry collector.
    pub fn set_telemetry_enabled(&self, enabled: bool) {
        if let Some(tel) = &self.telemetry {
            tel.set_enabled(enabled);
        }
    }

    /// Live output metrics snapshot regardless of whether telemetry is attached.
    pub fn metrics_snapshot(&self) -> OutputMetricsSnapshot {
        self.callback_metrics.snapshot(self.stream_errors())
    }

    /// Drains captured tap samples from the lock-free ring into caller-owned storage.
    pub fn drain_tap(&mut self, source: TapSource, out: &mut Vec<f32>) -> usize {
        self.tap_consumers.drain_into(source, out)
    }

    /// Drains captured samples into a `RecordedAudio` buffer with device format metadata.
    pub fn drain_tap_audio(&mut self, source: TapSource) -> RecordedAudio {
        let mut samples = Vec::new();
        self.drain_tap(source, &mut samples);
        RecordedAudio::new(self.info.sample_rate, self.info.channels, samples)
    }

    pub fn tap_dropped_samples(&self, source: TapSource) -> u64 {
        self.tap_consumers.dropped(source)
    }

    /// Number of callback chunks whose synthesis/processing exceeded the audio block duration.
    pub fn callback_budget_overruns(&self) -> u64 {
        self.callback_metrics
            .budget_overruns
            .load(Ordering::Relaxed)
    }

    /// Maximum measured render time of one callback chunk in nanoseconds.
    pub fn max_callback_block_ns(&self) -> u64 {
        self.callback_metrics.max_block_ns.load(Ordering::Relaxed)
    }

    /// OS callback block size, consumed PCM, and underrun statistics accumulated since open.
    pub fn callback_block_stats(&self) -> CallbackBlockStats {
        let channels = usize::from(self.info.channels.max(1));
        let rate = f64::from(self.info.sample_rate.max(1));
        let count = self.callback_metrics.os_callbacks.load(Ordering::Relaxed);
        let total = self
            .callback_metrics
            .callback_samples_total
            .load(Ordering::Relaxed);
        let min_raw = self
            .callback_metrics
            .callback_min_samples
            .load(Ordering::Relaxed);
        let min_samples = if count == 0 {
            0
        } else {
            min_raw.min(total) as usize
        };
        let max_samples = self
            .callback_metrics
            .callback_max_samples
            .load(Ordering::Relaxed) as usize;
        let last_samples = self
            .callback_metrics
            .callback_last_samples
            .load(Ordering::Relaxed) as usize;
        let mean_samples = if count == 0 {
            0.0
        } else {
            total as f64 / count as f64
        };
        let underrun_samples = self
            .callback_metrics
            .pcm_underrun_samples
            .load(Ordering::Relaxed);
        let consumed_samples = self
            .callback_metrics
            .pcm_consumed_samples
            .load(Ordering::Relaxed);
        CallbackBlockStats {
            os_callbacks: count,
            total_interleaved_samples: total,
            min_samples,
            max_samples,
            last_samples,
            mean_samples,
            min_frames: min_samples / channels,
            max_frames: max_samples / channels,
            last_frames: last_samples / channels,
            mean_frames: mean_samples / channels as f64,
            min_block_ms: (min_samples / channels) as f64 * 1_000.0 / rate,
            max_block_ms: (max_samples / channels) as f64 * 1_000.0 / rate,
            mean_block_ms: mean_samples / channels as f64 * 1_000.0 / rate,
            pcm_consumed_samples: consumed_samples,
            pcm_consumed_frames: consumed_samples / channels as u64,
            pcm_underrun_samples: underrun_samples,
            pcm_underrun_frames: underrun_samples / channels as u64,
            pcm_underrun_chunks: self
                .callback_metrics
                .pcm_underrun_chunks
                .load(Ordering::Relaxed),
            pcm_rebuffer_count: self.pcm_control.rebuffer_count(),
        }
    }

    /// Capacity of the `AudioCommand` ring (distinct from the PCM ring capacity).
    pub fn command_queue_capacity(&self) -> usize {
        self.producer.capacity().get()
    }

    /// Captures live PCM from a tap source over `duration` (drained on the caller thread).
    pub fn record_tap_for(&mut self, source: TapSource, duration: Duration) -> RecordedAudio {
        <Self as LiveTapRecorder>::record_tap_for(self, source, duration)
    }

    /// Captures live PCM over `duration` and returns encoded WAV bytes on the caller thread.
    pub fn record_tap_wav(
        &mut self,
        source: TapSource,
        duration: Duration,
        format: WavFormat,
    ) -> Vec<u8> {
        <Self as LiveTapRecorder>::record_tap_wav(self, source, duration, format)
    }

    fn send(&mut self, command: AudioCommand) -> Result<(), AudioError> {
        self.producer
            .try_push(command)
            .map_err(|_| AudioError::QueueFull)
    }
}

pub(crate) fn push_all_or_nothing(
    producer: &mut HeapProd<f32>,
    samples: &[f32],
) -> Result<(), AudioError> {
    if producer.vacant_len() < samples.len() {
        return Err(AudioError::QueueFull);
    }
    let written = producer.push_slice(samples);
    debug_assert_eq!(written, samples.len());
    if written == samples.len() {
        Ok(())
    } else {
        Err(AudioError::QueueFull)
    }
}

fn align_samples(samples: usize, channels: usize) -> usize {
    samples / channels * channels
}

fn prebuffer_target_samples(frames: usize, channels: usize, capacity: usize) -> usize {
    align_samples(frames.saturating_mul(channels).min(capacity / 3), channels)
}

fn target_fill_samples(frames: usize, channels: usize, capacity: usize) -> usize {
    align_samples(frames.saturating_mul(channels).min(capacity), channels)
}

fn build_stream_with_fallback<T, F>(
    device: &cpal::Device,
    base_config: &cpal::StreamConfig,
    options: &AudioStreamOptions,
    pcm_control: Arc<PcmStreamControl>,
    errors: Arc<AtomicU64>,
    telemetry: Option<Arc<EngineTelemetry>>,
    convert: F,
) -> Result<BuiltAudioStream, AudioError>
where
    T: cpal::SizedSample + Send + 'static,
    F: Fn(f32) -> T + Copy + Send + 'static,
{
    let preferred = options
        .preferred_os_buffer_frames
        .filter(|frames| *frames > 0);
    let attempts = if preferred.is_some() { 2 } else { 1 };
    let mut last_error = None;
    for attempt in 0..attempts {
        let requested_frames = if attempt == 0 { preferred } else { None };
        let mut config = base_config.clone();
        config.buffer_size = requested_frames.map_or(cpal::BufferSize::Default, |frames| {
            cpal::BufferSize::Fixed(frames)
        });
        let ring = HeapRb::new(options.command_capacity.max(2));
        let (producer, consumer) = ring.split();
        let pcm_ring = HeapRb::new(options.pcm_capacity_samples.max(2));
        let (pcm_producer, pcm_consumer) = pcm_ring.split();
        let mixer = StereoMixer::new(options.max_voices, 64);
        let (tap_producers, tap_consumers) = tap_rings(DEFAULT_TAP_CAPACITY_SAMPLES);
        let callback_metrics = Arc::new(CallbackMetrics {
            budget_overruns: AtomicU64::new(0),
            max_block_ns: AtomicU64::new(0),
            last_block_ns: AtomicU64::new(0),
            last_budget_ns: AtomicU64::new(0),
            os_callbacks: AtomicU64::new(0),
            callback_samples_total: AtomicU64::new(0),
            callback_min_samples: AtomicU64::new(u64::MAX),
            callback_max_samples: AtomicU64::new(0),
            callback_last_samples: AtomicU64::new(0),
            pcm_consumed_samples: AtomicU64::new(0),
            pcm_underrun_samples: AtomicU64::new(0),
            pcm_underrun_chunks: AtomicU64::new(0),
        });
        match build_stream(
            device,
            &config,
            consumer,
            pcm_consumer,
            pcm_control.clone(),
            mixer,
            options.max_voices,
            errors.clone(),
            tap_producers,
            callback_metrics.clone(),
            telemetry.clone(),
            convert,
        ) {
            Ok(stream) => {
                return Ok(BuiltAudioStream {
                    stream,
                    producer,
                    pcm_producer,
                    tap_consumers,
                    callback_metrics,
                    buffer_size_frames: requested_frames.unwrap_or(0),
                });
            }
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error.unwrap_or(AudioError::UnsupportedSampleFormat))
}

impl LiveTapRecorder for AudioOutput {
    fn set_tap_enabled(&mut self, enabled: bool) {
        AudioOutput::set_tap_enabled(self, enabled);
    }

    fn is_tap_enabled(&self) -> bool {
        AudioOutput::is_tap_enabled(self)
    }

    fn drain_tap(&mut self, source: TapSource, out: &mut Vec<f32>) -> usize {
        AudioOutput::drain_tap(self, source, out)
    }

    fn tap_sample_rate(&self) -> u32 {
        self.info.sample_rate
    }

    fn tap_channels(&self) -> u16 {
        self.info.channels
    }

    fn tap_dropped_samples(&self, source: TapSource) -> u64 {
        AudioOutput::tap_dropped_samples(self, source)
    }

    fn callback_budget_overruns(&self) -> u64 {
        AudioOutput::callback_budget_overruns(self)
    }

    fn stream_errors(&self) -> u64 {
        AudioOutput::stream_errors(self)
    }
}

#[allow(clippy::too_many_arguments)]
fn build_stream<T, F>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut consumer: HeapCons<AudioCommand>,
    mut pcm_consumer: HeapCons<f32>,
    pcm_control: Arc<PcmStreamControl>,
    mut mixer: StereoMixer,
    max_voices: usize,
    errors: Arc<AtomicU64>,
    tap_producers: TapProducers,
    callback_metrics: Arc<CallbackMetrics>,
    telemetry: Option<Arc<EngineTelemetry>>,
    convert: F,
) -> Result<cpal::Stream, AudioError>
where
    T: cpal::SizedSample + Send + 'static,
    F: Fn(f32) -> T + Send + 'static,
{
    let sample_rate = config.sample_rate.0;
    let channels = usize::from(config.channels);
    let mut synth = FmSynth::new(max_voices, sample_rate);
    let mut sfx_synth = FmSynth::new(max_voices, sample_rate);
    let mut effects = AudioEffects::new(sample_rate);
    let mut tap_producers = tap_producers;
    let mut scratch = vec![0.0_f32; SCRATCH_SAMPLES];
    let mut music = vec![0.0_f32; SCRATCH_SAMPLES];
    let mut sfx = vec![0.0_f32; SCRATCH_SAMPLES];
    let mut pcm_scratch = vec![0.0_f32; SCRATCH_SAMPLES];
    let mut pcm_fade = PcmFade::new(sample_rate);
    let stream_errors = errors.clone();
    device
        .build_output_stream(
            config,
            move |output: &mut [T], _| {
                let os_samples = output.len() as u64;
                callback_metrics
                    .os_callbacks
                    .fetch_add(1, Ordering::Relaxed);
                callback_metrics
                    .callback_samples_total
                    .fetch_add(os_samples, Ordering::Relaxed);
                callback_metrics
                    .callback_min_samples
                    .fetch_min(os_samples, Ordering::Relaxed);
                callback_metrics
                    .callback_max_samples
                    .fetch_max(os_samples, Ordering::Relaxed);
                callback_metrics
                    .callback_last_samples
                    .store(os_samples, Ordering::Relaxed);
                drain_commands(
                    &mut mixer,
                    &mut synth,
                    &mut sfx_synth,
                    &mut effects,
                    &mut consumer,
                    &mut pcm_consumer,
                );
                for chunk in output.chunks_mut(SCRATCH_SAMPLES) {
                    let started = Instant::now();
                    let length = chunk.len();
                    mixer.mix_buses(
                        &mut music[..length],
                        &mut sfx[..length],
                        channels,
                        sample_rate,
                    );
                    let pcm_outcome = mix_pcm_block(
                        &pcm_control,
                        &mut pcm_consumer,
                        &mut music[..length],
                        &mut pcm_scratch[..length],
                        channels,
                        &mut pcm_fade,
                    );
                    callback_metrics
                        .pcm_consumed_samples
                        .fetch_add(pcm_outcome.read_samples as u64, Ordering::Relaxed);
                    if pcm_outcome.underrun_samples > 0 {
                        callback_metrics
                            .pcm_underrun_samples
                            .fetch_add(pcm_outcome.underrun_samples as u64, Ordering::Relaxed);
                        callback_metrics
                            .pcm_underrun_chunks
                            .fetch_add(1, Ordering::Relaxed);
                    }
                    synth.mix_into_interleaved(&mut music[..length], channels);
                    sfx_synth.mix_into_interleaved(&mut sfx[..length], channels);
                    effects.process_bus(AudioBus::Music, &mut music[..length], channels);
                    effects.process_bus(AudioBus::Sfx, &mut sfx[..length], channels);
                    for (index, destination) in chunk.iter_mut().enumerate() {
                        let sample = music[index] + sfx[index];
                        scratch[index] = if sample.is_finite() {
                            sample.clamp(-1.0, 1.0)
                        } else {
                            0.0
                        };
                        *destination = convert(scratch[index]);
                    }
                    tap_producers.push_block(&scratch[..length], &music[..length], &sfx[..length]);
                    let elapsed_ns = started.elapsed().as_nanos() as u64;
                    let frames = (length / channels.max(1)).max(1) as u64;
                    let budget_ns =
                        frames.saturating_mul(1_000_000_000) / u64::from(sample_rate.max(1));
                    callback_metrics
                        .max_block_ns
                        .fetch_max(elapsed_ns, Ordering::Relaxed);
                    callback_metrics
                        .last_block_ns
                        .store(elapsed_ns, Ordering::Relaxed);
                    callback_metrics
                        .last_budget_ns
                        .store(budget_ns, Ordering::Relaxed);
                    if elapsed_ns > budget_ns {
                        callback_metrics
                            .budget_overruns
                            .fetch_add(1, Ordering::Relaxed);
                    }
                    if let Some(tel) = telemetry.as_deref().filter(|tel| tel.is_enabled()) {
                        tel.taps
                            .producer(SignalSource::Master)
                            .push_pcm(&scratch[..length]);
                        tel.taps
                            .producer(SignalSource::MusicBus)
                            .push_pcm(&music[..length]);
                        tel.taps
                            .producer(SignalSource::SfxBus)
                            .push_pcm(&sfx[..length]);
                        let overruns = callback_metrics.budget_overruns.load(Ordering::Relaxed);
                        let underruns =
                            callback_metrics.pcm_underrun_chunks.load(Ordering::Relaxed);
                        tel.metrics.publish(&OutputMetricsSnapshot {
                            underrun_count: underruns,
                            stream_errors: errors.load(Ordering::Relaxed),
                            render_block_ns: elapsed_ns,
                            budget_ns,
                            budget_overruns: overruns,
                        });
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

fn mix_pcm_block(
    control: &PcmStreamControl,
    consumer: &mut HeapCons<f32>,
    music: &mut [f32],
    scratch: &mut [f32],
    channels: usize,
    fade: &mut PcmFade,
) -> PcmConsumeOutcome {
    let outcome = control.consume(consumer, scratch);
    fade.apply(scratch, channels, outcome);
    for (music_sample, pcm_sample) in music.iter_mut().zip(scratch.iter()) {
        *music_sample += *pcm_sample;
    }
    outcome
}

pub(crate) fn drain_pcm(consumer: &mut HeapCons<f32>, output: &mut [f32]) -> usize {
    super::pcm_stream::drain_pcm(consumer, output)
}

#[doc(hidden)]
pub fn drain_commands(
    mixer: &mut StereoMixer,
    synth: &mut FmSynth,
    sfx_synth: &mut FmSynth,
    effects: &mut AudioEffects,
    consumer: &mut HeapCons<AudioCommand>,
    pcm_consumer: &mut HeapCons<f32>,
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
            AudioCommand::StartFmPatch {
                id,
                patch,
                frequency,
                velocity,
            } => {
                sfx_synth.note_on_with_role(id, super::VoiceKind::Sfx, patch, frequency, velocity);
            }
            AudioCommand::StopFm { id } => {
                synth.note_off(id);
                sfx_synth.note_off(id);
            }
            AudioCommand::MusicVolume(volume) => mixer.set_music_volume(volume),
            AudioCommand::SfxVolume(volume) => mixer.set_sfx_volume(volume),
            AudioCommand::Muted(muted) => mixer.set_muted(muted),
            AudioCommand::EffectSend {
                bus,
                effect,
                amount,
            } => effects.set_send(bus, effect, amount),
            AudioCommand::EffectBypass {
                bus,
                effect,
                bypass,
            } => effects.set_bypass(bus, effect, bypass),
            AudioCommand::DelayParameters { bus, parameters } => {
                effects.set_delay_parameters(bus, parameters);
            }
            AudioCommand::ReverbParameters { bus, parameters } => {
                effects.set_reverb_parameters(bus, parameters);
            }
            AudioCommand::DistortionParameters { bus, parameters } => {
                effects.set_distortion_parameters(bus, parameters);
            }
            AudioCommand::ClearPcm => {
                pcm_consumer.clear();
            }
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
        let mut sfx_synth = FmSynth::new(2, 48_000);
        let mut effects = AudioEffects::new(48_000);
        let pcm_ring = HeapRb::new(8);
        let (_pcm_producer, mut pcm_consumer) = pcm_ring.split();
        let id = VoiceId(42);
        producer
            .try_push(AudioCommand::Start {
                id,
                spec: VoiceSpec::new(VoiceKind::Music, 220.0, 0.5, 0.0),
            })
            .unwrap();
        drain_commands(
            &mut mixer,
            &mut synth,
            &mut sfx_synth,
            &mut effects,
            &mut consumer,
            &mut pcm_consumer,
        );
        assert_eq!(mixer.phase(id), Some(0.0));
        producer
            .try_push(AudioCommand::EffectSend {
                bus: AudioBus::Music,
                effect: EffectKind::Delay,
                amount: 0.75,
            })
            .unwrap();
        drain_commands(
            &mut mixer,
            &mut synth,
            &mut sfx_synth,
            &mut effects,
            &mut consumer,
            &mut pcm_consumer,
        );
        assert_eq!(effects.sends(AudioBus::Music).delay, 0.75);
        assert_eq!(effects.sends(AudioBus::Sfx).delay, 0.0);
        producer
            .try_push(AudioCommand::StartFmPatch {
                id: FmNoteId(42),
                patch: FmPatch::bell(),
                frequency: 440.0,
                velocity: 0.5,
            })
            .unwrap();
        drain_commands(
            &mut mixer,
            &mut synth,
            &mut sfx_synth,
            &mut effects,
            &mut consumer,
            &mut pcm_consumer,
        );
        assert_eq!(sfx_synth.note_frequency(FmNoteId(42)), Some(440.0));
        assert_eq!(synth.note_frequency(FmNoteId(42)), None);
        producer.try_push(AudioCommand::Stop { id }).unwrap();
        drain_commands(
            &mut mixer,
            &mut synth,
            &mut sfx_synth,
            &mut effects,
            &mut consumer,
            &mut pcm_consumer,
        );
        let mut output = [0.0; 32];
        for _ in 0..4 {
            mixer.mix(&mut output, 2, 48_000);
        }
        assert_eq!(mixer.active_voices(), 0);
    }

    #[test]
    fn pcm_samples_preserve_order_and_silence_underrun() {
        let ring = HeapRb::new(8);
        let (mut producer, mut consumer) = ring.split();
        assert_eq!(producer.push_slice(&[0.1, 0.2, 0.3]), 3);
        let mut output = [0.0; 5];
        drain_pcm(&mut consumer, &mut output);
        assert_eq!(output, [0.1, 0.2, 0.3, 0.0, 0.0]);
    }

    #[test]
    fn pcm_push_is_all_or_nothing_when_space_is_insufficient() {
        let ring = HeapRb::new(8);
        let (mut producer, mut consumer) = ring.split();
        assert_eq!(producer.push_slice(&[0.1, 0.2, 0.3, 0.4]), 4);
        let occupied_before = producer.occupied_len();

        assert!(matches!(
            push_all_or_nothing(&mut producer, &[0.5, 0.6, 0.7, 0.8, 0.9]),
            Err(AudioError::QueueFull)
        ));
        assert_eq!(producer.occupied_len(), occupied_before);

        let mut output = [0.0; 4];
        assert_eq!(consumer.pop_slice(&mut output), 4);
        assert_eq!(output, [0.1, 0.2, 0.3, 0.4]);
    }

    #[test]
    fn pcm_push_writes_the_complete_slice_in_order() {
        let ring = HeapRb::new(8);
        let (mut producer, mut consumer) = ring.split();
        push_all_or_nothing(&mut producer, &[0.1, 0.2]).unwrap();
        push_all_or_nothing(&mut producer, &[0.3, 0.4, 0.5]).unwrap();

        let mut output = [0.0; 5];
        assert_eq!(consumer.pop_slice(&mut output), 5);
        assert_eq!(output, [0.1, 0.2, 0.3, 0.4, 0.5]);
    }

    #[test]
    fn stream_options_and_pcm_targets_have_stable_units_and_limits() {
        let options = AudioStreamOptions::default();
        assert_eq!(options.pcm_capacity_samples, 65_536);
        assert_eq!(options.prebuffer_frames, 7_200);
        assert_eq!(options.target_fill_frames, 9_600);
        assert_eq!(options.preferred_os_buffer_frames, Some(512));
        assert_eq!(prebuffer_target_samples(7_200, 2, 65_536), 14_400);
        assert_eq!(target_fill_samples(9_600, 2, 65_536), 19_200);
        assert_eq!(prebuffer_target_samples(7_200, 2, 12_000), 4_000);
        assert_eq!(target_fill_samples(9_600, 2, 12_000), 12_000);
        assert_eq!(prebuffer_target_samples(7_200, 2, 10), 2);
    }

    #[test]
    fn clear_pcm_discards_stale_audio_before_new_samples() {
        let ring = HeapRb::new(4);
        let (mut producer, mut consumer) = ring.split();
        let mut mixer = StereoMixer::new(2, 2);
        let mut synth = FmSynth::new(2, 48_000);
        let mut sfx_synth = FmSynth::new(2, 48_000);
        let mut effects = AudioEffects::new(48_000);
        let command_ring = HeapRb::new(1);
        let (mut commands, mut command_consumer) = command_ring.split();
        producer.push_slice(&[0.1, 0.2]);
        commands.try_push(AudioCommand::ClearPcm).unwrap();
        drain_commands(
            &mut mixer,
            &mut synth,
            &mut sfx_synth,
            &mut effects,
            &mut command_consumer,
            &mut consumer,
        );
        producer.push_slice(&[0.3, 0.4]);
        let mut output = [0.0; 2];
        drain_pcm(&mut consumer, &mut output);
        assert_eq!(output, [0.3, 0.4]);
    }

    #[test]
    fn pcm_is_added_without_erasing_existing_music() {
        let control = PcmStreamControl::new(8, 2, 4);
        let ring = HeapRb::new(8);
        let (mut producer, mut consumer) = ring.split();
        producer.push_slice(&[0.25; 4]);
        let mut music = [1.0; 4];
        let mut scratch = [0.0; 4];
        let mut fade = PcmFade::new(48_000);

        let outcome = mix_pcm_block(
            &control,
            &mut consumer,
            &mut music,
            &mut scratch,
            2,
            &mut fade,
        );
        assert_eq!(outcome.read_samples, 4);
        assert_eq!(outcome.underrun_samples, 0);
        assert_eq!(&music[..2], &[1.0, 1.0]);
        assert!(music[2] > 1.0 && music[3] > 1.0);
    }

    #[test]
    fn output_metrics_separate_pcm_underruns_from_cpu_overruns() {
        let metrics = CallbackMetrics::default();
        metrics.budget_overruns.store(7, Ordering::Relaxed);
        metrics.max_block_ns.store(999, Ordering::Relaxed);
        metrics.last_block_ns.store(123, Ordering::Relaxed);
        metrics.last_budget_ns.store(456, Ordering::Relaxed);
        metrics.pcm_underrun_chunks.store(3, Ordering::Relaxed);

        let snapshot = metrics.snapshot(2);
        assert_eq!(snapshot.underrun_count, 3);
        assert_eq!(snapshot.stream_errors, 2);
        assert_eq!(snapshot.render_block_ns, 123);
        assert_eq!(snapshot.budget_ns, 456);
        assert_eq!(snapshot.budget_overruns, 7);
        assert_eq!(metrics.max_block_ns.load(Ordering::Relaxed), 999);
    }

    #[test]
    fn integer_conversion_is_bounded() {
        assert_eq!(to_i16(2.0), i16::MAX);
        assert_eq!(to_i16(-2.0), -i16::MAX);
        assert_eq!(to_u16(2.0), u16::MAX);
        assert_eq!(to_u16(-2.0), 0);
    }
}
