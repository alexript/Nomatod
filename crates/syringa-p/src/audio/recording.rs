//! Deterministic offline stereo rendering, WAV encoding/decoding, and lock-free live taps.
//!
//! Audio callback code only pushes samples into preallocated `ringbuf` SPSC queues via
//! non-blocking `push_slice`. Allocations for `Vec` and file I/O happen exclusively on
//! the caller's thread.

use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use ringbuf::traits::{Consumer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};
use serde::{Deserialize, Serialize};

use super::{FmSynth, Sequencer};

/// Default capacity of each live tap ring in samples (~5.4 seconds of 48 kHz stereo).
pub const DEFAULT_TAP_CAPACITY_SAMPLES: usize = 262_144;
/// Directory under Cargo's ignored `target/` used for diagnostic WAV exports.
pub const DIAGNOSTICS_OUTPUT_DIR: &str = "target/audio-diagnostics";

/// Source of live PCM tap recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapSource {
    Master,
    MusicBus,
    SfxBus,
}

impl TapSource {
    pub(crate) const ALL: [Self; 3] = [Self::Master, Self::MusicBus, Self::SfxBus];

    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Master => 0,
            Self::MusicBus => 1,
            Self::SfxBus => 2,
        }
    }
}

/// WAV sample encoding supported by the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavFormat {
    /// 16-bit signed integer PCM (`audio_format = 1`).
    Pcm16,
    /// 32-bit IEEE float (`audio_format = 3`) with `fact` chunk.
    Float32,
}

/// Error returned by WAV byte parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavError(pub String);

impl fmt::Display for WavError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "WAV parse error: {}", self.0)
    }
}

impl Error for WavError {}

/// Interleaved stereo (or N-channel) floating-point sample buffer.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedAudio {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}

impl RecordedAudio {
    pub fn new(sample_rate: u32, channels: u16, samples: Vec<f32>) -> Self {
        Self {
            sample_rate: sample_rate.max(1),
            channels: channels.max(1),
            samples,
        }
    }

    pub fn frames(&self) -> usize {
        self.samples.len() / usize::from(self.channels.max(1))
    }

    pub fn duration_seconds(&self) -> f64 {
        self.frames() as f64 / f64::from(self.sample_rate.max(1))
    }

    pub fn peak(&self) -> f32 {
        self.samples.iter().fold(0.0_f32, |peak, sample| {
            peak.max(finite_sample(*sample).abs())
        })
    }

    pub fn is_silent(&self) -> bool {
        self.peak() <= 0.000_001
    }

