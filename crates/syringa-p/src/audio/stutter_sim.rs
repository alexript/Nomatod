//! Deterministic CPU simulation and read-only diagnostics of PCM queue stutter paths.
//!
//! The queue model preserves the historical `AudioOutput::queue_samples` push/ClearPcm retry
//! behavior for before/after comparisons and drives the real `drain_commands` and `drain_pcm`
//! functions against real `ringbuf` rings.

use ringbuf::traits::{Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};
use serde::{Deserialize, Serialize};

use super::analysis::{DefectConfig, SpectrumAnalyzer, WindowFunction, detect_defects};
use super::output::{AudioCommand, SCRATCH_SAMPLES, drain_commands, drain_pcm};
use super::{
    AudioBus, AudioEffects, AudioError, EffectKind, FmNoteId, FmPatch, FmPreset, FmSynth,
    StereoMixer, VoiceKind, VoiceSpec,
};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct QueueSimConfig {
    pub sample_rate: u32,
    pub channels: usize,
    pub pcm_capacity_samples: usize,
    pub command_capacity: usize,
    /// Interleaved samples produced by one OS callback invocation (may exceed SCRATCH_SAMPLES).
    pub callback_samples: usize,
    /// When true, runs mixer + PCM + both FM synths + both effect buses like the native callback.
    pub full_callback_pipeline: bool,
    pub effect_intensity: f32,
    /// Stereo interleaved samples queued before callbacks begin (0 in the game).
    pub prime_samples: usize,
    pub duration_seconds: f64,
}

impl Default for QueueSimConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            channels: 2,
            pcm_capacity_samples: 65_536,
            command_capacity: 1_024,
            callback_samples: 960,
            full_callback_pipeline: false,
            effect_intensity: 1.0,
            prime_samples: 0,
            duration_seconds: 10.0,
        }
    }
}

