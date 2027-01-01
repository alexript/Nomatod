//! Pre-fix audio stutter diagnostics: deterministic game-loop queue simulation and block timing.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use syringa_p::audio::analysis::{DefectConfig, detect_defects};
use syringa_p::audio::spectrogram::{
    Spectrogram, SpectrogramAnalyzer, SpectrogramConfig, SpectrogramSceneOptions,
};
use syringa_p::audio::stutter_sim::{
    EffectSendMode, QueueSimConfig, QueueSimStats, dominant_frequency_hz, run_callback_benchmark,
    simulate_pcm_queue,
};
use syringa_p::audio::{AudioBus, AudioOutput, EffectKind, RecordedAudio, WavFormat};
use syringa_p::physics::Vec2;

use crate::performance::allocation_count;
use nomatod::application_audio::{event_sound, mix_stereo};
use nomatod::campaign_balance::balance_operators;
use nomatod::feedback::GameFeedback;
use nomatod::music_director::MusicDirectorError;
use nomatod::settings::GameSettings;
use nomatod::vertical_slice::VerticalSliceEvent;

pub fn workspace_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .ancestors()
        .nth(2)
        .unwrap_or(manifest_dir)
        .to_path_buf()
}

pub fn stutter_output_dir() -> PathBuf {
    workspace_root()
        .join("target")
        .join("audio-diagnostics")
        .join("stutter-before")
}

/// CPU mirror of `ApplicationAudio` `step` + `stream_audio` without opening a native device.
pub struct GameAudioRenderer {
    feedback: GameFeedback,
    settings: GameSettings,
    sample_rate: u32,
    sample_fraction: f64,
    tick_stereo: Vec<f32>,
}