    /// Encodes standard RIFF/WAVE bytes (`fmt ` + `fact` for float + `data`).
    pub fn to_wav_bytes(&self, format: WavFormat) -> Vec<u8> {
        let channels = self.channels.max(1);
        let sample_rate = self.sample_rate.max(1);
        let bits_per_sample: u16 = match format {
            WavFormat::Pcm16 => 16,
            WavFormat::Float32 => 32,
        };
        let block_align = channels * (bits_per_sample / 8);
        let byte_rate = sample_rate * u32::from(block_align);
        let data_len = (self.samples.len() * usize::from(bits_per_sample / 8)) as u32;
        let has_fact = matches!(format, WavFormat::Float32);
        let fmt_chunk_size: u32 = 16;
        let fact_size: u32 = if has_fact { 8 + 4 } else { 0 };
        let riff_payload = 4 + (8 + fmt_chunk_size) + fact_size + (8 + data_len);

        let mut bytes = Vec::with_capacity((8 + riff_payload) as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&riff_payload.to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&fmt_chunk_size.to_le_bytes());
        let tag: u16 = match format {
            WavFormat::Pcm16 => 1,
            WavFormat::Float32 => 3,
        };
        bytes.extend_from_slice(&tag.to_le_bytes());
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&byte_rate.to_le_bytes());
        bytes.extend_from_slice(&block_align.to_le_bytes());
        bytes.extend_from_slice(&bits_per_sample.to_le_bytes());
        if has_fact {
            bytes.extend_from_slice(b"fact");
            bytes.extend_from_slice(&4_u32.to_le_bytes());
            bytes.extend_from_slice(&(data_len / u32::from(block_align)).to_le_bytes());
        }
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for sample in &self.samples {
            let value = finite_sample(*sample);
            match format {
                WavFormat::Pcm16 => {
                    let scaled = (value.clamp(-1.0, 1.0) * 32_767.0).round();
                    bytes.extend_from_slice(&(scaled as i16).to_le_bytes());
                }
                WavFormat::Float32 => {
                    bytes.extend_from_slice(&value.to_le_bytes());
                }
            }
        }
        bytes
    }

    /// Writes a WAV file on the caller thread, creating parent directories if needed.
    pub fn write_wav(&self, path: impl AsRef<Path>, format: WavFormat) -> io::Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.to_wav_bytes(format))
    }

    /// Writes into `target/audio-diagnostics/<file_name>` and returns the full path.
    pub fn write_to_diagnostics(&self, file_name: &str, format: WavFormat) -> io::Result<PathBuf> {
        let path = PathBuf::from(DIAGNOSTICS_OUTPUT_DIR).join(file_name);
        self.write_wav(&path, format)?;
        Ok(path)
    }

    /// Parses standard RIFF/WAVE PCM16 or IEEE Float32 bytes by walking chunks.
    pub fn from_wav_bytes(bytes: &[u8]) -> Result<Self, WavError> {
        if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            return Err(WavError("missing RIFF/WAVE header".to_owned()));
        }
        let mut offset = 12_usize;
        let mut format_tag = None;
        let mut channels = 0_u16;
        let mut sample_rate = 0_u32;
        let mut bits = 0_u16;
        let mut data = None;
        while offset + 8 <= bytes.len() {
            let id = &bytes[offset..offset + 4];
            let size = read_u32(bytes, offset + 4)? as usize;
            let start = offset + 8;
            let end = start
                .checked_add(size)
                .ok_or_else(|| WavError("chunk size overflow".to_owned()))?;
            if end > bytes.len() {
                return Err(WavError("chunk extends past end of file".to_owned()));
            }
            match id {
                b"fmt " => {
                    if size < 16 {
                        return Err(WavError("fmt chunk shorter than 16 bytes".to_owned()));
                    }
                    format_tag = Some(u16::from_le_bytes([bytes[start], bytes[start + 1]]));
                    channels = u16::from_le_bytes([bytes[start + 2], bytes[start + 3]]);
                    sample_rate = u32::from_le_bytes([
                        bytes[start + 4],
                        bytes[start + 5],
                        bytes[start + 6],
                        bytes[start + 7],
                    ]);
                    bits = u16::from_le_bytes([bytes[start + 14], bytes[start + 15]]);
                }
                b"data" => data = Some(&bytes[start..end]),
                _ => {}
            }
            offset = end + (size & 1);
        }
        let tag = format_tag.ok_or_else(|| WavError("missing fmt chunk".to_owned()))?;
        let data = data.ok_or_else(|| WavError("missing data chunk".to_owned()))?;
        if channels == 0 || sample_rate == 0 {
            return Err(WavError("zero channels or sample rate".to_owned()));
        }
        let mut samples = Vec::new();
        match (tag, bits) {
            (1, 16) => {
                if data.len() % 2 != 0 {
                    return Err(WavError("odd PCM16 data byte count".to_owned()));
                }
                for pair in data.chunks_exact(2) {
                    let raw = i16::from_le_bytes([pair[0], pair[1]]);
                    samples.push(f32::from(raw) / 32_767.0);
                }
            }
            (3, 32) => {
                if data.len() % 4 != 0 {
                    return Err(WavError("unaligned Float32 data byte count".to_owned()));
                }
                for word in data.chunks_exact(4) {
                    let value = f32::from_le_bytes([word[0], word[1], word[2], word[3]]);
                    samples.push(finite_sample(value));
                }
            }
            _ => {
                return Err(WavError(format!(
                    "unsupported format tag {tag} / {bits} bits"
                )));
            }
        }
        Ok(Self {
            sample_rate,
            channels,
            samples,
        })
    }

    /// Reads and decodes a WAV file on the caller thread.
    pub fn read_wav(path: impl AsRef<Path>) -> io::Result<Result<Self, WavError>> {
        fs::read(path).map(|bytes| Self::from_wav_bytes(&bytes))
    }
}