impl QueueSimConfig {
    pub fn apply_game_effects(&mut self) {
        self.full_callback_pipeline = true;
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QueueSimStats {
    pub sample_rate: u32,
    pub channels: usize,
    pub pcm_capacity_samples: usize,
    pub command_capacity: usize,
    pub callback_frames: usize,
    pub duration_seconds: f64,
    pub wall_input_ms: f64,
    pub output_frames: usize,
    pub output_samples: usize,
    pub output_seconds: f64,
    pub output_peak: f32,
    pub output_rms: f32,
    pub ticks_rendered: u64,
    pub dropped_lag_frames: u64,
    /// Audio ms missing outside intentional `audio_skip_windows_ms` due to `FixedClock` dropped lag.
    pub producer_shortfall_ms: f64,
    pub push_calls: u64,
    pub offered_samples: u64,
    pub first_push_partial_events: u64,
    pub first_push_partial_samples: u64,
    pub retry_push_written_samples: u64,
    pub retry_duplicate_prefix_samples: u64,
    pub queue_full_errors: u64,
    pub command_send_full_errors: u64,
    pub clear_pcm_commands_sent: u64,
    pub clear_pcm_cleared_samples: u64,
    pub clear_pcm_cleared_ms: f64,
    pub skipped_callback_wall_ms: f64,
    pub callback_invocations: u64,
    pub underrun_callbacks: u64,
    pub underrun_chunks: u64,
    pub partial_underrun_chunks: u64,
    pub empty_pcm_chunks: u64,
    pub underrun_zero_samples: u64,
    pub underrun_zero_frames: u64,
    pub underrun_zero_ms: f64,
    pub zero_fill_runs: u64,
    pub dropout_events_merged: u64,
    pub dropout_mean_ms: f64,
    pub dropout_median_ms: f64,
    pub dropout_min_ms: f64,
    pub dropout_max_ms: f64,
    pub dropout_interval_mean_ms: f64,
    pub dropout_interval_median_ms: f64,
    pub dropout_interval_min_ms: f64,
    pub dropout_interval_max_ms: f64,
    pub dropout_dominant_interval_ms: f64,
    pub dropout_dominant_bin_share_pct: f64,
    pub queue_mean_occupied_samples: f64,
    pub queue_max_occupied_samples: usize,
    pub queue_mean_occupied_ms: f64,
    pub queue_max_occupied_ms: f64,
    pub engine_dropout_ranges: usize,
    pub engine_dropout_ms: f64,
    pub engine_clicks: usize,
    pub rms_valley_events: usize,
    pub rms_valley_ms: f64,
}

#[derive(Debug, Clone)]
pub struct QueueSimResult {
    pub pcm_interleaved: Vec<f32>,
    pub zero_mask: Vec<u8>,
    pub stats: QueueSimStats,
    /// Up to 32 example `(start_ms, duration_ms)` pairs of merged ground-truth underrun events.
    pub sample_dropouts_ms: Vec<(f64, f64)>,
}

/// Single-threaded model of one `AudioOutput`'s PCM and command producer rings.
pub struct QueuePcmSimulator {
    pcm_producer: HeapProd<f32>,
    pcm_consumer: HeapCons<f32>,
    cmd_producer: HeapProd<AudioCommand>,
    cmd_consumer: HeapCons<AudioCommand>,
    mixer: StereoMixer,
    synth: FmSynth,
    sfx_synth: FmSynth,
    effects: AudioEffects,
    music: Vec<f32>,
    sfx: Vec<f32>,
    channels: usize,
    sample_rate: u32,
    full_callback_pipeline: bool,
    next_fm_id: u16,
    push_calls: u64,
    offered_samples: u64,
    first_push_partial_events: u64,
    first_push_partial_samples: u64,
    retry_push_written_samples: u64,
    retry_duplicate_prefix_samples: u64,
    queue_full_errors: u64,
    command_send_full_errors: u64,
    clear_pcm_commands_sent: u64,
    clear_pcm_cleared_samples: u64,
    callback_invocations: u64,
    underrun_callbacks: u64,
    underrun_chunks: u64,
    partial_underrun_chunks: u64,
    empty_pcm_chunks: u64,
    underrun_zero_samples: u64,
}

impl QueuePcmSimulator {
    pub fn new(config: &QueueSimConfig) -> Self {
        let pcm_ring = HeapRb::new(config.pcm_capacity_samples.max(2));
        let (pcm_producer, pcm_consumer) = pcm_ring.split();
        let cmd_ring = HeapRb::new(config.command_capacity.max(2));
        let (cmd_producer, cmd_consumer) = cmd_ring.split();
        let mut effects = AudioEffects::new(config.sample_rate);
        let intensity = config.effect_intensity.clamp(0.0, 1.0);
        if config.full_callback_pipeline {
            effects.set_send(AudioBus::Music, EffectKind::Reverb, intensity * 0.25);
            effects.set_send(AudioBus::Sfx, EffectKind::Delay, intensity * 0.25);
            effects.set_send(AudioBus::Sfx, EffectKind::Distortion, intensity * 0.25);
            effects.set_bypass(AudioBus::Sfx, EffectKind::Distortion, true);
        }
        Self {
            pcm_producer,
            pcm_consumer,
            cmd_producer,
            cmd_consumer,
            mixer: StereoMixer::new(16, 64),
            synth: FmSynth::new(16, config.sample_rate),
            sfx_synth: FmSynth::new(16, config.sample_rate),
            effects,
            music: vec![0.0; SCRATCH_SAMPLES],
            sfx: vec![0.0; SCRATCH_SAMPLES],
            channels: config.channels.max(1),
            sample_rate: config.sample_rate.max(1),
            full_callback_pipeline: config.full_callback_pipeline,
            next_fm_id: 0,
            push_calls: 0,
            offered_samples: 0,
            first_push_partial_events: 0,
            first_push_partial_samples: 0,
            retry_push_written_samples: 0,
            retry_duplicate_prefix_samples: 0,
            queue_full_errors: 0,
            command_send_full_errors: 0,
            clear_pcm_commands_sent: 0,
            clear_pcm_cleared_samples: 0,
            callback_invocations: 0,
            underrun_callbacks: 0,
            underrun_chunks: 0,
            partial_underrun_chunks: 0,
            empty_pcm_chunks: 0,
            underrun_zero_samples: 0,
        }
    }

    /// Mirrors `AudioOutput::queue_samples` (`output.rs`, push/retry/clear order unchanged).
    pub fn queue_samples(&mut self, samples: &[f32]) -> Result<(), AudioError> {
        self.push_calls += 1;
        self.offered_samples += samples.len() as u64;
        let first = self.pcm_producer.push_slice(samples);
        if first == samples.len() {
            return Ok(());
        }
        self.first_push_partial_events += 1;
        self.first_push_partial_samples += first as u64;
        if self.cmd_producer.try_push(AudioCommand::ClearPcm).is_err() {
            self.command_send_full_errors += 1;
            self.queue_full_errors += 1;
            return Err(AudioError::QueueFull);
        }
        self.clear_pcm_commands_sent += 1;
        let written = self.pcm_producer.push_slice(samples);
        if written == samples.len() {
            self.retry_push_written_samples += written as u64;
            self.retry_duplicate_prefix_samples += first as u64;
            Ok(())
        } else {
            self.retry_push_written_samples += written as u64;
            self.queue_full_errors += 1;
            Err(AudioError::QueueFull)
        }
    }

    /// Mirrors the historical `AudioOutput::pause` sending `ClearPcm` before the PCM fix.
    pub fn send_pause_clear_pcm(&mut self) -> Result<(), AudioError> {
        self.cmd_producer
            .try_push(AudioCommand::ClearPcm)
            .map_err(|_| {
                self.command_send_full_errors += 1;
                self.queue_full_errors += 1;
                AudioError::QueueFull
            })?;
        self.clear_pcm_commands_sent += 1;
        Ok(())
    }

    pub fn push_effect_send_command(
        &mut self,
        bus: AudioBus,
        effect: EffectKind,
        amount: f32,
    ) -> Result<(), AudioError> {
        self.cmd_producer
            .try_push(AudioCommand::EffectSend {
                bus,
                effect,
                amount,
            })
            .map_err(|_| AudioError::QueueFull)
    }

    pub fn push_fm_patch_command(
        &mut self,
        patch: FmPatch,
        frequency: f32,
        velocity: f32,
    ) -> Result<FmNoteId, AudioError> {
        self.next_fm_id = self.next_fm_id.wrapping_add(1).max(1);
        let id = FmNoteId(self.next_fm_id);
        self.cmd_producer
            .try_push(AudioCommand::StartFmPatch {
                id,
                patch,
                frequency,
                velocity,
            })
            .map_err(|_| AudioError::QueueFull)?;
        Ok(id)
    }

    pub fn queued_samples(&self) -> usize {
        self.pcm_consumer.occupied_len()
    }

    pub fn command_queue_len(&self) -> usize {
        self.cmd_consumer.occupied_len()
    }

    /// Mirrors one native CPAL callback: `drain_commands` once, then per-`SCRATCH_SAMPLES` chain.
    pub fn render_os_callback(&mut self, os_output: &mut [f32], zero_mask: &mut [u8]) {
        self.callback_invocations += 1;
        let occupied_before = self.pcm_consumer.occupied_len();
        drain_commands(
            &mut self.mixer,
            &mut self.synth,
            &mut self.sfx_synth,
            &mut self.effects,
            &mut self.cmd_consumer,
            &mut self.pcm_consumer,
        );
        let occupied_after = self.pcm_consumer.occupied_len();
        self.clear_pcm_cleared_samples += occupied_before.saturating_sub(occupied_after) as u64;

        let mut callback_had_underrun = false;
        let mut offset = 0;
        for chunk in os_output.chunks_mut(SCRATCH_SAMPLES) {
            let length = chunk.len();
            let available = self.pcm_consumer.occupied_len();
            if self.full_callback_pipeline {
                self.mixer.mix_buses(
                    &mut self.music[..length],
                    &mut self.sfx[..length],
                    self.channels,
                    self.sample_rate,
                );
                drain_pcm(&mut self.pcm_consumer, &mut self.music[..length]);
                self.synth.mix_into(&mut self.music[..length]);
                self.sfx_synth.mix_into(&mut self.sfx[..length]);
                self.effects
                    .process_bus(AudioBus::Music, &mut self.music[..length], self.channels);
                self.effects
                    .process_bus(AudioBus::Sfx, &mut self.sfx[..length], self.channels);
                for (index, sample) in chunk.iter_mut().enumerate() {
                    *sample = (self.music[index] + self.sfx[index]).clamp(-1.0, 1.0);
                }
            } else {
                drain_pcm(&mut self.pcm_consumer, &mut self.music[..length]);
                chunk.copy_from_slice(&self.music[..length]);
            }

            let mask_chunk = &mut zero_mask[offset..offset + length];
            mask_chunk.fill(0);
            if available < length {
                let missing = length - available;
                callback_had_underrun = true;
                self.underrun_chunks += 1;
                if available == 0 {
                    self.empty_pcm_chunks += 1;
                } else {
                    self.partial_underrun_chunks += 1;
                }
                self.underrun_zero_samples += missing as u64;
                for flag in &mut mask_chunk[available..length] {
                    *flag = 1;
                }
            }
            offset += length;
        }
        if callback_had_underrun {
            self.underrun_callbacks += 1;
        }
    }
}

fn in_windows(t_ms: f64, windows: &[(f64, f64)]) -> bool {
    windows
        .iter()
        .any(|&(start, end)| t_ms >= start && t_ms < end)
}

/// Simulates `FixedClock` fixed updates driven by `frame_deltas_ms` feeding a PCM queue.
///
/// Tie-break at identical timestamps: callback runs before producer pushes (matching the
/// always-running native stream consuming ahead of a just-scheduled game tick).
pub fn simulate_pcm_queue<F>(
    config: &QueueSimConfig,
    frame_deltas_ms: &[f64],
    audio_skip_windows_ms: &[(f64, f64)],
    stream_pause_windows_ms: &[(f64, f64)],
    callback_stall_windows_ms: &[(f64, f64)],
    mut render_tick: F,
) -> QueueSimResult
where
    F: FnMut(u64, &mut Vec<f32>),
{
    let channels = config.channels.max(1);
    let sr = config.sample_rate.max(1);
    let callback_period_ms =
        config.callback_samples as f64 * 1_000.0 / (channels as f64 * f64::from(sr));
    let mut sim = QueuePcmSimulator::new(config);
    if config.prime_samples > 0 {
        let mut prime = Vec::with_capacity(config.prime_samples);
        for frame in 0..(config.prime_samples / channels) {
            let value = (frame as f32 * std::f32::consts::TAU * 440.0 / sr as f32).sin() * 0.25;
            for _ in 0..channels {
                prime.push(value);
            }
        }
        let _ = sim.queue_samples(&prime);
    }

    let mut clock = crate::time::FixedClock::new(crate::time::FixedClockConfig::default())
        .expect("default fixed clock is valid");
    let mut pushes_ns: Vec<(u64, usize, usize)> = Vec::new();
    let mut push_pool: Vec<f32> = Vec::new();
    let mut tick_buf: Vec<f32> = Vec::new();
    let mut wall_ms = 0.0_f64;
    let mut tick_index = 0_u64;
    let mut ticks_rendered = 0_u64;
    let mut dropped_lag_frames = 0_u64;
    for &dt in frame_deltas_ms {
        if wall_ms >= config.duration_seconds * 1_000.0 {
            break;
        }
        // Like `app.rs` `RedrawRequested`, `now` is after `elapsed` since the previous frame,
        // and all catch-up `game.update` calls run immediately after `clock.advance`.
        let frame_now_ms = wall_ms + dt.max(0.0);
        let timing = clock.advance(Duration::from_secs_f64((dt / 1_000.0).max(0.0)));
        if timing.dropped_lag {
            dropped_lag_frames += 1;
        }
        if !in_windows(frame_now_ms, audio_skip_windows_ms) {
            for _ in 0..timing.updates {
                tick_buf.clear();
                render_tick(tick_index, &mut tick_buf);
                tick_index += 1;
                pushes_ns.push((
                    (frame_now_ms * 1_000_000.0).round() as u64,
                    push_pool.len(),
                    tick_buf.len(),
                ));
                push_pool.extend_from_slice(&tick_buf);
                ticks_rendered += 1;
            }
        }
        wall_ms = frame_now_ms;
    }

    // Collect stream pause start instants so ClearPcm is queued at pause entry.
    let mut stream_pause_starts: Vec<u64> = stream_pause_windows_ms
        .iter()
        .map(|&(start, _)| (start * 1_000_000.0).round() as u64)
        .collect();
    stream_pause_starts.sort_unstable();
    let mut next_pause_start = 0_usize;

    let total_callbacks =
        (config.duration_seconds * 1_000.0 / callback_period_ms).ceil() as usize + 1;
    let mut callback_times_ns: Vec<u64> = (0..total_callbacks)
        .map(|k| (k as f64 * callback_period_ms * 1_000_000.0).round() as u64)
        .collect();
    callback_times_ns.retain(|&t| t < (config.duration_seconds * 1_000_000_000.0) as u64);

    let mut pcm = Vec::with_capacity(
        (config.duration_seconds * f64::from(sr)) as usize * channels + config.callback_samples,
    );
    let mut zero_mask = Vec::with_capacity(pcm.capacity());
    let mut cb_buf = vec![0.0_f32; config.callback_samples.max(1)];
    let mut cb_mask = vec![0_u8; config.callback_samples.max(1)];

    let mut push_index = 0_usize;
    let mut occupancy_sum = 0_u64;
    let mut occupancy_max = 0_usize;
    let mut occupancy_count = 0_u64;
    let mut skipped_callback_ms_total = 0.0_f64;

    for cb_time in callback_times_ns {
        let cb_ms = cb_time as f64 / 1_000_000.0;
        while next_pause_start < stream_pause_starts.len()
            && stream_pause_starts[next_pause_start] <= cb_time
        {
            let _ = sim.send_pause_clear_pcm();
            next_pause_start += 1;
        }
        while push_index < pushes_ns.len() && pushes_ns[push_index].0 < cb_time {
            let (_, offset, len) = pushes_ns[push_index];
            let _ = sim.queue_samples(&push_pool[offset..offset + len]);
            push_index += 1;
        }
        if in_windows(cb_ms, stream_pause_windows_ms)
            || in_windows(cb_ms, callback_stall_windows_ms)
        {
            skipped_callback_ms_total += callback_period_ms;
            continue;
        }
        let occupied = sim.queued_samples();
        occupancy_sum += occupied as u64;
        occupancy_max = occupancy_max.max(occupied);
        occupancy_count += 1;
        sim.render_os_callback(&mut cb_buf, &mut cb_mask);
        pcm.extend_from_slice(&cb_buf);
        zero_mask.extend_from_slice(&cb_mask);
    }
    while push_index < pushes_ns.len() {
        let (_, offset, len) = pushes_ns[push_index];
        let _ = sim.queue_samples(&push_pool[offset..offset + len]);
        push_index += 1;
    }

    let frame_duration_ms = 1_000.0 / f64::from(sr);
    let sample_duration_ms = frame_duration_ms / channels as f64;
    let runs = mask_runs(&zero_mask);
    let merge_gap_samples = ((5.0 * f64::from(sr) * channels as f64) / 1_000.0).round() as usize;
    let merged = merge_runs(&runs, merge_gap_samples);
    let merged_durations_ms: Vec<f64> = merged
        .iter()
        .map(|&(s, e)| (e - s) as f64 * sample_duration_ms)
        .collect();
    let intervals_ms: Vec<f64> = merged
        .windows(2)
        .map(|w| (w[1].0 - w[0].0) as f64 * sample_duration_ms)
        .collect();

    let mono = mix_interleaved_to_mono(&pcm, channels);
    let defects = detect_defects(
        &mono,
        &DefectConfig {
            min_dropout_samples: (sr as usize / 100).max(1),
            ..DefectConfig::default()
        },
    );
    let valleys = detect_rms_valleys(&pcm, sr, channels, 10.0, 10.0, 0.15);
    let valley_frames: usize = valleys.iter().map(|(s, e)| e - s).sum();

    let frames_pushed: u64 = pushes_ns
        .iter()
        .map(|(_, _, len)| (*len / channels) as u64)
        .sum();
    let active_wall_ms = (wall_ms.min(config.duration_seconds * 1_000.0)
        - skipped_window_ms(audio_skip_windows_ms, config.duration_seconds * 1_000.0))
    .max(0.0);
    let rendered_audio_ms = frames_pushed as f64 * frame_duration_ms;
    let pcm_frames = pcm.len() / channels;
    let underrun_zero_frames = sim.underrun_zero_samples / channels as u64;
    let stats = QueueSimStats {
        sample_rate: sr,
        channels,
        pcm_capacity_samples: config.pcm_capacity_samples,
        command_capacity: config.command_capacity,
        callback_frames: config.callback_samples / channels,
        duration_seconds: config.duration_seconds,
        wall_input_ms: active_wall_ms,
        output_frames: pcm_frames,
        output_samples: pcm.len(),
        output_seconds: pcm_frames as f64 / f64::from(sr),
        output_peak: pcm.iter().fold(0.0_f32, |p, s| p.max(s.abs())),
        output_rms: super::analysis::rms_level(&mono),
        ticks_rendered,
        dropped_lag_frames,
        producer_shortfall_ms: (active_wall_ms - rendered_audio_ms).max(0.0),
        push_calls: sim.push_calls,
        offered_samples: sim.offered_samples,
        first_push_partial_events: sim.first_push_partial_events,
        first_push_partial_samples: sim.first_push_partial_samples,
        retry_push_written_samples: sim.retry_push_written_samples,
        retry_duplicate_prefix_samples: sim.retry_duplicate_prefix_samples,
        queue_full_errors: sim.queue_full_errors,
        command_send_full_errors: sim.command_send_full_errors,
        clear_pcm_commands_sent: sim.clear_pcm_commands_sent,
        clear_pcm_cleared_samples: sim.clear_pcm_cleared_samples,
        clear_pcm_cleared_ms: sim.clear_pcm_cleared_samples as f64 * sample_duration_ms,
        skipped_callback_wall_ms: skipped_callback_ms_total,
        callback_invocations: sim.callback_invocations,
        underrun_callbacks: sim.underrun_callbacks,
        underrun_chunks: sim.underrun_chunks,
        partial_underrun_chunks: sim.partial_underrun_chunks,
        empty_pcm_chunks: sim.empty_pcm_chunks,
        underrun_zero_samples: sim.underrun_zero_samples,
        underrun_zero_frames,
        underrun_zero_ms: underrun_zero_frames as f64 * frame_duration_ms,
        zero_fill_runs: runs.len() as u64,
        dropout_events_merged: merged.len() as u64,
        dropout_mean_ms: mean(&merged_durations_ms),
        dropout_median_ms: median(&merged_durations_ms),
        dropout_min_ms: min_val(&merged_durations_ms),
        dropout_max_ms: max_val(&merged_durations_ms),
        dropout_interval_mean_ms: mean(&intervals_ms),
        dropout_interval_median_ms: median(&intervals_ms),
        dropout_interval_min_ms: min_val(&intervals_ms),
        dropout_interval_max_ms: max_val(&intervals_ms),
        dropout_dominant_interval_ms: dominant_interval_ms(&intervals_ms, 25.0).0,
        dropout_dominant_bin_share_pct: dominant_interval_ms(&intervals_ms, 25.0).1,
        queue_mean_occupied_samples: if occupancy_count == 0 {
            0.0
        } else {
            occupancy_sum as f64 / occupancy_count as f64
        },
        queue_max_occupied_samples: occupancy_max,
        queue_mean_occupied_ms: occupancy_sum as f64 / occupancy_count.max(1) as f64
            * sample_duration_ms,
        queue_max_occupied_ms: occupancy_max as f64 * sample_duration_ms,
        engine_dropout_ranges: defects.dropout_ranges.len(),
        engine_dropout_ms: defects
            .dropout_ranges
            .iter()
            .map(|&(s, e)| (e - s) as f64 * frame_duration_ms)
            .sum::<f64>()
            .max(0.0),
        engine_clicks: defects.click_indices.len(),
        rms_valley_events: valleys.len(),
        rms_valley_ms: valley_frames as f64 * frame_duration_ms,
    };
    let sample_dropouts_ms = merged
        .iter()
        .take(32)
        .map(|&(s, e)| {
            (
                s as f64 * sample_duration_ms,
                (e - s) as f64 * sample_duration_ms,
            )
        })
        .collect();
    QueueSimResult {
        pcm_interleaved: pcm,
        zero_mask,
        stats,
        sample_dropouts_ms,
    }
}

fn skipped_window_ms(windows: &[(f64, f64)], duration_ms: f64) -> f64 {
    windows
        .iter()
        .map(|&(s, e)| (e.min(duration_ms) - s.max(0.0)).max(0.0))
        .sum()
}

fn mask_runs(mask: &[u8]) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut start = None;
    for (index, &value) in mask.iter().enumerate() {
        if value != 0 {
            if start.is_none() {
                start = Some(index);
            }
        } else if let Some(begin) = start.take() {
            runs.push((begin, index));
        }
    }
    if let Some(begin) = start {
        runs.push((begin, mask.len()));
    }
    runs
}

fn merge_runs(runs: &[(usize, usize)], max_gap: usize) -> Vec<(usize, usize)> {
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for &(s, e) in runs {
        if let Some(last) = merged.last_mut()
            && s <= last.1 + max_gap
        {
            last.1 = e.max(last.1);
            continue;
        }
        merged.push((s, e));
    }
    merged
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 0 {
        (sorted[mid - 1] + sorted[mid]) * 0.5
    } else {
        sorted[mid]
    }
}

fn min_val(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().copied().fold(f64::INFINITY, f64::min)
    }
}