impl GameAudioRenderer {
    pub fn new(
        level_order: u32,
        settings: GameSettings,
        sample_rate: u32,
    ) -> Result<Self, MusicDirectorError> {
        let operators = balance_operators();
        let operator = &operators[0];
        let mut feedback = GameFeedback::new(operator, level_order, settings.clone(), sample_rate)?;
        feedback.apply_settings(settings.clone());
        Ok(Self {
            feedback,
            settings,
            sample_rate: sample_rate.max(1),
            sample_fraction: 0.0,
            tick_stereo: Vec::with_capacity(4_096),
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn music_active_voices(&self) -> u32 {
        self.feedback.music_voice_snapshot().active_voices
    }

    pub fn sfx_active_voices(&self) -> u32 {
        self.feedback.sfx_voice_snapshot().active_voices
    }

    /// Exact `ApplicationAudio::step` CPU render + `stream_audio` mix into preallocated buffer.
    pub fn render_fixed_tick(&mut self, speed: f32, grounded: bool) -> &[f32] {
        self.feedback.step(speed, grounded, 1.0 / 60.0);
        self.fill_stream_stereo();
        &self.tick_stereo
    }

    /// Exact `ApplicationAudio::step` including native `tick_output` and `queue_samples`.
    pub fn step_native(&mut self, speed: f32, grounded: bool, output: &mut AudioOutput) {
        self.feedback.step(speed, grounded, 1.0 / 60.0);
        if let Err(error) = self.feedback.tick_output(output) {
            eprintln!("SFX cleanup failed: {error}");
        }
        self.fill_stream_stereo();
        if let Err(error) = output.queue_samples(&self.tick_stereo) {
            eprintln!("Music streaming failed: {error}");
        }
    }

    pub fn handle_gameplay_event_cpu(&mut self, event: &VerticalSliceEvent) {
        let _ = self.feedback.handle_event(event, Vec2::ZERO);
    }

    pub fn handle_gameplay_event_native(
        &mut self,
        event: &VerticalSliceEvent,
        output: &mut AudioOutput,
    ) {
        let _ = self.feedback.handle_event(event, Vec2::ZERO);
        if let Some(sound) = event_sound(event) {
            let _ = self.feedback.trigger_output(sound, output);
        }
    }

    pub fn render_audio_buses_into(&mut self, music: &mut [f32], sfx: &mut [f32]) {
        self.feedback.render_audio_buses(music, sfx);
    }

    pub fn step_feedback_only(&mut self) {
        self.feedback.step(0.2, true, 1.0 / 60.0);
    }

    fn fill_stream_stereo(&mut self) {
        let exact_samples = f64::from(self.sample_rate) / 60.0;
        let count = (self.sample_fraction + exact_samples).round() as usize;
        self.sample_fraction += exact_samples - count as f64;
        let mut music = [0.0_f32; 2_048];
        let mut sfx = [0.0_f32; 2_048];
        self.feedback
            .render_audio_buses(&mut music[..count], &mut sfx[..count]);
        self.tick_stereo.resize(count * 2, 0.0);
        mix_stereo(
            &music[..count],
            &sfx[..count],
            self.settings.preferences.music_volume,
            self.settings.preferences.sfx_volume,
            &mut self.tick_stereo,
        );
    }
}

/// Continuous uninterrupted game render (ideal reference, no queue and no dropped lag).
pub fn render_clean_reference(
    level_order: u32,
    settings: GameSettings,
    sample_rate: u32,
    ticks: usize,
) -> Result<RecordedAudio, MusicDirectorError> {
    let mut renderer = GameAudioRenderer::new(level_order, settings, sample_rate)?;
    let mut samples = Vec::with_capacity(ticks * (sample_rate as usize / 60) * 2 + 4_096);
    for tick in 0..ticks {
        apply_scheduled_gameplay_events(&mut renderer, tick as u64);
        samples.extend_from_slice(renderer.render_fixed_tick(0.0, true));
    }
    Ok(RecordedAudio::new(sample_rate, 2, samples))
}

fn apply_scheduled_gameplay_events(renderer: &mut GameAudioRenderer, tick_index: u64) {
    if tick_index % 90 == 24 {
        renderer.handle_gameplay_event_cpu(&VerticalSliceEvent::ShotFired);
    }
    if tick_index % 150 == 60 {
        renderer.handle_gameplay_event_cpu(&VerticalSliceEvent::EnemyDamaged(1));
    }
}

#[derive(Debug, Clone)]
pub struct ScenarioDefinition {
    pub name: String,
    pub callback_frames: usize,
    pub prime_samples: usize,
    pub frame_deltas_ms: Vec<f64>,
    pub audio_skip_windows_ms: Vec<(f64, f64)>,
    pub stream_pause_windows_ms: Vec<(f64, f64)>,
    pub callback_stall_windows_ms: Vec<(f64, f64)>,
}

pub struct ScenarioRun {
    pub stats: QueueSimStats,
    pub sample_dropouts_ms: Vec<(f64, f64)>,
    pub audio: RecordedAudio,
}

struct XorShift64(u64);

impl XorShift64 {
    fn next_f64(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x as f64 / u64::MAX as f64) * 2.0 - 1.0
    }
}

/// Builds deterministic game-loop frame-time scenarios (all use `FixedClock` defaults).
pub fn build_loop_scenarios(duration_seconds: f64) -> Vec<ScenarioDefinition> {
    let step60 = 1_000.0 / 60.0;
    let frames_for = |fps: f64, dur: f64| (dur * fps).round() as usize;
    let uniform = |fps: f64, count: usize| vec![1_000.0 / fps; count];

    let mut scenarios = Vec::new();
    for (name, cb_frames) in [
        ("ideal_60hz_cb10ms", 480_usize),
        ("ideal_60hz_cb2_67ms_128f", 128),
        ("ideal_60hz_cb20ms_960f", 960),
    ] {
        scenarios.push(ScenarioDefinition {
            name: name.to_owned(),
            callback_frames: cb_frames,
            prime_samples: 0,
            frame_deltas_ms: uniform(60.0, frames_for(60.0, duration_seconds)),
            audio_skip_windows_ms: Vec::new(),
            stream_pause_windows_ms: Vec::new(),
            callback_stall_windows_ms: Vec::new(),
        });
    }
    scenarios.push(ScenarioDefinition {
        name: "ideal_60hz_primed_50ms".to_owned(),
        callback_frames: 480,
        prime_samples: 4_800,
        frame_deltas_ms: uniform(60.0, frames_for(60.0, duration_seconds)),
        audio_skip_windows_ms: Vec::new(),
        stream_pause_windows_ms: Vec::new(),
        callback_stall_windows_ms: Vec::new(),
    });
    scenarios.push(ScenarioDefinition {
        name: "fps_30".to_owned(),
        callback_frames: 480,
        prime_samples: 0,
        frame_deltas_ms: uniform(30.0, frames_for(30.0, duration_seconds)),
        audio_skip_windows_ms: Vec::new(),
        stream_pause_windows_ms: Vec::new(),
        callback_stall_windows_ms: Vec::new(),
    });
    for fps in [120.0_f64, 144.0] {
        scenarios.push(ScenarioDefinition {
            name: format!("fps_{}", fps as u32),
            callback_frames: 480,
            prime_samples: 0,
            frame_deltas_ms: uniform(fps, frames_for(fps, duration_seconds)),
            audio_skip_windows_ms: Vec::new(),
            stream_pause_windows_ms: Vec::new(),
            callback_stall_windows_ms: Vec::new(),
        });
    }

    let mut rng = XorShift64(0x51_77_3A_11);
    let jitter_deltas: Vec<f64> = (0..frames_for(60.0, duration_seconds))
        .map(|i| {
            let mut dt = step60 + rng.next_f64() * 5.0;
            if i % 105 == 50 {
                dt = 30.0 + (rng.next_f64() + 1.0) * 0.5 * 20.0;
            }
            dt.max(4.0)
        })
        .collect();
    scenarios.push(ScenarioDefinition {
        name: "jitter_60fps_5ms_with_30_50ms_spikes".to_owned(),
        callback_frames: 480,
        prime_samples: 0,
        frame_deltas_ms: jitter_deltas,
        audio_skip_windows_ms: Vec::new(),
        stream_pause_windows_ms: Vec::new(),
        callback_stall_windows_ms: Vec::new(),
    });

    let mut spike_deltas = uniform(60.0, frames_for(60.0, duration_seconds));
    let mut spike_time_ms = 500.0;
    let pattern = [40.0_f64, 60.0, 80.0, 120.0];
    let mut idx = 0_usize;
    let mut sim_t = 0.0;
    for dt in &mut spike_deltas {
        sim_t += *dt;
        if sim_t >= spike_time_ms {
            let spike = pattern[idx % pattern.len()];
            *dt = spike;
            idx += 1;
            spike_time_ms += 850.0;
        }
    }
    scenarios.push(ScenarioDefinition {
        name: "lag_spikes_40_120ms".to_owned(),
        callback_frames: 480,
        prime_samples: 0,
        frame_deltas_ms: spike_deltas,
        audio_skip_windows_ms: Vec::new(),
        stream_pause_windows_ms: Vec::new(),
        callback_stall_windows_ms: Vec::new(),
    });

    let mut stall_deltas = uniform(60.0, frames_for(60.0, duration_seconds));
    let mut acc = 0.0;
    for dt in &mut stall_deltas {
        acc += *dt;
        if (acc - 3_000.0).abs() < step60 / 2.0 {
            *dt = 200.0;
        }
    }
    let skip_start = duration_seconds * 650.0;
    let pause_start = duration_seconds * 820.0;
    scenarios.push(ScenarioDefinition {
        name: "stall_200ms_menu_skip_and_pause".to_owned(),
        callback_frames: 480,
        prime_samples: 0,
        frame_deltas_ms: stall_deltas,
        audio_skip_windows_ms: vec![(skip_start, skip_start + 900.0)],
        stream_pause_windows_ms: vec![(pause_start, pause_start + 600.0)],
        callback_stall_windows_ms: Vec::new(),
    });

    let stall_start = duration_seconds * 250.0;
    scenarios.push(ScenarioDefinition {
        name: "os_callback_starved_1_2s_producer_runs".to_owned(),
        callback_frames: 480,
        prime_samples: 0,
        frame_deltas_ms: uniform(60.0, frames_for(60.0, duration_seconds)),
        audio_skip_windows_ms: Vec::new(),
        stream_pause_windows_ms: Vec::new(),
        callback_stall_windows_ms: vec![(stall_start, stall_start + 1_200.0)],
    });

    scenarios
}

pub fn run_loop_scenario(
    def: &ScenarioDefinition,
    level_order: u32,
    settings: GameSettings,
    sample_rate: u32,
) -> Result<ScenarioRun, MusicDirectorError> {
    let config = QueueSimConfig {
        sample_rate,
        channels: 2,
        pcm_capacity_samples: 65_536,
        command_capacity: 1_024,
        callback_samples: def.callback_frames * 2,
        full_callback_pipeline: false,
        effect_intensity: settings.preferences.effect_intensity,
        prime_samples: def.prime_samples,
        duration_seconds: def.frame_deltas_ms.iter().sum::<f64>() / 1_000.0,
    };
    let mut renderer = GameAudioRenderer::new(level_order, settings, sample_rate)?;
    let mut event_tick = 0_u64;
    let result = simulate_pcm_queue(
        &config,
        &def.frame_deltas_ms,
        &def.audio_skip_windows_ms,
        &def.stream_pause_windows_ms,
        &def.callback_stall_windows_ms,
        move |_tick, out| {
            apply_scheduled_gameplay_events(&mut renderer, event_tick);
            event_tick += 1;
            out.clear();
            let stereo = renderer.render_fixed_tick(0.0, true);
            out.extend_from_slice(stereo);
        },
    );
    Ok(ScenarioRun {
        audio: RecordedAudio::new(sample_rate, 2, result.pcm_interleaved),
        stats: result.stats,
        sample_dropouts_ms: result.sample_dropouts_ms,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimingStats {
    pub context: String,
    pub debug_profile: bool,
    pub channels: usize,
    pub frames_per_block: usize,
    pub samples_per_block: usize,
    pub iterations: usize,
    pub budget_ms: f64,
    pub mean_us: f64,
    pub p50_us: f64,
    pub p95_us: f64,
    pub p99_us: f64,
    pub max_us: f64,
    pub mean_pct_of_budget: f64,
    pub p99_pct_of_budget: f64,
    pub max_pct_of_budget: f64,
    pub blocks_over_budget: usize,
    pub pct_blocks_over_budget: f64,
    /// Number of over-budget blocks normalized per one second of produced audio.
    pub overruns_per_second_audio_time: f64,
    pub allocations_per_block: f64,
    pub active_music_voices: u32,
    pub active_sfx_voices: u32,
}

fn percentile(sorted_ns: &[u64], fraction: f64) -> f64 {
    if sorted_ns.is_empty() {
        return 0.0;
    }
    let index = ((sorted_ns.len() - 1) as f64 * fraction).round() as usize;
    sorted_ns[index] as f64 / 1_000.0
}

#[allow(clippy::too_many_arguments)]
fn summarize_times(
    context: &str,
    sample_rate: u32,
    channels: usize,
    frames: usize,
    times_ns: &[u64],
    allocations_per_block: f64,
    active_music_voices: u32,
    active_sfx_voices: u32,
) -> TimingStats {
    let mut sorted = times_ns.to_vec();
    sorted.sort_unstable();
    let sum_ns: f64 = times_ns.iter().map(|&ns| ns as f64).sum();
    let budget_ms = frames as f64 * 1_000.0 / f64::from(sample_rate.max(1));
    let budget_ns = budget_ms * 1_000_000.0;
    let over = times_ns.iter().filter(|&&ns| ns as f64 > budget_ns).count();
    TimingStats {
        context: context.to_owned(),
        debug_profile: cfg!(debug_assertions),
        channels,
        frames_per_block: frames,
        samples_per_block: frames * channels,
        iterations: times_ns.len(),
        budget_ms,
        mean_us: sum_ns / times_ns.len().max(1) as f64 / 1_000.0,
        p50_us: percentile(&sorted, 0.50),
        p95_us: percentile(&sorted, 0.95),
        p99_us: percentile(&sorted, 0.99),
        max_us: sorted.last().copied().unwrap_or(0) as f64 / 1_000.0,
        mean_pct_of_budget: (sum_ns / times_ns.len().max(1) as f64) / budget_ns * 100.0,
        p99_pct_of_budget: percentile(&sorted, 0.99) * 1_000.0 / budget_ns * 100.0,
        max_pct_of_budget: sorted.last().copied().unwrap_or(0) as f64 / budget_ns * 100.0,
        blocks_over_budget: over,
        pct_blocks_over_budget: over as f64 * 100.0 / times_ns.len().max(1) as f64,
        overruns_per_second_audio_time: if budget_ms > 0.0 && !times_ns.is_empty() {
            over as f64 / (times_ns.len() as f64 * budget_ms / 1_000.0)
        } else {
            0.0
        },
        allocations_per_block,
        active_music_voices,
        active_sfx_voices,
    }
}

/// Measures game-thread block render cost.
pub fn measure_game_thread_blocks(
    block_frames: &[usize],
    iterations: usize,
    effect_intensity: f32,
) -> Result<Vec<TimingStats>, String> {
    let sample_rate = 48_000_u32;
    let mut settings = GameSettings::default();
    settings.preferences.effect_intensity = effect_intensity;
    let mut renderer =
        GameAudioRenderer::new(1, settings, sample_rate).map_err(|e| e.to_string())?;
    for tick in 0..120 {
        apply_scheduled_gameplay_events(&mut renderer, tick as u64);
        renderer.render_fixed_tick(0.3, true);
    }

    let mut music = vec![0.0_f32; 2_048];
    let mut sfx = vec![0.0_f32; 2_048];
    let mut out = Vec::new();
    for &frames in block_frames {
        let frames = frames.min(2_048);
        for _ in 0..30 {
            renderer.render_fixed_tick(0.2, true);
        }
        let mut times_ns = Vec::with_capacity(iterations);
        for i in 0..iterations {
            if i % 128 == 0 {
                apply_scheduled_gameplay_events(&mut renderer, i as u64);
                renderer.step_feedback_only();
            }
            let started = Instant::now();
            renderer.render_audio_buses_into(&mut music[..frames], &mut sfx[..frames]);
            times_ns.push(started.elapsed().as_nanos() as u64);
        }
        let alloc_start = allocation_count();
        for _ in 0..300 {
            renderer.render_audio_buses_into(&mut music[..frames], &mut sfx[..frames]);
        }
        let render_allocs = (allocation_count() - alloc_start) as f64 / 300.0;

        let alloc_step_start = allocation_count();
        for _ in 0..300 {
            renderer.step_feedback_only();
            renderer.fill_stream_stereo();
        }
        let tick_allocs = (allocation_count() - alloc_step_start) as f64 / 300.0;

        out.push(summarize_times(
            "game_thread_render_audio_buses",
            sample_rate,
            1,
            frames,
            &times_ns,
            render_allocs,
            renderer.music_active_voices(),
            renderer.sfx_active_voices(),
        ));
        if frames == 800 {
            let mut full_times = Vec::with_capacity(iterations);
            for _ in 0..iterations {
                let started = Instant::now();
                let _ = renderer.render_fixed_tick(0.2, true);
                full_times.push(started.elapsed().as_nanos() as u64);
            }
            out.push(summarize_times(
                "game_thread_full_step_and_stream_audio",
                sample_rate,
                2,
                frames,
                &full_times,
                tick_allocs,
                renderer.music_active_voices(),
                renderer.sfx_active_voices(),
            ));
        }
    }
    Ok(out)
}

/// Measures the native callback block pipeline with active PCM and FM/mixer voices.
pub fn measure_callback_blocks(
    sizes_samples: &[usize],
    channels: usize,
    iterations: usize,
    effect_intensity: f32,
    send_mode: EffectSendMode,
    label: &str,
) -> Vec<TimingStats> {
    let series = run_callback_benchmark(
        48_000,
        channels,
        sizes_samples,
        250,
        iterations,
        effect_intensity,
        send_mode,
    );
    let mut allocation_per_block = 0.0;
    if !series.is_empty() {
        // Estimate allocations per block with a small dedicated run using engine types.
        let mut mixer = syringa_p::audio::StereoMixer::new(8, 64);
        let mut synth = syringa_p::audio::FmSynth::new(8, 48_000);
        let mut sfx_synth = syringa_p::audio::FmSynth::new(8, 48_000);
        let mut effects = syringa_p::audio::AudioEffects::new(48_000);
        let mut m = vec![0.0_f32; 2_048];
        let mut s = vec![0.0_f32; 2_048];
        for (index, preset) in [
            syringa_p::audio::FmPreset::Bass,
            syringa_p::audio::FmPreset::Bell,
            syringa_p::audio::FmPreset::Lead,
            syringa_p::audio::FmPreset::Pad,
        ]
        .into_iter()
        .enumerate()
        {
            synth.note_on(preset.patch(), 110.0 + index as f32 * 30.0, 0.6);
            sfx_synth.note_on(preset.patch(), 220.0 + index as f32 * 40.0, 0.5);
        }
        mixer.start_voice(syringa_p::audio::VoiceSpec::new(
            syringa_p::audio::VoiceKind::Sfx,
            440.0,
            0.2,
            0.0,
        ));
        effects.set_send(AudioBus::Music, EffectKind::Reverb, 0.25);
        let size = sizes_samples.first().copied().unwrap_or(960).min(2_048);
        for _ in 0..50 {
            mixer.mix_buses(&mut m[..size], &mut s[..size], channels, 48_000);
            synth.mix_into(&mut m[..size]);
            sfx_synth.mix_into(&mut s[..size]);
            effects.process_bus(AudioBus::Music, &mut m[..size], channels);
            effects.process_bus(AudioBus::Sfx, &mut s[..size], channels);
        }
        let a0 = allocation_count();
        for _ in 0..500 {
            mixer.mix_buses(&mut m[..size], &mut s[..size], channels, 48_000);
            synth.mix_into(&mut m[..size]);
            sfx_synth.mix_into(&mut s[..size]);
            effects.process_bus(AudioBus::Music, &mut m[..size], channels);
            effects.process_bus(AudioBus::Sfx, &mut s[..size], channels);
        }
        allocation_per_block = (allocation_count() - a0) as f64 / 500.0;
    }
    series
        .into_iter()
        .map(|item| {
            summarize_times(
                label,
                48_000,
                channels,
                item.frames_per_block,
                &item.times_ns,
                allocation_per_block,
                0,
                0,
            )
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PitchCheckMetrics {
    pub tone_hz: f32,
    pub synth_sample_rate: u32,
    pub mono_render_fft_hz: f32,
    pub interleaved_callback_mix_left_fft_hz: f32,
    pub interleaved_callback_mix_right_fft_hz: f32,
    pub full_callback_pipeline_master_left_fft_hz: f32,
    pub pcm_440hz_through_queue_fft_hz: f32,
}

pub fn measure_pitch_and_interleaving(sample_rate: u32) -> PitchCheckMetrics {
    use syringa_p::audio::{FmPatch, FmSynth};

    let mut mono_synth = FmSynth::new(1, sample_rate);
    mono_synth.note_on(FmPatch::simple(), 440.0, 0.8);
    let mut mono = vec![0.0_f32; 32_768];
    mono_synth.render(&mut mono);
    let mono_render_fft_hz = dominant_frequency_hz(&mono[8_192..], sample_rate, 65_536);

    let mut inter_synth = FmSynth::new(1, sample_rate);
    inter_synth.note_on(FmPatch::simple(), 440.0, 0.8);
    let mut interleaved = vec![0.0_f32; 32_768];
    inter_synth.mix_into(&mut interleaved);
    let left: Vec<f32> = interleaved.iter().step_by(2).skip(4_096).copied().collect();
    let right: Vec<f32> = interleaved
        .iter()
        .skip(1)
        .step_by(2)
        .skip(4_096)
        .copied()
        .collect();
    let interleaved_callback_mix_left_fft_hz = dominant_frequency_hz(&left, sample_rate, 65_536);
    let interleaved_callback_mix_right_fft_hz = dominant_frequency_hz(&right, sample_rate, 65_536);

    let sim_config = QueueSimConfig {
        sample_rate,
        channels: 2,
        full_callback_pipeline: true,
        effect_intensity: 0.0,
        ..QueueSimConfig::default()
    };
    let mut sim = syringa_p::audio::stutter_sim::QueuePcmSimulator::new(&sim_config);
    sim.push_fm_patch_command(FmPatch::simple(), 440.0, 0.8)
        .expect("push test FM patch command");
    let mut cb = vec![0.0_f32; 960];
    let mut mask = vec![0_u8; 960];
    let mut master = Vec::with_capacity(sample_rate as usize * 2);
    for _ in 0..(sample_rate as usize / 960 * 2) {
        sim.render_os_callback(&mut cb, &mut mask);
        master.extend_from_slice(&cb);
    }
    let master_left: Vec<f32> = master
        .chunks_exact(2)
        .map(|f| f[0])
        .skip(sample_rate as usize / 5)
        .collect();
    let full_callback_pipeline_master_left_fft_hz =
        dominant_frequency_hz(&master_left, sample_rate, 65_536);

    let mut phase = 0.0_f32;
    let pcm_tone = simulate_pcm_queue(
        &QueueSimConfig {
            sample_rate,
            prime_samples: 9_600,
            duration_seconds: 2.0,
            ..QueueSimConfig::default()
        },
        &vec![1_000.0 / 60.0; 120],
        &[],
        &[],
        &[],
        move |_tick, out| {
            out.clear();
            for _ in 0..(sample_rate as usize / 60) {
                let s = 0.35 * (phase * std::f32::consts::TAU).sin();
                phase = (phase + 440.0 / sample_rate as f32).fract();
                out.push(s);
                out.push(s);
            }
        },
    );
    let tone_left: Vec<f32> = pcm_tone
        .pcm_interleaved
        .chunks_exact(2)
        .map(|f| f[0])
        .skip(sample_rate as usize / 2)
        .collect();

    PitchCheckMetrics {
        tone_hz: 440.0,
        synth_sample_rate: sample_rate,
        mono_render_fft_hz,
        interleaved_callback_mix_left_fft_hz,
        interleaved_callback_mix_right_fft_hz,
        full_callback_pipeline_master_left_fft_hz,
        pcm_440hz_through_queue_fft_hz: dominant_frequency_hz(&tone_left, sample_rate, 65_536),
    }
}

pub fn write_wav_file(audio: &RecordedAudio, path: &Path) -> Result<(), String> {
    audio
        .write_wav(path, WavFormat::Pcm16)
        .map_err(|error| format!("failed writing WAV {}: {error}", path.display()))
}

pub fn build_spectrogram(audio: &RecordedAudio, fft_size: usize, hop_size: usize) -> Spectrogram {
    let mut analyzer = SpectrogramAnalyzer::new();
    analyzer.from_recorded(
        audio,
        &SpectrogramConfig {
            sample_rate: audio.sample_rate,
            fft_size,
            hop_size,
            ..SpectrogramConfig::default()
        },
    )
}

pub fn save_svg_spectrogram(
    audio: &RecordedAudio,
    path: &Path,
    fft_size: usize,
    hop_size: usize,
    options: &SpectrogramSceneOptions,
) -> Result<(), String> {
    let spectrogram = build_spectrogram(audio, fft_size, hop_size);
    spectrogram
        .save_svg(path, options)
        .map_err(|error| format!("failed saving SVG {}: {error}", path.display()))
}

pub fn default_svg_options() -> SpectrogramSceneOptions {
    SpectrogramSceneOptions {
        width: 1_600.0,
        height: 800.0,
        max_columns: 480,
        ..SpectrogramSceneOptions::default()
    }
}

/// Runs `detect_defects` with a 10 ms minimum silence window and click jump 0.5 on mono mix.
pub fn engine_defect_summary(audio: &RecordedAudio) -> (usize, f64, usize) {
    let mono = syringa_p::audio::stutter_sim::mix_interleaved_to_mono(
        &audio.samples,
        usize::from(audio.channels.max(1)),
    );
    let report = detect_defects(
        &mono,
        &DefectConfig {
            min_dropout_samples: (audio.sample_rate as usize / 100).max(1),
            ..DefectConfig::default()
        },
    );
    let sr = f64::from(audio.sample_rate.max(1));
    let dropout_ms: f64 = report
        .dropout_ranges
        .iter()
        .map(|&(s, e)| (e - s) as f64 * 1_000.0 / sr)
        .sum();
    (
        report.dropout_ranges.len(),
        dropout_ms,
        report.click_indices.len(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stutter_simulation_and_reference_behave_on_real_music() {
        let settings = GameSettings::default();
        let reference = render_clean_reference(1, settings.clone(), 48_000, 240).unwrap();
        assert_eq!(reference.frames(), 240 * 800);
        assert!(reference.peak() > 0.01 && reference.samples.iter().all(|s| s.is_finite()));
        let (ref_dropouts, _, _) = engine_defect_summary(&reference);
        assert_eq!(
            ref_dropouts, 0,
            "clean reference must not report silence dropouts"
        );

        let scenarios = build_loop_scenarios(4.0);
        let lag = scenarios
            .iter()
            .find(|s| s.name == "lag_spikes_40_120ms")
            .expect("lag scenario exists");
        let run = run_loop_scenario(lag, 1, settings.clone(), 48_000).unwrap();
        assert!(run.stats.underrun_zero_samples > 0);
        assert!(run.stats.dropout_events_merged >= 5);
        assert!(run.stats.dropped_lag_frames > 0);

        // Ideal 60 Hz only underruns during the initial unprimed callbacks (startup priming).
        let ideal = build_loop_scenarios(4.0).remove(0);
        let ideal_run = run_loop_scenario(&ideal, 1, settings, 48_000).unwrap();
        assert!(ideal_run.stats.underrun_zero_samples > 0);
        assert!(ideal_run.stats.underrun_zero_ms < 30.0);
    }

    #[test]
    fn pitch_interleaving_doubles_frequency_but_pcm_path_keeps_440() {
        let metrics = measure_pitch_and_interleaving(48_000);
        assert!((metrics.mono_render_fft_hz - 440.0).abs() < 4.0);
        assert!((metrics.interleaved_callback_mix_left_fft_hz - 880.0).abs() < 8.0);
        assert!((metrics.pcm_440hz_through_queue_fft_hz - 440.0).abs() < 4.0);
    }

    #[test]
    fn renders_wav_and_svg_exports_without_gpu_or_native_device() {
        let unique = std::process::id();
        let dir = stutter_output_dir()
            .join("test")
            .join(format!("run-{unique}"));
        std::fs::create_dir_all(&dir).unwrap();
        let audio = render_clean_reference(1, GameSettings::default(), 48_000, 120).unwrap();
        let wav_path = dir.join("sample.wav");
        let svg_path = dir.join("sample_spectrogram.svg");
        write_wav_file(&audio, &wav_path).unwrap();
        let options = SpectrogramSceneOptions::default();
        save_svg_spectrogram(&audio, &svg_path, 1024, 256, &options).unwrap();
        let wav_bytes = std::fs::read(&wav_path).unwrap();
        let decoded = RecordedAudio::from_wav_bytes(&wav_bytes).unwrap();
        assert_eq!(decoded.frames(), audio.frames());
        assert!(std::fs::metadata(&svg_path).unwrap().len() > 1_000);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn sfx_director_double_tick_halves_duration_and_drops_stop_list() {
        use nomatod::audio_sfx::{GameSound, SfxDirector};
        use syringa_p::audio::FmSynth;

        let definition = GameSound::Hit.definition();
        assert!(definition.duration_ticks >= 2);
        let mut single = SfxDirector::new(4, 0x5eed);
        single
            .trigger_with_synth(GameSound::Hit, &mut FmSynth::new(4, 48_000))
            .unwrap();
        let mut single_iters = 0_usize;
        while single.stats().triggered - single.stats().expired > 0 {
            single.tick();
            single_iters += 1;
            assert!(single_iters <= definition.duration_ticks as usize + 2);
        }
        assert_eq!(single_iters as u32, definition.duration_ticks);

        let mut double = SfxDirector::new(4, 0x5eed);
        double
            .trigger_with_synth(GameSound::Hit, &mut FmSynth::new(4, 48_000))
            .unwrap();
        let mut double_iters = 0_usize;
        let mut lost_stop_id = false;
        while double.stats().triggered - double.stats().expired > 0 {
            // Step 1 mirrors feedback.step -> tick_with_synth (internal sfx.tick()).
            let first_tick_stopped = double.tick().len();
            // Step 2 mirrors ApplicationAudio::step -> feedback.tick_output -> sfx.tick().
            // tick() clears self.stopped before refilling, so ids stopped on step 1 are lost.
            let second_stopped: Vec<_> = double.tick().to_vec();
            if first_tick_stopped > 0 && second_stopped.is_empty() {
                lost_stop_id = true;
            }
            double_iters += 1;
            assert!(double_iters <= definition.duration_ticks as usize);
        }
        assert!(double_iters * 2 <= single_iters + 1);
        assert!(
            lost_stop_id,
            "an id stopped on the first tick was cleared before output stop"
        );
    }

    #[test]
    fn event_sound_pairs_either_cooldown_suppress_or_stack_different_sounds() {
        use nomatod::audio_sfx::{GameSound, SfxDirector};

        assert_eq!(
            event_sound(&VerticalSliceEvent::ShotFired),
            Some(GameSound::Hit)
        );
        let mut director = SfxDirector::new(4, 0x5eed);
        assert!(director.trigger(GameSound::MarksmanAttack).is_some());
        assert!(
            director.trigger(GameSound::Hit).is_some(),
            "different sound bypasses cooldown -> two sounds for one ShotFired"
        );

        let mut director2 = SfxDirector::new(4, 0x5eed);
        assert!(director2.trigger(GameSound::Hit).is_some());
        assert!(
            director2.trigger(GameSound::Hit).is_none(),
            "same sound suppressed by cooldown"
        );
        assert_eq!(director2.stats().suppressed, 1);
    }

    #[test]
    fn timing_summary_math_and_allocations_are_consistent() {
        let stats = measure_game_thread_blocks(&[800], 300, 1.0).unwrap();
        assert!(stats.len() >= 2);
        for s in &stats {
            assert!(s.mean_us > 0.0 && s.budget_ms > 0.0);
            assert!(s.p50_us <= s.p95_us && s.p95_us <= s.p99_us && s.p99_us <= s.max_us);
            assert!(s.allocations_per_block >= 0.0);
        }
        let cb = measure_callback_blocks(
            &[256, 960],
            2,
            300,
            1.0,
            EffectSendMode::GameApplySettings,
            "test_callback",
        );
        assert_eq!(cb.len(), 2);
        assert_eq!(cb[0].frames_per_block, 128);
        assert_eq!(cb[1].frames_per_block, 480);
    }
}