fn finite_sample(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, WavError> {
    if offset + 4 > bytes.len() {
        return Err(WavError("unexpected end of RIFF header".to_owned()));
    }
    Ok(u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]))
}

/// Deterministic offline stereo renderer for sequencers, synthesizers, and transitions.
///
/// Scratch memory is allocated once at construction; output `Vec` growth happens only
/// on the caller's thread.
pub struct OfflineAudioRenderer {
    sample_rate: u32,
    mono: Vec<f32>,
}

impl OfflineAudioRenderer {
    pub fn new(sample_rate: u32, max_block_frames: usize) -> Self {
        Self {
            sample_rate: sample_rate.max(1),
            mono: vec![0.0_f32; max_block_frames.max(64)],
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Renders a sequencer into stereo samples at the renderer's fixed sample rate.
    pub fn render_sequencer(
        &mut self,
        sequencer: &mut Sequencer,
        total_frames: usize,
    ) -> RecordedAudio {
        self.render_sequencer_with(sequencer, total_frames, 512, |_, _| {})
    }

    /// Renders a sequencer while invoking `on_block(rendered_frames, sequencer)` before
    /// each block, allowing deterministic transition scenarios at exact block/sample marks.
    pub fn render_sequencer_with<F>(
        &mut self,
        sequencer: &mut Sequencer,
        total_frames: usize,
        block_frames: usize,
        mut on_block: F,
    ) -> RecordedAudio
    where
        F: FnMut(u64, &mut Sequencer),
    {
        let step = block_frames.clamp(1, self.mono.len());
        let mut samples = Vec::with_capacity(total_frames * 2);
        let mut position = 0_usize;
        while position < total_frames {
            on_block(position as u64, sequencer);
            let count = step.min(total_frames - position);
            sequencer.render(&mut self.mono[..count]);
            push_mono_to_stereo(&self.mono[..count], &mut samples);
            position += count;
        }
        RecordedAudio::new(self.sample_rate, 2, samples)
    }

    /// Renders an FM synthesizer into stereo samples.
    pub fn render_synth(&mut self, synth: &mut FmSynth, total_frames: usize) -> RecordedAudio {
        self.render_synth_with(synth, total_frames, 512, |_, _| {})
    }

    /// Renders an FM synthesizer with scheduled note-on/note-off callbacks per block.
    pub fn render_synth_with<F>(
        &mut self,
        synth: &mut FmSynth,
        total_frames: usize,
        block_frames: usize,
        mut on_block: F,
    ) -> RecordedAudio
    where
        F: FnMut(u64, &mut FmSynth),
    {
        let step = block_frames.clamp(1, self.mono.len());
        let mut samples = Vec::with_capacity(total_frames * 2);
        let mut position = 0_usize;
        while position < total_frames {
            on_block(position as u64, synth);
            let count = step.min(total_frames - position);
            synth.render(&mut self.mono[..count]);
            push_mono_to_stereo(&self.mono[..count], &mut samples);
            position += count;
        }
        RecordedAudio::new(self.sample_rate, 2, samples)
    }
}

fn push_mono_to_stereo(mono: &[f32], out: &mut Vec<f32>) {
    const GAIN: f32 = std::f32::consts::FRAC_1_SQRT_2;
    for sample in mono {
        let value = finite_sample(*sample) * GAIN;
        out.push(value);
        out.push(value);
    }
}

pub(crate) struct TapShared {
    enabled: AtomicBool,
    dropped: [AtomicU64; 3],
}

impl TapShared {
    fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            dropped: [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)],
        }
    }
}

/// Lock-free producer side owned by the audio callback. Contains no Mutex and never allocates.
pub struct TapProducers {
    master: HeapProd<f32>,
    music: HeapProd<f32>,
    sfx: HeapProd<f32>,
    shared: Arc<TapShared>,
}