fn max_val(values: &[f64]) -> f64 {
    values.iter().copied().fold(0.0_f64, f64::max)
}

fn dominant_interval_ms(intervals_ms: &[f64], bin_ms: f64) -> (f64, f64) {
    if intervals_ms.is_empty() {
        return (0.0, 0.0);
    }
    let mut bins: std::collections::BTreeMap<u64, Vec<f64>> = std::collections::BTreeMap::new();
    for &value in intervals_ms {
        let key = (value / bin_ms).floor().max(0.0) as u64;
        bins.entry(key).or_default().push(value);
    }
    bins.values()
        .max_by_key(|group| group.len())
        .map_or((0.0, 0.0), |group| {
            (
                mean(group),
                group.len() as f64 * 100.0 / intervals_ms.len() as f64,
            )
        })
}

pub fn mix_interleaved_to_mono(samples: &[f32], channels: usize) -> Vec<f32> {
    let channels = channels.max(1);
    samples
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect()
}

/// Detects deep local energy valleys relative to a rolling local 75th-percentile RMS level.
///
/// Returns `(start_frame, end_frame_exclusive)` ranges in mono frames.
pub fn detect_rms_valleys(
    interleaved: &[f32],
    sample_rate: u32,
    channels: usize,
    window_ms: f32,
    min_duration_ms: f32,
    relative_floor: f32,
) -> Vec<(usize, usize)> {
    let mono = mix_interleaved_to_mono(interleaved, channels);
    let window_frames = ((sample_rate as f32 * window_ms / 1_000.0).round() as usize).max(1);
    let windows = mono.len() / window_frames;
    if windows < 3 {
        return Vec::new();
    }
    let mut rms = vec![0.0_f32; windows];
    for (index, chunk) in mono[..windows * window_frames]
        .chunks_exact(window_frames)
        .enumerate()
    {
        rms[index] = super::analysis::rms_level(chunk);
    }
    let half_span = (500.0 / window_ms).round().max(2.0) as usize;
    let mut flagged = vec![false; windows];
    let mut scratch: Vec<f32> = Vec::with_capacity(half_span * 2 + 1);
    for i in 0..windows {
        let lo = i.saturating_sub(half_span);
        let hi = (i + half_span + 1).min(windows);
        scratch.clear();
        scratch.extend_from_slice(&rms[lo..hi]);
        scratch.sort_by(|a, b| a.total_cmp(b));
        let p75 = scratch[(scratch.len() * 3) / 4];
        flagged[i] = p75 >= 1e-4 && rms[i] <= p75 * relative_floor;
    }
    let min_windows = (min_duration_ms / window_ms).ceil().max(1.0) as usize;
    let mut ranges = Vec::new();
    let mut start = None;
    for (index, &active) in flagged.iter().enumerate() {
        if active {
            if start.is_none() {
                start = Some(index);
            }
        } else if let Some(begin) = start.take()
            && index - begin >= min_windows
        {
            ranges.push((begin * window_frames, index * window_frames));
        }
    }
    if let Some(begin) = start
        && windows - begin >= min_windows
    {
        ranges.push((begin * window_frames, windows * window_frames));
    }
    ranges
}