impl TapProducers {
    pub fn push_block(&mut self, master: &[f32], music: &[f32], sfx: &[f32]) {
        if !self.shared.enabled.load(Ordering::Relaxed) {
            return;
        }
        self.push(TapSource::Master, master);
        self.push(TapSource::MusicBus, music);
        self.push(TapSource::SfxBus, sfx);
    }

    pub fn push(&mut self, source: TapSource, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }
        let producer = match source {
            TapSource::Master => &mut self.master,
            TapSource::MusicBus => &mut self.music,
            TapSource::SfxBus => &mut self.sfx,
        };
        let pushed = producer.push_slice(samples);
        if pushed < samples.len() {
            self.shared.dropped[source.index()]
                .fetch_add((samples.len() - pushed) as u64, Ordering::Relaxed);
        }
    }
}

/// Consumer side used by caller threads to collect recorded PCM from ring buffers.
pub struct TapConsumers {
    master: HeapCons<f32>,
    music: HeapCons<f32>,
    sfx: HeapCons<f32>,
    shared: Arc<TapShared>,
}

impl TapConsumers {
    pub fn set_enabled(&mut self, enabled: bool) {
        for source in TapSource::ALL {
            self.consumer_mut(source).clear();
        }
        self.shared.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn is_enabled(&self) -> bool {
        self.shared.enabled.load(Ordering::Relaxed)
    }

    pub fn dropped(&self, source: TapSource) -> u64 {
        self.shared.dropped[source.index()].load(Ordering::Relaxed)
    }

    pub fn drain_into(&mut self, source: TapSource, out: &mut Vec<f32>) -> usize {
        let mut scratch = [0.0_f32; 2048];
        let mut total = 0;
        loop {
            let count = self.consumer_mut(source).pop_slice(&mut scratch);
            if count == 0 {
                break;
            }
            out.extend_from_slice(&scratch[..count]);
            total += count;
        }
        total
    }

    fn consumer_mut(&mut self, source: TapSource) -> &mut HeapCons<f32> {
        match source {
            TapSource::Master => &mut self.master,
            TapSource::MusicBus => &mut self.music,
            TapSource::SfxBus => &mut self.sfx,
        }
    }
}

pub fn tap_rings(capacity_samples: usize) -> (TapProducers, TapConsumers) {
    let capacity = capacity_samples.max(64);
    let (mp, mc) = HeapRb::new(capacity).split();
    let (mup, muc) = HeapRb::new(capacity).split();
    let (sp, sc) = HeapRb::new(capacity).split();
    let shared = Arc::new(TapShared::new());
    let producers = TapProducers {
        master: mp,
        music: mup,
        sfx: sp,
        shared: shared.clone(),
    };
    let consumers = TapConsumers {
        master: mc,
        music: muc,
        sfx: sc,
        shared,
    };
    (producers, consumers)
}

/// Measures real-time tap capture of an AudioOutput over wall-clock intervals on the caller thread.
pub trait LiveTapRecorder {
    fn set_tap_enabled(&mut self, enabled: bool);
    fn is_tap_enabled(&self) -> bool;
    fn drain_tap(&mut self, source: TapSource, out: &mut Vec<f32>) -> usize;
    fn tap_sample_rate(&self) -> u32;
    fn tap_channels(&self) -> u16;
    fn tap_dropped_samples(&self, source: TapSource) -> u64;
    fn callback_budget_overruns(&self) -> u64;
    fn stream_errors(&self) -> u64;

    /// Captures live tap samples for `duration`, draining the ring periodically on the caller thread.
    fn record_tap_for(&mut self, source: TapSource, duration: Duration) -> RecordedAudio {
        self.set_tap_enabled(true);
        let start = Instant::now();
        let mut samples = Vec::new();
        while start.elapsed() < duration {
            let remaining = duration.saturating_sub(start.elapsed());
            let sleep = remaining.min(Duration::from_millis(10));
            if !sleep.is_zero() {
                thread::sleep(sleep);
            }
            self.drain_tap(source, &mut samples);
        }
        self.drain_tap(source, &mut samples);
        self.set_tap_enabled(false);
        RecordedAudio::new(self.tap_sample_rate(), self.tap_channels(), samples)
    }