/// Returns dominant FFT magnitude frequency with parabolic interpolation in Hz.
pub fn dominant_frequency_hz(samples: &[f32], sample_rate: u32, fft_size: usize) -> f32 {
    let mut analyzer =
        SpectrumAnalyzer::new(fft_size.max(256), WindowFunction::Hann, sample_rate, -140.0);
    let size = analyzer.fft_size();
    let mut padded = vec![0.0_f32; size];
    let copy = samples.len().min(size);
    padded[..copy].copy_from_slice(&samples[..copy]);
    let mut mags = vec![0.0_f32; size / 2];
    analyzer.magnitudes_into(&padded, &mut mags);
    let mut best = 1_usize;
    for bin in 2..mags.len().saturating_sub(1) {
        if mags[bin] > mags[best] {
            best = bin;
        }
    }
    let bin_hz = analyzer.bin_hz();
    if best == 0 || best + 1 >= mags.len() {
        return best as f32 * bin_hz;
    }
    let (l, c, r) = (mags[best - 1], mags[best], mags[best + 1]);
    let denom = l - 2.0 * c + r;
    let delta = if denom.abs() > 1e-12 {
        (0.5 * (l - r) / denom).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    (best as f32 + delta) * bin_hz
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectSendMode {
    /// Game `apply_settings` sends and SFX distortion bypass.
    GameApplySettings,
    /// Like real game callback load: no simple mixer voices, no music-synth notes (music via PCM),
    /// active PCM + 4 SFX synth voices + game effect sends.
    GameRealisticCallback,
    /// All effect sends on both buses set to `effect_intensity` with no bypass.
    AllBusesMax,
}

#[derive(Debug, Clone)]
pub struct CallbackBenchmarkSeries {
    pub samples_per_block: usize,
    pub frames_per_block: usize,
    pub channels: usize,
    pub times_ns: Vec<u64>,
    pub peak_abs: f32,
}

/// Runs the native callback block pipeline over active PCM + mixer + FM voices + effects.
pub fn run_callback_benchmark(
    sample_rate: u32,
    channels: usize,
    sizes_samples: &[usize],
    warmup_blocks: usize,
    measured_blocks: usize,
    effect_intensity: f32,
    send_mode: EffectSendMode,
) -> Vec<CallbackBenchmarkSeries> {
    let channels = channels.max(1);
    let max_size = sizes_samples
        .iter()
        .copied()
        .max()
        .unwrap_or(1)
        .min(SCRATCH_SAMPLES);
    let pcm_ring = HeapRb::new(262_144.max(max_size * 4));
    let (mut pcm_prod, mut pcm_cons) = pcm_ring.split();
    let cmd_ring: HeapRb<AudioCommand> = HeapRb::new(64);
    let (_cmd_prod, _cmd_cons) = cmd_ring.split();
    let realistic = send_mode == EffectSendMode::GameRealisticCallback;
    let mut mixer = StereoMixer::new(16, 64);
    if !realistic {
        for index in 0..4 {
            let kind = if index % 2 == 0 {
                VoiceKind::Music
            } else {
                VoiceKind::Sfx
            };
            mixer.start_voice(VoiceSpec::new(kind, 110.0 + 55.0 * index as f32, 0.2, 0.0));
        }
    }
    let mut synth = FmSynth::new(16, sample_rate);
    let mut sfx_synth = FmSynth::new(16, sample_rate);
    for (index, preset) in [
        FmPreset::Bass,
        FmPreset::Bell,
        FmPreset::Lead,
        FmPreset::Pad,
    ]
    .into_iter()
    .cycle()
    .take(4)
    .enumerate()
    {
        if !realistic {
            synth.note_on(preset.patch(), 110.0 + index as f32 * 55.0, 0.6);
        }
        sfx_synth.note_on(preset.patch(), 220.0 + index as f32 * 40.0, 0.5);
    }
    let mut effects = AudioEffects::new(sample_rate);
    match send_mode {
        EffectSendMode::GameApplySettings | EffectSendMode::GameRealisticCallback => {
            effects.set_bypass(AudioBus::Sfx, EffectKind::Distortion, true);
            for (bus, effect) in [
                (AudioBus::Music, EffectKind::Reverb),
                (AudioBus::Sfx, EffectKind::Delay),
                (AudioBus::Sfx, EffectKind::Distortion),
            ] {
                effects.set_send(bus, effect, effect_intensity * 0.25);
            }
        }
        EffectSendMode::AllBusesMax => {
            for bus in [AudioBus::Music, AudioBus::Sfx] {
                for effect in [
                    EffectKind::Delay,
                    EffectKind::Reverb,
                    EffectKind::Distortion,
                ] {
                    effects.set_send(bus, effect, effect_intensity);
                }
            }
        }
    }

    let pcm_fill = vec![0.05_f32; max_size * 2];
    let mut music = vec![0.0_f32; max_size.max(1)];
    let mut sfx = vec![0.0_f32; max_size.max(1)];
    let mut scratch = vec![0.0_f32; max_size.max(1)];
    let mut output_series = Vec::with_capacity(sizes_samples.len());

    for &raw_size in sizes_samples {
        let size = raw_size.clamp(1, max_size).max(channels);
        let mut times_ns = Vec::with_capacity(measured_blocks);
        let mut peak_abs = 0.0_f32;
        for iter in 0..(warmup_blocks + measured_blocks) {
            if iter % 128 == 0 {
                if pcm_prod.occupied_len() < size * 2 {
                    let need = (size * 4).min(pcm_fill.len());
                    pcm_prod.push_slice(&pcm_fill[..need]);
                }
                if !realistic && synth.active_voices() < 4 {
                    synth.note_on(FmPatch::lead(), 330.0, 0.6);
                }
                if sfx_synth.active_voices() < 4 {
                    sfx_synth.note_on(FmPatch::bell(), 440.0, 0.5);
                }
            }
            let started = std::time::Instant::now();
            mixer.mix_buses(&mut music[..size], &mut sfx[..size], channels, sample_rate);
            drain_pcm(&mut pcm_cons, &mut music[..size]);
            synth.mix_into(&mut music[..size]);
            sfx_synth.mix_into(&mut sfx[..size]);
            effects.process_bus(AudioBus::Music, &mut music[..size], channels);
            effects.process_bus(AudioBus::Sfx, &mut sfx[..size], channels);
            for index in 0..size {
                let sample = (music[index] + sfx[index]).clamp(-1.0, 1.0);
                scratch[index] = sample;
            }
            let elapsed = started.elapsed().as_nanos() as u64;
            if iter >= warmup_blocks {
                times_ns.push(elapsed);
                for &sample in &scratch[..size] {
                    peak_abs = peak_abs.max(sample.abs());
                }
            }
        }
        output_series.push(CallbackBenchmarkSeries {
            samples_per_block: size,
            frames_per_block: size / channels,
            channels,
            times_ns,
            peak_abs,
        });
    }
    output_series
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    fn sine_tick(sr: u32) -> impl FnMut(u64, &mut Vec<f32>) {
        let mut phase = 0.0_f32;
        move |_tick, out| {
            out.clear();
            let frames = sr as usize / 60;
            for _ in 0..frames {
                let sample = (phase * TAU).sin() * 0.5;
                phase = (phase + 440.0 / sr as f32).fract();
                out.push(sample);
                out.push(sample);
            }
        }
    }

    #[test]
    fn partial_push_then_clear_wipes_old_and_partial_audio() {
        let config = QueueSimConfig {
            pcm_capacity_samples: 1_000,
            command_capacity: 16,
            callback_samples: 200,
            ..QueueSimConfig::default()
        };
        let mut sim = QueuePcmSimulator::new(&config);
        assert!(sim.queue_samples(&vec![0.3; 900]).is_ok());
        let result = sim.queue_samples(&vec![0.7; 400]);
        assert!(
            result.is_err(),
            "second push after ClearPcm still finds a full ring"
        );
        assert_eq!(sim.queued_samples(), 1_000);
        assert_eq!(sim.first_push_partial_events, 1);
        assert_eq!(sim.first_push_partial_samples, 100);
        assert_eq!(sim.clear_pcm_commands_sent, 1);
        assert_eq!(sim.queue_full_errors, 1);

        let mut out = vec![0.0_f32; 200];
        let mut mask = vec![0_u8; 200];
        sim.render_os_callback(&mut out, &mut mask);
        assert_eq!(
            sim.clear_pcm_cleared_samples, 1_000,
            "ClearPcm wipes both the 900 queued old samples and the 100 partial tail"
        );
        assert_eq!(sim.underrun_zero_samples, 200);
        assert!(out.iter().all(|sample| *sample == 0.0));
        assert!(mask.iter().all(|&flag| flag == 1));
    }

    #[test]
    fn command_ring_full_leaves_odd_partial_tail_and_swaps_stereo() {
        let config = QueueSimConfig {
            pcm_capacity_samples: 1_001,
            command_capacity: 2,
            callback_samples: 1_001,
            ..QueueSimConfig::default()
        };
        let mut sim = QueuePcmSimulator::new(&config);
        sim.push_effect_send_command(AudioBus::Music, EffectKind::Delay, 0.5)
            .unwrap();
        sim.push_effect_send_command(AudioBus::Music, EffectKind::Reverb, 0.5)
            .unwrap();
        assert_eq!(sim.command_queue_len(), 2, "command ring is full");

        let mut old_block = Vec::with_capacity(902);
        for _ in 0..451 {
            old_block.push(1.0);
            old_block.push(-1.0);
        }
        assert!(sim.queue_samples(&old_block).is_ok());
        let partial_source: Vec<f32> = (0..100_usize).flat_map(|_| [0.5_f32, -0.5]).collect();
        assert!(sim.queue_samples(&partial_source).is_err());
        assert_eq!(sim.first_push_partial_samples, 99, "odd partial write");
        assert_eq!(sim.command_send_full_errors, 1);
        assert_eq!(sim.clear_pcm_commands_sent, 0);
        assert_eq!(sim.queued_samples(), 1_001);

        let mut out = vec![0.0_f32; 1_001];
        let mut mask = vec![0_u8; 1_001];
        sim.render_os_callback(&mut out, &mut mask);
        assert_eq!(sim.clear_pcm_cleared_samples, 0);
        assert_eq!(sim.underrun_zero_samples, 0);
        assert_eq!(&out[902..1_001], &partial_source[..99]);

        let continuation: Vec<f32> = partial_source[99..].to_vec();
        assert!(sim.queue_samples(&continuation).is_ok());
        let mut next_out = vec![0.0_f32; 4];
        let mut next_mask = vec![0_u8; 4];
        sim.render_os_callback(&mut next_out, &mut next_mask);
        assert_eq!(next_out, vec![-0.5, 0.5, -0.5, 0.5]);
        assert_eq!(next_out[0], -0.5, "an R sample lands in an L output slot");
    }

    #[test]
    fn primed_steady_60hz_queue_has_zero_underruns_unprimed_lag_spikes_stutter() {
        let mut primed = QueueSimConfig {
            prime_samples: 4_800,
            duration_seconds: 8.0,
            ..QueueSimConfig::default()
        };
        let deltas = vec![1_000.0 / 60.0; 480];
        let clean_run = simulate_pcm_queue(&primed, &deltas, &[], &[], &[], sine_tick(48_000));
        assert_eq!(clean_run.stats.underrun_zero_samples, 0);
        assert_eq!(clean_run.stats.dropout_events_merged, 0);
        assert_eq!(clean_run.stats.rms_valley_events, 0);
        assert_eq!(clean_run.stats.engine_dropout_ranges, 0);

        // Unprimed with OS callback phase jitter (off-grid callback period of 10.3 ms).
        primed.callback_samples = 494;
        let unprimed = QueueSimConfig {
            prime_samples: 0,
            callback_samples: 494,
            ..primed
        };
        let unprimed_run = simulate_pcm_queue(&unprimed, &deltas, &[], &[], &[], sine_tick(48_000));
        assert!(
            unprimed_run.stats.underrun_zero_samples > 0,
            "unprimed queue with non-divisor callback period starves periodically"
        );

        let mut spike_deltas = vec![1_000.0 / 60.0; 720];
        for index in (30..720).step_by(45) {
            spike_deltas[index] = 120.0;
        }
        let stutter = simulate_pcm_queue(
            &primed_with_zero(),
            &spike_deltas,
            &[],
            &[],
            &[],
            sine_tick(48_000),
        );
        assert!(stutter.stats.ticks_rendered > 400);
        assert!(stutter.stats.dropped_lag_frames >= 8);
        assert!(stutter.stats.dropout_events_merged >= 12);
        assert!(stutter.stats.underrun_zero_ms > 500.0);
        assert!(stutter.stats.rms_valley_events >= 10);
        assert!(stutter.stats.dropout_interval_median_ms > 100.0);
        assert!(stutter.stats.queue_max_occupied_ms <= 683.0);
        assert!(stutter.stats.producer_shortfall_ms > 300.0);
        assert_eq!(clean_run.stats.dropped_lag_frames, 0);
    }

    fn primed_with_zero() -> QueueSimConfig {
        QueueSimConfig {
            duration_seconds: 12.0,
            ..QueueSimConfig::default()
        }
    }

    #[test]
    fn menu_skip_and_stream_pause_clear_discards_queued_pcm() {
        let config = primed_with_zero();
        let deltas = vec![1_000.0 / 60.0; 420];
        let skip_windows = [(3_000.0, 4_200.0)];
        let pause_windows = [(6_000.0, 6_500.0)];
        let result = simulate_pcm_queue(
            &config,
            &deltas,
            &skip_windows,
            &pause_windows,
            &[],
            sine_tick(48_000),
        );
        assert!(result.stats.underrun_zero_ms > 1_000.0);
        assert!(result.stats.clear_pcm_commands_sent >= 1);
        assert!(result.stats.clear_pcm_cleared_ms > 300.0);
        assert!(result.stats.clear_pcm_cleared_samples > 10_000);
        assert_eq!(result.stats.command_send_full_errors, 0);
    }

    #[test]
    fn interleaved_mono_mix_into_doubles_pitch_on_stereo_channels() {
        let sr = 48_000;
        let mut mono_synth = FmSynth::new(1, sr);
        mono_synth.note_on(FmPatch::simple(), 440.0, 0.8);
        let mut mono = vec![0.0_f32; 32_768];
        mono_synth.render(&mut mono);

        let mut interleaved_synth = FmSynth::new(1, sr);
        interleaved_synth.note_on(FmPatch::simple(), 440.0, 0.8);
        let mut stereo = vec![0.0_f32; 32_768];
        interleaved_synth.mix_into(&mut stereo);
        let left: Vec<f32> = stereo.iter().step_by(2).copied().collect();
        let right: Vec<f32> = stereo.iter().skip(1).step_by(2).copied().collect();

        let mono_hz = dominant_frequency_hz(&mono, sr, 65_536);
        let left_hz = dominant_frequency_hz(&left, sr, 65_536);
        let right_hz = dominant_frequency_hz(&right, sr, 65_536);
        assert!((mono_hz - 440.0).abs() < 3.0, "mono {mono_hz}");
        assert!((left_hz - 880.0).abs() < 6.0, "left {left_hz}");
        assert!((right_hz - 880.0).abs() < 6.0, "right {right_hz}");
        assert!(stereo.iter().any(|s| s.abs() > 0.05));
    }

    #[test]
    fn drain_pcm_overwrites_simple_music_mixer_voices() {
        let config = QueueSimConfig {
            full_callback_pipeline: true,
            ..QueueSimConfig::default()
        };
        let mut sim = QueuePcmSimulator::new(&config);
        sim.mixer
            .start_voice(VoiceSpec::new(VoiceKind::Music, 220.0, 0.9, 0.0));
        let mut out = vec![0.0_f32; 2_048];
        let mut mask = vec![0_u8; 2_048];
        for _ in 0..8 {
            sim.render_os_callback(&mut out, &mut mask);
        }
        assert_eq!(sim.mixer.active_voices(), 1);
        assert_eq!(
            out.iter().fold(0.0_f32, |peak, s| peak.max(s.abs())),
            0.0,
            "mixer Music voice output is completely overwritten by drain_pcm zeros when PCM is empty"
        );
    }

    #[test]
    fn rms_valley_detector_clean_on_pure_tone_and_finds_inserted_gaps() {
        let sr = 48_000_u32;
        let mut clean = Vec::new();
        for i in 0..(sr * 4) {
            let v = (i as f32 * TAU * 440.0 / sr as f32).sin() * 0.4;
            clean.push(v);
            clean.push(v);
        }
        assert!(detect_rms_valleys(&clean, sr, 2, 10.0, 10.0, 0.15).is_empty());
        let mut gapped = clean.clone();
        for center_ms in [600_usize, 1_500, 2_700] {
            let start = center_ms * sr as usize / 1_000 * 2;
            let end = start + 40 * sr as usize / 1_000 * 2;
            gapped[start..end].fill(0.0);
        }
        let valleys = detect_rms_valleys(&gapped, sr, 2, 10.0, 10.0, 0.15);
        assert_eq!(valleys.len(), 3, "{valleys:?}");
    }

    #[test]
    fn callback_benchmark_runs_and_produces_finite_audio() {
        let series = run_callback_benchmark(
            48_000,
            2,
            &[128, 256, 960, 8192],
            32,
            200,
            1.0,
            EffectSendMode::GameApplySettings,
        );
        assert_eq!(series.len(), 4);
        for item in &series {
            assert_eq!(item.times_ns.len(), 200);
            assert!(item.times_ns.iter().all(|&ns| ns > 0));
            assert!(item.peak_abs.is_finite() && item.peak_abs > 0.01);
        }
    }
}

#[cfg(test)]
mod timing_tests {
    use super::*;

    #[test]
    fn stall_underruns_happen_during_stall_before_catch_up_push() {
        // 60 Hz ticks except one 150 ms frame gap at t ~ 1 s.
        let mut deltas = vec![1_000.0 / 60.0; 150];
        deltas.insert(60, 150.0);
        let sr = 48_000_u32;
        let run = simulate_pcm_queue(
            &QueueSimConfig {
                duration_seconds: 2.6,
                callback_samples: 960, // 10 ms OS callbacks
                ..QueueSimConfig::default()
            },
            &deltas,
            &[],
            &[],
            &[],
            move |_tick, out| {
                out.clear();
                for _ in 0..(sr as usize / 60) {
                    out.push(0.5);
                    out.push(0.5);
                }
            },
        );
        // During a 150 ms gap with ~17-33 ms initial queue, at least ~80 ms of zeros must occur.
        assert!(
            run.stats.underrun_zero_ms > 60.0,
            "expected underrun during stall, got {} ms",
            run.stats.underrun_zero_ms
        );
        // Verify zeros occur inside the stall window (1.0..1.15 s), not before it.
        let first_stall_zero_ms = run
            .sample_dropouts_ms
            .iter()
            .find(|(start, _)| *start > 1_020.0)
            .map(|(start, _)| *start)
            .unwrap_or(0.0);
        assert!(first_stall_zero_ms > 1_020.0 && first_stall_zero_ms < 1_150.0);
    }
}