    /// Captures a live interval and encodes WAV bytes entirely on the caller thread.
    fn record_tap_wav(
        &mut self,
        source: TapSource,
        duration: Duration,
        format: WavFormat,
    ) -> Vec<u8> {
        self.record_tap_for(source, duration).to_wav_bytes(format)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{FmPatch, Note, Score, Track};

    fn parse_chunks(bytes: &[u8]) -> Vec<(&[u8], usize)> {
        let mut offset = 12_usize;
        let mut chunks = Vec::new();
        while offset + 8 <= bytes.len() {
            let size = u32::from_le_bytes([
                bytes[offset + 4],
                bytes[offset + 5],
                bytes[offset + 6],
                bytes[offset + 7],
            ]) as usize;
            chunks.push((&bytes[offset..offset + 4], size));
            offset += 8 + size + (size & 1);
        }
        chunks
    }

    #[test]
    fn wav_pcm16_and_float32_roundtrip_and_standard_chunks() {
        let audio = RecordedAudio {
            sample_rate: 48_000,
            channels: 2,
            samples: vec![
                -0.5,
                0.5,
                0.25,
                -0.25,
                1.0,
                -1.0,
                0.0,
                0.0,
                f32::NAN,
                f32::INFINITY,
            ],
        };
        let pcm = audio.to_wav_bytes(WavFormat::Pcm16);
        assert_eq!(&pcm[0..4], b"RIFF");
        assert_eq!(&pcm[8..12], b"WAVE");
        assert_eq!(
            u32::from_le_bytes([pcm[4], pcm[5], pcm[6], pcm[7]]) as usize,
            pcm.len() - 8
        );
        let pcm_chunks = parse_chunks(&pcm);
        assert!(
            pcm_chunks
                .iter()
                .any(|(id, size)| *id == b"fmt " && *size == 16)
        );
        assert!(
            pcm_chunks
                .iter()
                .any(|(id, size)| *id == b"data" && *size == 20)
        );
        let decoded_pcm = RecordedAudio::from_wav_bytes(&pcm).unwrap();
        assert_eq!(decoded_pcm.channels, 2);
        assert_eq!(decoded_pcm.sample_rate, 48_000);
        for (expected, actual) in audio.samples[..8].iter().zip(decoded_pcm.samples.iter()) {
            assert!((expected - actual).abs() <= 1.0 / 32_767.0);
        }
        assert_eq!(&decoded_pcm.samples[8..], &[0.0, 0.0]);

        let float = audio.to_wav_bytes(WavFormat::Float32);
        assert_eq!(
            u32::from_le_bytes([float[4], float[5], float[6], float[7]]) as usize,
            float.len() - 8
        );
        let float_chunks = parse_chunks(&float);
        assert!(
            float_chunks
                .iter()
                .any(|(id, size)| *id == b"fact" && *size == 4)
        );
        assert_eq!(&float[8..12], b"WAVE");
        let decoded_float = RecordedAudio::from_wav_bytes(&float).unwrap();
        assert_eq!(decoded_float.samples.len(), audio.samples.len());
        assert_eq!(decoded_float.samples[0], -0.5);
        assert_eq!(decoded_float.samples[4], 1.0);
        assert_eq!(decoded_float.samples[8], 0.0);

        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/audio-diagnostics");
        let path = dir.join("unit_test_roundtrip.wav");
        audio.write_wav(&path, WavFormat::Pcm16).unwrap();
        let from_disk = RecordedAudio::read_wav(&path).unwrap().unwrap();
        assert_eq!(from_disk.samples, decoded_pcm.samples);
        fs::remove_file(&path).unwrap();

        assert!(RecordedAudio::from_wav_bytes(b"not a wave").is_err());
    }

    fn test_score() -> Score {
        Score {
            tempo_bpm: 132.0,
            ticks_per_beat: 24,
            loop_ticks: 96,
            tracks: vec![
                Track::from_notes(
                    0,
                    crate::audio::FmPreset::Bass,
                    &[
                        Note {
                            start_tick: 0,
                            duration_ticks: 20,
                            frequency: 110.0,
                            velocity: 0.8,
                        },
                        Note {
                            start_tick: 24,
                            duration_ticks: 20,
                            frequency: 146.8,
                            velocity: 0.8,
                        },
                    ],
                ),
                Track::from_notes(
                    1,
                    crate::audio::FmPreset::Bell,
                    &[Note {
                        start_tick: 0,
                        duration_ticks: 60,
                        frequency: 440.0,
                        velocity: 0.6,
                    }],
                ),
            ],
        }
    }

    #[test]
    fn offline_sequencer_and_transition_renders_are_deterministic_stereo() {
        let mut a = Sequencer::new(test_score(), 8, 48_000).unwrap();
        let mut b = Sequencer::new(test_score(), 8, 48_000).unwrap();
        let mut renderer_a = OfflineAudioRenderer::new(48_000, 1024);
        let mut renderer_b = OfflineAudioRenderer::new(48_000, 1024);
        let first = renderer_a.render_sequencer(&mut a, 48_000);
        let second = renderer_b.render_sequencer_with(&mut b, 48_000, 37, |_, _| {});
        assert_eq!(first.samples, second.samples);
        assert_eq!(first.channels, 2);
        assert!(!first.is_silent());
        assert!(
            first
                .samples
                .iter()
                .all(|s| s.is_finite() && s.abs() <= 1.0)
        );
        assert_eq!(first.samples[0], first.samples[1]);

        let mut transition_a = Sequencer::new(test_score(), 8, 48_000).unwrap();
        let mut transition_b = Sequencer::new(test_score(), 8, 48_000).unwrap();
        let next = test_score();
        let run_transition = |seq: &mut Sequencer, block: usize| {
            OfflineAudioRenderer::new(48_000, 1024).render_sequencer_with(
                seq,
                120_000,
                block,
                |position, seq| {
                    if position == 24_000 {
                        seq.switch_at_loop(next.clone()).unwrap();
                    }
                },
            )
        };
        let t1 = run_transition(&mut transition_a, 1000);
        let t2 = run_transition(&mut transition_b, 333);
        assert_eq!(t1.samples, t2.samples);
        assert!(transition_a.switch_count() == 1);
        assert_eq!(t1.frames(), 120_000);
    }

    #[test]
    fn offline_sfx_render_and_pcm_tap_ring_overflow() {
        let mut synth = FmSynth::new(4, 44_100);
        let mut renderer = OfflineAudioRenderer::new(44_100, 512);
        let mut bell_id = None;
        let recording = renderer.render_synth_with(&mut synth, 22_050, 256, |position, synth| {
            if position == 0 {
                bell_id = Some(synth.note_on(FmPatch::bell(), 880.0, 0.8));
            } else if position == 4_410
                && let Some(id) = bell_id
            {
                synth.note_off(id);
            }
        });
        assert_eq!(recording.sample_rate, 44_100);
        assert!(!recording.is_silent());

        let (mut producers, mut consumers) = tap_rings(64);
        producers.shared.enabled.store(true, Ordering::Relaxed);
        let block = vec![0.25_f32; 50];
        producers.push_block(&block, &block, &block);
        assert_eq!(consumers.dropped(TapSource::Master), 0);
        let overflow = vec![0.5_f32; 50];
        producers.push(TapSource::Master, &overflow);
        assert_eq!(consumers.dropped(TapSource::Master), 36);
        let mut drained = Vec::new();
        consumers.drain_into(TapSource::Master, &mut drained);
        assert_eq!(drained.len(), 64);
        assert!(drained[..50].iter().all(|value| *value == 0.25));
        assert!(drained[50..].iter().all(|value| *value == 0.5));
        producers.shared.enabled.store(false, Ordering::Relaxed);
        producers.push(TapSource::Master, &overflow);
        assert_eq!(consumers.dropped(TapSource::Master), 36);
    }
}
